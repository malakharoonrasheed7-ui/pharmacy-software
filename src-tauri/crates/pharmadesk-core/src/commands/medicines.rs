use std::collections::HashSet;

use chrono::Utc;
use rusqlite::OptionalExtension;
use serde::{Deserialize, Serialize};
use serde_json::json;
use uuid::Uuid;

use crate::audit::record_audit;
use crate::domain::inventory::{format_csv_field, parse_csv};
use crate::error::{CoreError, CoreResult};
use crate::AppContext;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MedicineDto {
    pub id: String,
    pub sku: String,
    pub name: String,
    pub brand_name: Option<String>,
    pub generic_id: Option<String>,
    pub generic_name: Option<String>,
    pub manufacturer_id: Option<String>,
    pub manufacturer_name: Option<String>,
    pub category_id: Option<String>,
    pub category_name: Option<String>,
    pub dosage_form: Option<String>,
    pub strength: Option<String>,
    pub packaging: Option<String>,
    pub base_unit_id: Option<String>,
    pub unit_name: Option<String>,
    pub unit_abbr: Option<String>,
    pub pack_size: i64,
    pub strips_per_box: i64,
    pub tablets_per_strip: i64,
    pub barcode: Option<String>,
    pub default_purchase_price_minor: i64,
    pub default_selling_price_minor: i64,
    pub tax_rate_id: Option<String>,
    pub tax_rate_name: Option<String>,
    pub tax_rate_bps: i64,
    pub reorder_level: i64,
    pub prescription_type: String,
    pub is_active: bool,
    pub description: Option<String>,
    pub rack_location: Option<String>,
    pub sellable_stock: i64,
    pub expired_stock: i64,
    pub quarantined_stock: i64,
    pub batch_count: i64,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MedicineFilter {
    pub search: Option<String>,
    pub category_id: Option<String>,
    pub manufacturer_id: Option<String>,
    pub generic_id: Option<String>,
    pub dosage_form: Option<String>,
    pub is_active: Option<bool>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpsertMedicineInput {
    pub id: Option<String>,
    pub sku: Option<String>,
    pub name: String,
    pub brand_name: Option<String>,
    pub generic_id: Option<String>,
    pub manufacturer_id: Option<String>,
    pub category_id: Option<String>,
    pub dosage_form: Option<String>,
    pub strength: Option<String>,
    pub packaging: Option<String>,
    pub base_unit_id: Option<String>,
    pub pack_size: Option<i64>,
    pub strips_per_box: Option<i64>,
    pub tablets_per_strip: Option<i64>,
    pub barcode: Option<String>,
    pub default_purchase_price_minor: i64,
    pub default_selling_price_minor: i64,
    pub tax_rate_id: Option<String>,
    pub reorder_level: i64,
    pub prescription_type: String,
    pub is_active: Option<bool>,
    pub description: Option<String>,
    #[serde(default)]
    pub rack_location: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CsvMedicineRow {
    pub row_number: usize,
    pub name: String,
    pub brand_name: Option<String>,
    pub generic_name: Option<String>,
    pub manufacturer_name: Option<String>,
    pub category_name: Option<String>,
    pub dosage_form: Option<String>,
    pub strength: Option<String>,
    pub packaging: Option<String>,
    pub unit_name: Option<String>,
    pub pack_size: i64,
    #[serde(default)]
    pub strips_per_box: Option<i64>,
    #[serde(default)]
    pub tablets_per_strip: Option<i64>,
    pub barcode: Option<String>,
    pub default_purchase_price_minor: i64,
    pub default_selling_price_minor: i64,
    pub reorder_level: i64,
    pub prescription_type: String,
    pub is_active: bool,
    pub description: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CsvIssueRow {
    pub row_number: usize,
    pub name: String,
    pub barcode: Option<String>,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CsvImportPreview {
    pub total_rows: usize,
    pub valid_rows: Vec<CsvMedicineRow>,
    pub invalid_rows: Vec<CsvIssueRow>,
    pub duplicate_rows: Vec<CsvIssueRow>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CommitCsvImportInput {
    pub rows: Vec<CsvMedicineRow>,
    pub skip_duplicates: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CsvImportSummary {
    pub imported_count: usize,
    pub skipped_duplicates: usize,
}

fn today_business_date(conn: &rusqlite::Connection) -> String {
    let tz: String = conn
        .query_row(
            "SELECT timezone FROM pharmacy_settings LIMIT 1",
            [],
            |r| r.get(0),
        )
        .unwrap_or_else(|_| "Asia/Karachi".to_string());
    if tz == "Asia/Karachi" {
        (Utc::now() + chrono::Duration::hours(5))
            .format("%Y-%m-%d")
            .to_string()
    } else {
        Utc::now().format("%Y-%m-%d").to_string()
    }
}

pub fn list_medicines(ctx: &AppContext, filter: MedicineFilter) -> CoreResult<Vec<MedicineDto>> {
    ctx.session.require_permission("medicine.view")?;
    let conn = ctx.db.lock_conn()?;
    let today = today_business_date(&conn);

    let search = filter
        .search
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| format!("%{}%", s.to_lowercase()));
    let active_int = filter.is_active.map(|b| if b { 1_i64 } else { 0_i64 });

    let mut stmt = conn.prepare(
        "SELECT
            m.id, m.sku, m.name, m.brand_name,
            m.generic_id, g.name,
            m.manufacturer_id, mfr.name,
            m.category_id, c.name,
            m.dosage_form, m.strength, m.packaging,
            m.base_unit_id, u.name, u.abbreviation,
            m.pack_size, m.strips_per_box, m.tablets_per_strip, m.barcode,
            m.default_purchase_price_minor, m.default_selling_price_minor,
            m.tax_rate_id, tr.name, COALESCE(tr.rate_bps, 0),
            m.reorder_level, m.prescription_type, m.is_active, m.description,
            COALESCE((
                SELECT SUM(bi.quantity_on_hand - bi.reserved_quantity)
                FROM batch_inventory bi
                JOIN medicine_batches mb ON mb.id = bi.batch_id
                WHERE mb.medicine_id = m.id AND mb.status = 'ACTIVE' AND mb.expiry_date >= ?1
            ), 0) AS sellable_stock,
            COALESCE((
                SELECT SUM(bi.quantity_on_hand)
                FROM batch_inventory bi
                JOIN medicine_batches mb ON mb.id = bi.batch_id
                WHERE mb.medicine_id = m.id AND (mb.status = 'EXPIRED' OR (mb.status = 'ACTIVE' AND mb.expiry_date < ?1))
            ), 0) AS expired_stock,
            COALESCE((
                SELECT SUM(bi.quantity_on_hand)
                FROM batch_inventory bi
                JOIN medicine_batches mb ON mb.id = bi.batch_id
                WHERE mb.medicine_id = m.id AND mb.status = 'QUARANTINED'
            ), 0) AS quarantined_stock,
            (SELECT COUNT(*) FROM medicine_batches mb WHERE mb.medicine_id = m.id) AS batch_count,
            m.created_at, m.updated_at, m.rack_location
         FROM medicines m
         LEFT JOIN generic_medicines g ON g.id = m.generic_id
         LEFT JOIN manufacturers mfr ON mfr.id = m.manufacturer_id
         LEFT JOIN medicine_categories c ON c.id = m.category_id
         LEFT JOIN medicine_units u ON u.id = m.base_unit_id
         LEFT JOIN tax_rates tr ON tr.id = m.tax_rate_id
         WHERE (?2 IS NULL OR (
                lower(m.name) LIKE ?2
                OR lower(COALESCE(m.brand_name, '')) LIKE ?2
                OR lower(COALESCE(g.name, '')) LIKE ?2
                OR lower(COALESCE(m.barcode, '')) LIKE ?2
                OR lower(m.sku) LIKE ?2
         ))
         AND (?3 IS NULL OR m.category_id = ?3)
         AND (?4 IS NULL OR m.manufacturer_id = ?4)
         AND (?5 IS NULL OR m.generic_id = ?5)
         AND (?6 IS NULL OR lower(COALESCE(m.dosage_form, '')) = lower(?6))
         AND (?7 IS NULL OR m.is_active = ?7)
         ORDER BY m.name COLLATE NOCASE ASC",
    )?;

    let rows = stmt
        .query_map(
            rusqlite::params![
                today,
                search,
                clean_opt(filter.category_id.as_deref()),
                clean_opt(filter.manufacturer_id.as_deref()),
                clean_opt(filter.generic_id.as_deref()),
                clean_opt(filter.dosage_form.as_deref()),
                active_int,
            ],
            |r| {
                Ok(MedicineDto {
                    id: r.get(0)?,
                    sku: r.get(1)?,
                    name: r.get(2)?,
                    brand_name: r.get(3)?,
                    generic_id: r.get(4)?,
                    generic_name: r.get(5)?,
                    manufacturer_id: r.get(6)?,
                    manufacturer_name: r.get(7)?,
                    category_id: r.get(8)?,
                    category_name: r.get(9)?,
                    dosage_form: r.get(10)?,
                    strength: r.get(11)?,
                    packaging: r.get(12)?,
                    base_unit_id: r.get(13)?,
                    unit_name: r.get(14)?,
                    unit_abbr: r.get(15)?,
                    pack_size: r.get(16)?,
                    strips_per_box: r.get(17)?,
                    tablets_per_strip: r.get(18)?,
                    barcode: r.get(19)?,
                    default_purchase_price_minor: r.get(20)?,
                    default_selling_price_minor: r.get(21)?,
                    tax_rate_id: r.get(22)?,
                    tax_rate_name: r.get(23)?,
                    tax_rate_bps: r.get(24)?,
                    reorder_level: r.get(25)?,
                    prescription_type: r.get(26)?,
                    is_active: r.get::<_, i64>(27)? == 1,
                    description: r.get(28)?,
                    sellable_stock: r.get(29)?,
                    expired_stock: r.get(30)?,
                    quarantined_stock: r.get(31)?,
                    batch_count: r.get(32)?,
                    created_at: r.get(33)?,
                    updated_at: r.get(34)?,
                    rack_location: r.get(35)?,
                })
            },
        )?
        .collect::<Result<Vec<_>, _>>()?;

    Ok(rows)
}

pub fn get_medicine(ctx: &AppContext, id: &str) -> CoreResult<MedicineDto> {
    let mut all = list_medicines(ctx, MedicineFilter::default())?;
    all.retain(|m| m.id == id);
    all.into_iter()
        .next()
        .ok_or_else(|| CoreError::NotFound("Medicine not found".to_string()))
}

fn validate_and_check_duplicates(
    tx: &rusqlite::Connection,
    exclude_id: Option<&str>,
    name: &str,
    brand_name: Option<&str>,
    generic_id: Option<&str>,
    dosage_form: Option<&str>,
    strength: Option<&str>,
    barcode: Option<&str>,
    purchase_price_minor: i64,
    selling_price_minor: i64,
    pack_size: i64,
    reorder_level: i64,
    prescription_type: &str,
) -> CoreResult<()> {
    if name.len() < 2 {
        return Err(CoreError::Validation(
            "Medicine name must be at least 2 characters".to_string(),
        ));
    }
    if purchase_price_minor < 0 || selling_price_minor < 0 {
        return Err(CoreError::Validation(
            "Purchase and selling prices cannot be negative".to_string(),
        ));
    }
    if pack_size <= 0 {
        return Err(CoreError::Validation(
            "Pack size must be at least 1".to_string(),
        ));
    }
    if reorder_level < 0 {
        return Err(CoreError::Validation(
            "Reorder level cannot be negative".to_string(),
        ));
    }
    if !matches!(prescription_type, "OTC" | "RX" | "CONTROLLED") {
        return Err(CoreError::Validation(format!(
            "Invalid prescription type '{prescription_type}'. Expected OTC, RX, or CONTROLLED"
        )));
    }

    let exclude = exclude_id.unwrap_or("");

    // 1. Barcode duplicate check
    if let Some(bc) = barcode {
        let med_dup: Option<String> = tx
            .query_row(
                "SELECT name FROM medicines WHERE lower(barcode) = lower(?1) AND id != ?2 LIMIT 1",
                rusqlite::params![bc, exclude],
                |r| r.get(0),
            )
            .optional()?;
        if let Some(existing_name) = med_dup {
            return Err(CoreError::Conflict(format!(
                "Barcode '{bc}' is already assigned to '{existing_name}'"
            )));
        }
        let alt_dup: Option<String> = tx
            .query_row(
                "SELECT m.name FROM medicine_barcodes mb
                 JOIN medicines m ON m.id = mb.medicine_id
                 WHERE lower(mb.barcode) = lower(?1) AND m.id != ?2 LIMIT 1",
                rusqlite::params![bc, exclude],
                |r| r.get(0),
            )
            .optional()?;
        if let Some(existing_name) = alt_dup {
            return Err(CoreError::Conflict(format!(
                "Barcode '{bc}' is already assigned to '{existing_name}'"
            )));
        }
    }

    // 2. Medicine name + strength duplicate check
    let strength_norm = strength.unwrap_or("");
    let name_dup: i64 = tx.query_row(
        "SELECT COUNT(*) FROM medicines
         WHERE lower(name) = lower(?1)
           AND lower(COALESCE(strength, '')) = lower(?2)
           AND id != ?3",
        rusqlite::params![name, strength_norm, exclude],
        |r| r.get(0),
    )?;
    if name_dup > 0 {
        let s_disp = if strength_norm.is_empty() {
            "(no strength)".to_string()
        } else {
            strength_norm.to_string()
        };
        return Err(CoreError::Conflict(format!(
            "A medicine named '{name}' with strength '{s_disp}' already exists"
        )));
    }

    // 3. Brand + generic + dosage form combination duplicate check (when all three specified)
    if let (Some(brand), Some(gen_id), Some(form)) = (brand_name, generic_id, dosage_form) {
        let combo_dup: Option<String> = tx
            .query_row(
                "SELECT name FROM medicines
                 WHERE lower(COALESCE(brand_name, '')) = lower(?1)
                   AND generic_id = ?2
                   AND lower(COALESCE(dosage_form, '')) = lower(?3)
                   AND lower(COALESCE(strength, '')) = lower(?4)
                   AND id != ?5
                 LIMIT 1",
                rusqlite::params![brand, gen_id, form, strength_norm, exclude],
                |r| r.get(0),
            )
            .optional()?;
        if let Some(existing) = combo_dup {
            return Err(CoreError::Conflict(format!(
                "Combination of brand '{brand}', generic, dosage form '{form}', and strength already exists as '{existing}'"
            )));
        }
    }

    Ok(())
}

pub fn upsert_medicine(ctx: &AppContext, input: UpsertMedicineInput) -> CoreResult<MedicineDto> {
    let session = ctx.session.require_permission("medicine.manage")?;

    let name = input.name.trim().to_string();
    let brand_name = clean_opt(input.brand_name.as_deref());
    let generic_id = clean_opt(input.generic_id.as_deref());
    let manufacturer_id = clean_opt(input.manufacturer_id.as_deref());
    let category_id = clean_opt(input.category_id.as_deref());
    let dosage_form = clean_opt(input.dosage_form.as_deref());
    let strength = clean_opt(input.strength.as_deref());
    let packaging = clean_opt(input.packaging.as_deref());
    let base_unit_id = clean_opt(input.base_unit_id.as_deref());
    let (pack_size, strips_per_box, tablets_per_strip) = match (input.strips_per_box, input.tablets_per_strip) {
        (Some(s), Some(t)) if s > 0 && t > 0 => (s.saturating_mul(t), s, t),
        (Some(s), None) if s > 0 => {
            let p = input.pack_size.unwrap_or(s).max(1);
            let t = (p / s).max(1);
            (s.saturating_mul(t), s, t)
        }
        (None, Some(t)) if t > 0 => (t, 1, t),
        _ => {
            let p = input.pack_size.unwrap_or(1);
            (p, 1, p.max(1))
        }
    };
    let barcode = clean_opt(input.barcode.as_deref());
    let tax_rate_id = clean_opt(input.tax_rate_id.as_deref());
    let prescription_type = input.prescription_type.trim().to_uppercase();
    let is_active = input.is_active.unwrap_or(true);
    let description = clean_opt(input.description.as_deref());
    let now = Utc::now().to_rfc3339();

    let id = ctx.db.with_tx(|tx| {
        validate_and_check_duplicates(
            tx,
            input.id.as_deref(),
            &name,
            brand_name.as_deref(),
            generic_id.as_deref(),
            dosage_form.as_deref(),
            strength.as_deref(),
            barcode.as_deref(),
            input.default_purchase_price_minor,
            input.default_selling_price_minor,
            pack_size,
            input.reorder_level,
            &prescription_type,
        )?;

        let id = match input.id {
            Some(existing_id) => {
                let sku = clean_opt(input.sku.as_deref());
                let updated = tx.execute(
                    "UPDATE medicines SET
                        sku = COALESCE(?1, sku),
                        name = ?2,
                        brand_name = ?3,
                        generic_id = ?4,
                        manufacturer_id = ?5,
                        category_id = ?6,
                        dosage_form = ?7,
                        strength = ?8,
                        packaging = ?9,
                        base_unit_id = ?10,
                        pack_size = ?11,
                        strips_per_box = ?12,
                        tablets_per_strip = ?13,
                        barcode = ?14,
                        default_purchase_price_minor = ?15,
                        default_selling_price_minor = ?16,
                        tax_rate_id = ?17,
                        reorder_level = ?18,
                        prescription_type = ?19,
                        is_active = ?20,
                        description = ?21,
                        rack_location = ?22,
                        updated_at = ?23
                     WHERE id = ?24",
                    rusqlite::params![
                        sku,
                        name,
                        brand_name,
                        generic_id,
                        manufacturer_id,
                        category_id,
                        dosage_form,
                        strength,
                        packaging,
                        base_unit_id,
                        pack_size,
                        strips_per_box,
                        tablets_per_strip,
                        barcode,
                        input.default_purchase_price_minor,
                        input.default_selling_price_minor,
                        tax_rate_id,
                        input.reorder_level,
                        prescription_type,
                        if is_active { 1 } else { 0 },
                        description,
                        clean_opt(input.rack_location.as_deref()),
                        now,
                        existing_id,
                    ],
                )?;
                if updated == 0 {
                    return Err(CoreError::NotFound("Medicine not found".to_string()));
                }
                existing_id
            }
            None => {
                let new_id = Uuid::new_v4().to_string();
                let sku = clean_opt(input.sku.as_deref()).unwrap_or_else(|| {
                    format!("MED-{}", &new_id[..8].to_uppercase())
                });
                tx.execute(
                    "INSERT INTO medicines (
                        id, sku, name, brand_name, generic_id, manufacturer_id, category_id,
                        dosage_form, strength, packaging, base_unit_id, pack_size, strips_per_box, tablets_per_strip, barcode,
                        default_purchase_price_minor, default_selling_price_minor, tax_rate_id,
                        reorder_level, prescription_type, is_active, description, rack_location, created_at, updated_at
                    ) VALUES (
                        ?1, ?2, ?3, ?4, ?5, ?6, ?7,
                        ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15,
                        ?16, ?17, ?18,
                        ?19, ?20, ?21, ?22, ?23, ?24, ?24
                    )",
                    rusqlite::params![
                        new_id,
                        sku,
                        name,
                        brand_name,
                        generic_id,
                        manufacturer_id,
                        category_id,
                        dosage_form,
                        strength,
                        packaging,
                        base_unit_id,
                        pack_size,
                        strips_per_box,
                        tablets_per_strip,
                        barcode,
                        input.default_purchase_price_minor,
                        input.default_selling_price_minor,
                        tax_rate_id,
                        input.reorder_level,
                        prescription_type,
                        if is_active { 1 } else { 0 },
                        description,
                        clean_opt(input.rack_location.as_deref()),
                        now,
                    ],
                )?;
                new_id
            }
        };

        record_audit(
            tx,
            Some(&session.user_id),
            &session.username,
            "MEDICINE_UPSERT",
            "medicines",
            Some("medicine"),
            Some(&id),
            &format!("Saved medicine '{}'", name),
            Some(&json!({ "name": name, "barcode": barcode, "isActive": is_active })),
        )?;
        Ok(id)
    })?;

    get_medicine(ctx, &id)
}

pub fn set_medicine_active(ctx: &AppContext, id: &str, is_active: bool) -> CoreResult<MedicineDto> {
    let session = ctx.session.require_permission("medicine.manage")?;
    let now = Utc::now().to_rfc3339();
    ctx.db.with_tx(|tx| {
        let name: String = tx
            .query_row(
                "SELECT name FROM medicines WHERE id = ?1",
                rusqlite::params![id],
                |r| r.get(0),
            )
            .optional()?
            .ok_or_else(|| CoreError::NotFound("Medicine not found".to_string()))?;

        tx.execute(
            "UPDATE medicines SET is_active = ?1, updated_at = ?2 WHERE id = ?3",
            rusqlite::params![if is_active { 1 } else { 0 }, now, id],
        )?;

        record_audit(
            tx,
            Some(&session.user_id),
            &session.username,
            if is_active { "MEDICINE_ACTIVATE" } else { "MEDICINE_DEACTIVATE" },
            "medicines",
            Some("medicine"),
            Some(id),
            &format!(
                "{} medicine '{}'",
                if is_active { "Activated" } else { "Deactivated" },
                name
            ),
            None,
        )?;
        Ok(())
    })?;
    get_medicine(ctx, id)
}

pub fn export_medicines_csv(ctx: &AppContext, filter: MedicineFilter) -> CoreResult<String> {
    ctx.session.require_permission("medicine.export")?;
    let rows = list_medicines(ctx, filter)?;
    let mut lines = Vec::with_capacity(rows.len() + 1);
    lines.push(
        [
            "sku",
            "name",
            "brand_name",
            "generic_name",
            "manufacturer_name",
            "category_name",
            "dosage_form",
            "strength",
            "packaging",
            "unit_name",
            "pack_size",
            "barcode",
            "purchase_price",
            "selling_price",
            "reorder_level",
            "prescription_type",
            "is_active",
            "sellable_stock",
            "description",
        ]
        .join(","),
    );

    for m in rows {
        let cols = [
            format_csv_field(&m.sku),
            format_csv_field(&m.name),
            format_csv_field(m.brand_name.as_deref().unwrap_or("")),
            format_csv_field(m.generic_name.as_deref().unwrap_or("")),
            format_csv_field(m.manufacturer_name.as_deref().unwrap_or("")),
            format_csv_field(m.category_name.as_deref().unwrap_or("")),
            format_csv_field(m.dosage_form.as_deref().unwrap_or("")),
            format_csv_field(m.strength.as_deref().unwrap_or("")),
            format_csv_field(m.packaging.as_deref().unwrap_or("")),
            format_csv_field(m.unit_name.as_deref().unwrap_or("")),
            m.pack_size.to_string(),
            format_csv_field(m.barcode.as_deref().unwrap_or("")),
            format_minor_decimal(m.default_purchase_price_minor),
            format_minor_decimal(m.default_selling_price_minor),
            m.reorder_level.to_string(),
            format_csv_field(&m.prescription_type),
            if m.is_active { "true".to_string() } else { "false".to_string() },
            m.sellable_stock.to_string(),
            format_csv_field(m.description.as_deref().unwrap_or("")),
        ];
        lines.push(cols.join(","));
    }

    Ok(lines.join("\n"))
}

pub fn preview_medicine_csv(ctx: &AppContext, csv_content: &str) -> CoreResult<CsvImportPreview> {
    ctx.session.require_permission("medicine.import")?;
    let grid = parse_csv(csv_content)?;
    if grid.len() < 2 {
        return Err(CoreError::Validation(
            "CSV must include a header row and at least one data row".to_string(),
        ));
    }

    let headers: Vec<String> = grid[0].iter().map(|h| h.to_lowercase()).collect();
    let idx = |key: &str| headers.iter().position(|h| h == key);
    let Some(name_col) = idx("name") else {
        return Err(CoreError::Validation(
            "CSV header must include a 'name' column".to_string(),
        ));
    };

    let conn = ctx.db.lock_conn()?;
    let mut seen_barcodes: HashSet<String> = HashSet::new();
    let mut seen_name_strength: HashSet<(String, String)> = HashSet::new();

    let mut valid_rows = Vec::new();
    let mut invalid_rows = Vec::new();
    let mut duplicate_rows = Vec::new();

    for (offset, row) in grid.iter().skip(1).enumerate() {
        let row_number = offset + 2;
        let get_col = |col: Option<usize>| -> Option<String> {
            col.and_then(|i| row.get(i))
                .map(|s| s.trim())
                .filter(|s| !s.is_empty())
                .map(ToOwned::to_owned)
        };

        let name = get_col(Some(name_col)).unwrap_or_default();
        let barcode = get_col(idx("barcode"));
        let strength = get_col(idx("strength"));

        if name.len() < 2 {
            invalid_rows.push(CsvIssueRow {
                row_number,
                name,
                barcode,
                reason: "Medicine name must be at least 2 characters".to_string(),
            });
            continue;
        }

        let purchase_price_minor = match get_col(idx("purchase_price")) {
            Some(v) => match parse_decimal_minor(&v) {
                Ok(m) => m,
                Err(e) => {
                    invalid_rows.push(CsvIssueRow {
                        row_number,
                        name,
                        barcode,
                        reason: format!("Invalid purchase_price: {e}"),
                    });
                    continue;
                }
            },
            None => 0,
        };

        let selling_price_minor = match get_col(idx("selling_price")) {
            Some(v) => match parse_decimal_minor(&v) {
                Ok(m) => m,
                Err(e) => {
                    invalid_rows.push(CsvIssueRow {
                        row_number,
                        name,
                        barcode,
                        reason: format!("Invalid selling_price: {e}"),
                    });
                    continue;
                }
            },
            None => 0,
        };

        let pack_size = match get_col(idx("pack_size")) {
            Some(v) => match v.parse::<i64>() {
                Ok(p) if p > 0 => p,
                _ => {
                    invalid_rows.push(CsvIssueRow {
                        row_number,
                        name,
                        barcode,
                        reason: "pack_size must be a positive integer".to_string(),
                    });
                    continue;
                }
            },
            None => 1,
        };

        let reorder_level = match get_col(idx("reorder_level")) {
            Some(v) => match v.parse::<i64>() {
                Ok(r) if r >= 0 => r,
                _ => {
                    invalid_rows.push(CsvIssueRow {
                        row_number,
                        name,
                        barcode,
                        reason: "reorder_level must be >= 0".to_string(),
                    });
                    continue;
                }
            },
            None => 10,
        };

        let rx_type = get_col(idx("prescription_type"))
            .unwrap_or_else(|| "OTC".to_string())
            .to_uppercase();
        if !matches!(rx_type.as_str(), "OTC" | "RX" | "CONTROLLED") {
            invalid_rows.push(CsvIssueRow {
                row_number,
                name,
                barcode,
                reason: format!("Invalid prescription_type '{rx_type}' (use OTC, RX, or CONTROLLED)"),
            });
            continue;
        }

        let is_active = match get_col(idx("is_active")).map(|s| s.to_lowercase()).as_deref() {
            Some("false") | Some("0") | Some("no") | Some("inactive") => false,
            _ => true,
        };

        // Check in-file & DB duplicates
        let mut dup_reason: Option<String> = None;
        if let Some(ref bc) = barcode {
            let bc_low = bc.to_lowercase();
            if !seen_barcodes.insert(bc_low.clone()) {
                dup_reason = Some(format!("Duplicate barcode '{bc}' inside CSV"));
            } else {
                let exists: i64 = conn.query_row(
                    "SELECT COUNT(*) FROM medicines WHERE lower(barcode) = ?1",
                    rusqlite::params![bc_low],
                    |r| r.get(0),
                )?;
                if exists > 0 {
                    dup_reason = Some(format!("Barcode '{bc}' already exists in catalog"));
                }
            }
        }

        if dup_reason.is_none() {
            let key = (
                name.to_lowercase(),
                strength.as_deref().unwrap_or("").to_lowercase(),
            );
            if !seen_name_strength.insert(key.clone()) {
                dup_reason = Some(format!("Duplicate medicine + strength '{}' inside CSV", name));
            } else {
                let exists: i64 = conn.query_row(
                    "SELECT COUNT(*) FROM medicines WHERE lower(name) = ?1 AND lower(COALESCE(strength, '')) = ?2",
                    rusqlite::params![key.0, key.1],
                    |r| r.get(0),
                )?;
                if exists > 0 {
                    dup_reason = Some(format!("Medicine '{name}' with matching strength already exists"));
                }
            }
        }

        if let Some(reason) = dup_reason {
            duplicate_rows.push(CsvIssueRow {
                row_number,
                name,
                barcode,
                reason,
            });
            continue;
        }

        valid_rows.push(CsvMedicineRow {
            row_number,
            name,
            brand_name: get_col(idx("brand_name")),
            generic_name: get_col(idx("generic_name")),
            manufacturer_name: get_col(idx("manufacturer_name")),
            category_name: get_col(idx("category_name")),
            dosage_form: get_col(idx("dosage_form")),
            strength,
            packaging: get_col(idx("packaging")),
            unit_name: get_col(idx("unit_name")),
            pack_size,
            strips_per_box: Some(1),
            tablets_per_strip: Some(pack_size),
            barcode,
            default_purchase_price_minor: purchase_price_minor,
            default_selling_price_minor: selling_price_minor,
            reorder_level,
            prescription_type: rx_type,
            is_active,
            description: get_col(idx("description")),
        });
    }

    Ok(CsvImportPreview {
        total_rows: grid.len() - 1,
        valid_rows,
        invalid_rows,
        duplicate_rows,
    })
}

pub fn commit_medicine_csv(
    ctx: &AppContext,
    input: CommitCsvImportInput,
) -> CoreResult<CsvImportSummary> {
    let session = ctx.session.require_permission("medicine.import")?;
    if input.rows.is_empty() {
        return Err(CoreError::Validation(
            "No valid medicine rows selected to import".to_string(),
        ));
    }

    let now = Utc::now().to_rfc3339();
    ctx.db.with_tx(|tx| {
        let mut imported_count = 0_usize;
        let mut skipped_duplicates = 0_usize;

        for row in &input.rows {
            let name = row.name.trim();
            let barcode = clean_opt(row.barcode.as_deref());
            let strength = clean_opt(row.strength.as_deref());
            let brand_name = clean_opt(row.brand_name.as_deref());
            let dosage_form = clean_opt(row.dosage_form.as_deref());

            let generic_id = resolve_or_create_generic(tx, row.generic_name.as_deref())?;
            let manufacturer_id =
                resolve_or_create_manufacturer(tx, row.manufacturer_name.as_deref())?;
            let category_id = resolve_or_create_category(tx, row.category_name.as_deref())?;
            let base_unit_id = resolve_unit(tx, row.unit_name.as_deref())?;

            let check = validate_and_check_duplicates(
                tx,
                None,
                name,
                brand_name.as_deref(),
                generic_id.as_deref(),
                dosage_form.as_deref(),
                strength.as_deref(),
                barcode.as_deref(),
                row.default_purchase_price_minor,
                row.default_selling_price_minor,
                row.pack_size,
                row.reorder_level,
                &row.prescription_type,
            );

            match check {
                Err(CoreError::Conflict(_)) if input.skip_duplicates => {
                    skipped_duplicates += 1;
                    continue;
                }
                Err(e) => return Err(e),
                Ok(()) => {}
            }

            let new_id = Uuid::new_v4().to_string();
            let sku = format!("MED-{}", &new_id[..8].to_uppercase());
            let strips_per_box = row.strips_per_box.unwrap_or(1).max(1);
            let tablets_per_strip = row.tablets_per_strip.unwrap_or(row.pack_size).max(1);
            tx.execute(
                "INSERT INTO medicines (
                    id, sku, name, brand_name, generic_id, manufacturer_id, category_id,
                    dosage_form, strength, packaging, base_unit_id, pack_size, strips_per_box, tablets_per_strip, barcode,
                    default_purchase_price_minor, default_selling_price_minor, tax_rate_id,
                    reorder_level, prescription_type, is_active, description, created_at, updated_at
                 ) VALUES (
                    ?1, ?2, ?3, ?4, ?5, ?6, ?7,
                    ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15,
                    ?16, ?17, 'tax-exempt',
                    ?18, ?19, ?20, ?21, ?22, ?22
                 )",
                rusqlite::params![
                    new_id,
                    sku,
                    name,
                    brand_name,
                    generic_id,
                    manufacturer_id,
                    category_id,
                    dosage_form,
                    strength,
                    clean_opt(row.packaging.as_deref()),
                    base_unit_id,
                    row.pack_size,
                    strips_per_box,
                    tablets_per_strip,
                    barcode,
                    row.default_purchase_price_minor,
                    row.default_selling_price_minor,
                    row.reorder_level,
                    row.prescription_type,
                    if row.is_active { 1 } else { 0 },
                    clean_opt(row.description.as_deref()),
                    now,
                ],
            )?;
            imported_count += 1;
        }

        record_audit(
            tx,
            Some(&session.user_id),
            &session.username,
            "MEDICINE_CSV_IMPORT",
            "medicines",
            Some("medicines"),
            None,
            &format!(
                "Imported {imported_count} medicine(s) from CSV (skipped {skipped_duplicates} duplicate(s))"
            ),
            Some(&json!({ "imported": imported_count, "skippedDuplicates": skipped_duplicates })),
        )?;

        Ok(CsvImportSummary {
            imported_count,
            skipped_duplicates,
        })
    })
}

fn resolve_or_create_category(
    tx: &rusqlite::Connection,
    name_opt: Option<&str>,
) -> CoreResult<Option<String>> {
    let Some(name) = clean_opt(name_opt) else {
        return Ok(None);
    };
    if let Some(id) = tx
        .query_row(
            "SELECT id FROM medicine_categories WHERE lower(name) = lower(?1) LIMIT 1",
            rusqlite::params![name],
            |r| r.get(0),
        )
        .optional()?
    {
        return Ok(Some(id));
    }
    let id = Uuid::new_v4().to_string();
    tx.execute(
        "INSERT INTO medicine_categories (id, name, is_active) VALUES (?1, ?2, 1)",
        rusqlite::params![id, name],
    )?;
    Ok(Some(id))
}

fn resolve_or_create_manufacturer(
    tx: &rusqlite::Connection,
    name_opt: Option<&str>,
) -> CoreResult<Option<String>> {
    let Some(name) = clean_opt(name_opt) else {
        return Ok(None);
    };
    if let Some(id) = tx
        .query_row(
            "SELECT id FROM manufacturers WHERE lower(name) = lower(?1) LIMIT 1",
            rusqlite::params![name],
            |r| r.get(0),
        )
        .optional()?
    {
        return Ok(Some(id));
    }
    let id = Uuid::new_v4().to_string();
    tx.execute(
        "INSERT INTO manufacturers (id, name, is_active) VALUES (?1, ?2, 1)",
        rusqlite::params![id, name],
    )?;
    Ok(Some(id))
}

fn resolve_or_create_generic(
    tx: &rusqlite::Connection,
    name_opt: Option<&str>,
) -> CoreResult<Option<String>> {
    let Some(name) = clean_opt(name_opt) else {
        return Ok(None);
    };
    if let Some(id) = tx
        .query_row(
            "SELECT id FROM generic_medicines WHERE lower(name) = lower(?1) LIMIT 1",
            rusqlite::params![name],
            |r| r.get(0),
        )
        .optional()?
    {
        return Ok(Some(id));
    }
    let id = Uuid::new_v4().to_string();
    tx.execute(
        "INSERT INTO generic_medicines (id, name, is_active) VALUES (?1, ?2, 1)",
        rusqlite::params![id, name],
    )?;
    Ok(Some(id))
}

fn resolve_unit(tx: &rusqlite::Connection, name_opt: Option<&str>) -> CoreResult<Option<String>> {
    let Some(name) = clean_opt(name_opt) else {
        return Ok(None);
    };
    if let Some(id) = tx
        .query_row(
            "SELECT id FROM medicine_units WHERE lower(name) = lower(?1) OR lower(abbreviation) = lower(?1) LIMIT 1",
            rusqlite::params![name],
            |r| r.get(0),
        )
        .optional()?
    {
        return Ok(Some(id));
    }
    let id = Uuid::new_v4().to_string();
    let abbr: String = name.chars().take(4).collect();
    tx.execute(
        "INSERT INTO medicine_units (id, name, abbreviation, conversion_factor, is_active) VALUES (?1, ?2, ?3, 1, 1)",
        rusqlite::params![id, name, abbr],
    )?;
    Ok(Some(id))
}

fn parse_decimal_minor(raw: &str) -> Result<i64, String> {
    let s = raw.trim();
    if s.is_empty() {
        return Ok(0);
    }
    if s.starts_with('-') {
        return Err("cannot be negative".to_string());
    }
    let parts: Vec<&str> = s.split('.').collect();
    if parts.len() > 2 {
        return Err("invalid decimal format".to_string());
    }
    let major: i64 = parts[0]
        .parse()
        .map_err(|_| "invalid numeric amount".to_string())?;
    let minor: i64 = if parts.len() == 2 {
        let frac = parts[1];
        if !frac.chars().all(|c| c.is_ascii_digit()) {
            return Err("invalid decimal digits".to_string());
        }
        match frac.len() {
            0 => 0,
            1 => frac.parse::<i64>().map_err(|_| "invalid".to_string())? * 10,
            2 => frac.parse::<i64>().map_err(|_| "invalid".to_string())?,
            _ => frac[..2].parse::<i64>().map_err(|_| "invalid".to_string())?,
        }
    } else {
        0
    };
    major
        .checked_mul(100)
        .and_then(|v| v.checked_add(minor))
        .ok_or_else(|| "amount overflow".to_string())
}

fn format_minor_decimal(minor: i64) -> String {
    let neg = minor < 0;
    let abs = minor.unsigned_abs();
    format!("{}{}.{:02}", if neg { "-" } else { "" }, abs / 100, abs % 100)
}

fn clean_opt(value: Option<&str>) -> Option<String> {
    value
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned)
}
