use std::collections::HashMap;

use chrono::Utc;
use rusqlite::OptionalExtension;
use serde::Serialize;
use serde_json::json;
use uuid::Uuid;

use crate::audit::record_audit;
use crate::domain::inventory::parse_csv;
use crate::error::{CoreError, CoreResult};
use crate::AppContext;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReferenceMedicineDto {
    pub id: String,
    pub sku: Option<String>,
    pub barcode: Option<String>,
    pub name: String,
    pub brand_name: Option<String>,
    pub generic_name: Option<String>,
    pub category_name: Option<String>,
    pub manufacturer_name: Option<String>,
    pub dosage_form: Option<String>,
    pub strength: Option<String>,
    pub pack_size: i64,
    pub default_purchase_price_minor: i64,
    pub default_selling_price_minor: i64,
    pub prescription_type: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReferenceCatalogStatsDto {
    pub total_count: i64,
    pub last_updated_at: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReferenceImportSummaryDto {
    pub total_rows: usize,
    pub inserted_count: usize,
    pub updated_count: usize,
    pub skipped_count: usize,
}

fn clean_opt(s: Option<&str>) -> Option<String> {
    s.map(str::trim)
        .filter(|v| !v.is_empty())
        .map(str::to_string)
}

fn parse_money_to_minor_lenient(s: Option<&str>) -> i64 {
    let Some(raw) = clean_opt(s) else {
        return 0;
    };
    let cleaned: String = raw
        .chars()
        .filter(|c| c.is_ascii_digit() || *c == '.' || *c == '-')
        .collect();
    if cleaned.is_empty() {
        return 0;
    }
    if let Ok(v) = cleaned.parse::<f64>() {
        if v.is_finite() && v >= 0.0 {
            return (v * 100.0).round() as i64;
        }
    }
    0
}

fn normalize_rx_type(s: Option<&str>) -> String {
    match clean_opt(s).unwrap_or_default().to_ascii_uppercase().as_str() {
        "RX" | "PRESCRIPTION" => "RX".to_string(),
        "CONTROLLED" | "NARCOTIC" => "CONTROLLED".to_string(),
        _ => "OTC".to_string(),
    }
}

pub fn get_reference_catalog_stats(ctx: &AppContext) -> CoreResult<ReferenceCatalogStatsDto> {
    ctx.session
        .require_any_permission(&["inventory.view", "inventory.adjust", "medicine.view"])?;
    let conn = ctx.db.lock_conn()?;
    let (total_count, last_updated_at): (i64, Option<String>) = conn.query_row(
        "SELECT COUNT(*), MAX(updated_at) FROM reference_medicines",
        [],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    Ok(ReferenceCatalogStatsDto {
        total_count,
        last_updated_at,
    })
}

pub fn import_reference_csv(
    ctx: &AppContext,
    csv_content: &str,
    replace_existing: bool,
) -> CoreResult<ReferenceImportSummaryDto> {
    let user = ctx
        .session
        .require_any_permission(&["inventory.adjust", "medicine.create", "medicine.import"])?;

    let rows = parse_csv(csv_content)?;
    if rows.len() < 2 {
        return Err(CoreError::Validation(
            "Reference CSV must contain a header row and at least one medicine row.".to_string(),
        ));
    }

    let mut col_map: HashMap<String, usize> = HashMap::new();
    for (idx, h) in rows[0].iter().enumerate() {
        let key = h.trim().to_ascii_lowercase().replace([' ', '-'], "_");
        if !key.is_empty() {
            col_map.insert(key, idx);
        }
    }

    let get_col = |row: &[String], keys: &[&str]| -> Option<String> {
        for k in keys {
            if let Some(&idx) = col_map.get(*k) {
                if let Some(val) = row.get(idx) {
                    let trimmed = val.trim();
                    if !trimmed.is_empty() {
                        return Some(trimmed.to_string());
                    }
                }
            }
        }
        None
    };

    let now = Utc::now().to_rfc3339();
    let total_rows = rows.len() - 1;
    let mut inserted_count = 0_usize;
    let mut updated_count = 0_usize;
    let mut skipped_count = 0_usize;

    ctx.db.with_tx(|tx| {
        if replace_existing {
            tx.execute("DELETE FROM reference_medicines", [])?;
        }

        for row in rows.iter().skip(1) {
            let Some(name) = get_col(row, &["name", "medicine_name", "product_name", "item_name"])
            else {
                skipped_count += 1;
                continue;
            };
            let barcode = get_col(row, &["barcode", "gtin", "ean", "upc"]);
            let sku = get_col(row, &["sku", "code", "item_code"]);
            let brand_name = get_col(row, &["brand", "brand_name"]);
            let generic_name = get_col(row, &["generic", "generic_name", "formula", "salt"]);
            let category_name = get_col(row, &["category", "category_name", "group"]);
            let manufacturer_name = get_col(row, &["manufacturer", "manufacturer_name", "company"]);
            let dosage_form = get_col(row, &["dosage_form", "form", "type"]);
            let strength = get_col(row, &["strength", "potency", "dose"]);
            let pack_size = get_col(row, &["pack_size", "pack", "units_per_pack"])
                .and_then(|v| v.parse::<i64>().ok())
                .filter(|v| *v > 0)
                .unwrap_or(1);
            let purchase_minor = parse_money_to_minor_lenient(
                get_col(row, &["purchase_price", "cost", "cost_price", "trade_price"]).as_deref(),
            );
            let selling_minor = parse_money_to_minor_lenient(
                get_col(row, &["selling_price", "mrp", "price", "retail_price"]).as_deref(),
            );
            let rx_type = normalize_rx_type(
                get_col(row, &["prescription_type", "rx_type", "rx"]).as_deref(),
            );

            // Match existing row by barcode (if present) or exact case-insensitive name
            let existing_id: Option<String> = if !replace_existing {
                if let Some(ref bc) = barcode {
                    tx.query_row(
                        "SELECT id FROM reference_medicines WHERE barcode = ?1 LIMIT 1",
                        rusqlite::params![bc],
                        |r| r.get(0),
                    )
                    .optional()?
                } else {
                    tx.query_row(
                        "SELECT id FROM reference_medicines WHERE LOWER(name) = LOWER(?1) LIMIT 1",
                        rusqlite::params![name],
                        |r| r.get(0),
                    )
                    .optional()?
                }
            } else {
                None
            };

            if let Some(eid) = existing_id {
                tx.execute(
                    "UPDATE reference_medicines
                     SET sku = COALESCE(?1, sku),
                         barcode = COALESCE(?2, barcode),
                         name = ?3,
                         brand_name = COALESCE(?4, brand_name),
                         generic_name = COALESCE(?5, generic_name),
                         category_name = COALESCE(?6, category_name),
                         manufacturer_name = COALESCE(?7, manufacturer_name),
                         dosage_form = COALESCE(?8, dosage_form),
                         strength = COALESCE(?9, strength),
                         pack_size = ?10,
                         default_purchase_price_minor = ?11,
                         default_selling_price_minor = ?12,
                         prescription_type = ?13,
                         updated_at = ?14
                     WHERE id = ?15",
                    rusqlite::params![
                        sku,
                        barcode,
                        name,
                        brand_name,
                        generic_name,
                        category_name,
                        manufacturer_name,
                        dosage_form,
                        strength,
                        pack_size,
                        purchase_minor,
                        selling_minor,
                        rx_type,
                        now,
                        eid
                    ],
                )?;
                updated_count += 1;
            } else {
                let id = Uuid::new_v4().to_string();
                tx.execute(
                    "INSERT INTO reference_medicines
                     (id, sku, barcode, name, brand_name, generic_name, category_name, manufacturer_name,
                      dosage_form, strength, pack_size, default_purchase_price_minor, default_selling_price_minor,
                      prescription_type, updated_at)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)",
                    rusqlite::params![
                        id,
                        sku,
                        barcode,
                        name,
                        brand_name,
                        generic_name,
                        category_name,
                        manufacturer_name,
                        dosage_form,
                        strength,
                        pack_size,
                        purchase_minor,
                        selling_minor,
                        rx_type,
                        now
                    ],
                )?;
                inserted_count += 1;
            }
        }

        record_audit(
            tx,
            Some(&user.user_id),
            &user.username,
            "REFERENCE_CSV_IMPORTED",
            "inventory",
            Some("reference_medicines"),
            None,
            &format!(
                "Imported reference CSV ({inserted_count} inserted, {updated_count} updated, {skipped_count} skipped)"
            ),
            Some(&json!({
                "totalRows": total_rows,
                "inserted": inserted_count,
                "updated": updated_count,
                "skipped": skipped_count,
                "replaceExisting": replace_existing
            })),
        )?;
        Ok(())
    })?;

    Ok(ReferenceImportSummaryDto {
        total_rows,
        inserted_count,
        updated_count,
        skipped_count,
    })
}

pub fn search_reference_medicines(
    ctx: &AppContext,
    query: &str,
) -> CoreResult<Vec<ReferenceMedicineDto>> {
    ctx.session
        .require_any_permission(&["inventory.view", "inventory.adjust", "medicine.view"])?;
    let q = query.trim();
    if q.is_empty() {
        return Ok(Vec::new());
    }
    let like = format!("%{}%", q.to_ascii_lowercase());
    let conn = ctx.db.lock_conn()?;
    let mut stmt = conn.prepare(
        "SELECT id, sku, barcode, name, brand_name, generic_name, category_name,
                manufacturer_name, dosage_form, strength, pack_size,
                default_purchase_price_minor, default_selling_price_minor, prescription_type
         FROM reference_medicines
         WHERE barcode = ?1
            OR LOWER(name) LIKE ?2
            OR LOWER(COALESCE(generic_name, '')) LIKE ?2
            OR LOWER(COALESCE(brand_name, '')) LIKE ?2
            OR LOWER(COALESCE(sku, '')) LIKE ?2
         ORDER BY CASE WHEN barcode = ?1 THEN 0 ELSE 1 END, name ASC
         LIMIT 20",
    )?;
    let rows = stmt
        .query_map(rusqlite::params![q, like], |r| {
            Ok(ReferenceMedicineDto {
                id: r.get(0)?,
                sku: r.get(1)?,
                barcode: r.get(2)?,
                name: r.get(3)?,
                brand_name: r.get(4)?,
                generic_name: r.get(5)?,
                category_name: r.get(6)?,
                manufacturer_name: r.get(7)?,
                dosage_form: r.get(8)?,
                strength: r.get(9)?,
                pack_size: r.get(10)?,
                default_purchase_price_minor: r.get(11)?,
                default_selling_price_minor: r.get(12)?,
                prescription_type: r.get(13)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}

pub fn clear_reference_catalog(ctx: &AppContext) -> CoreResult<usize> {
    let user = ctx
        .session
        .require_any_permission(&["inventory.adjust", "medicine.create"])?;
    ctx.db.with_tx(|tx| {
        let deleted = tx.execute("DELETE FROM reference_medicines", [])?;
        record_audit(
            tx,
            Some(&user.user_id),
            &user.username,
            "REFERENCE_CSV_CLEARED",
            "inventory",
            Some("reference_medicines"),
            None,
            &format!("Cleared {deleted} reference medicine records"),
            None,
        )?;
        Ok(deleted)
    })
}
