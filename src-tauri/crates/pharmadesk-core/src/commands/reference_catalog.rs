use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::io::{BufRead, BufReader, Cursor};
use std::path::Path;

use chrono::Utc;
use rusqlite::OptionalExtension;
use serde::Serialize;
use serde_json::json;
use uuid::Uuid;

use crate::audit::record_audit;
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
    pub strips_per_box: i64,
    pub tablets_per_strip: i64,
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
    // Extract the first numeric token (handles "Rs 1,011", "₹335.68", "MRP ₹381.46 Save 12 %")
    let mut token = String::new();
    let mut started = false;
    let mut seen_dot = false;
    for c in raw.chars() {
        if c.is_ascii_digit() {
            started = true;
            token.push(c);
        } else if c == ',' && started {
            continue;
        } else if c == '.' && started && !seen_dot {
            seen_dot = true;
            token.push(c);
        } else if started {
            break;
        }
    }
    if token.is_empty() {
        return 0;
    }
    if let Ok(v) = token.parse::<f64>() {
        if v.is_finite() && v >= 0.0 {
            return (v * 100.0).round() as i64;
        }
    }
    0
}

fn clean_category_name(raw: Option<String>) -> Option<String> {
    let s = raw?;
    let trimmed = s.trim();
    // Strip trailing count like "ADHD (7)"
    if let Some(idx) = trimmed.rfind(" (") {
        if trimmed.ends_with(')') && trimmed[idx + 2..trimmed.len() - 1].chars().all(|c| c.is_ascii_digit()) {
            let base = trimmed[..idx].trim();
            if !base.is_empty() {
                return Some(base.to_string());
            }
        }
    }
    Some(trimmed.to_string())
}

fn clean_manufacturer(raw: Option<String>) -> Option<String> {
    let s = raw?;
    let trimmed = s.trim().trim_start_matches('*').trim();
    let cleaned = trimmed
        .strip_prefix("Mkt:")
        .or_else(|| trimmed.strip_prefix("Mkt :"))
        .unwrap_or(trimmed)
        .trim();
    if cleaned.is_empty() {
        None
    } else {
        Some(cleaned.to_string())
    }
}

fn clean_generic_name(raw: Option<String>) -> Option<String> {
    let s = raw?;
    let trimmed = s.trim();
    let cleaned = trimmed
        .strip_prefix("Generic Name")
        .unwrap_or(trimmed)
        .trim();
    if cleaned.is_empty() {
        None
    } else {
        Some(cleaned.to_string())
    }
}

fn normalize_rx_type(s: Option<&str>) -> String {
    let upper = clean_opt(s).unwrap_or_default().to_ascii_uppercase();
    if upper.contains("CONTROLLED") || upper.contains("NARCOTIC") {
        "CONTROLLED".to_string()
    } else if upper.contains("RX") || upper.contains("PRESCRIPTION") {
        "RX".to_string()
    } else {
        "OTC".to_string()
    }
}

fn is_availability_marker(s: &str) -> bool {
    matches!(
        s.trim().to_ascii_lowercase().as_str(),
        "available" | "sold out" | "add to cart" | "out of stock"
    )
}

fn parse_pack_size_and_form(
    raw_pack: Option<&str>,
    fallback_avail: Option<&str>,
    med_name: &str,
) -> (i64, i64, i64, Option<String>) {
    let pack_str = raw_pack
        .map(str::trim)
        .filter(|s| !s.is_empty() && !is_availability_marker(s))
        .or_else(|| {
            fallback_avail
                .map(str::trim)
                .filter(|s| !s.is_empty() && !is_availability_marker(s))
        });

    let lower_name = med_name.to_ascii_lowercase();
    let lower_pack = pack_str.unwrap_or("").to_ascii_lowercase();

    let inferred_form = if lower_pack.contains("vial") || lower_pack.contains("amp") || lower_name.contains("injection") {
        Some("Injection".to_string())
    } else if lower_pack.contains("ml") || lower_name.contains("syrup") || lower_name.contains("drop") || lower_name.contains("spray") {
        Some("Syrup / Liquid".to_string())
    } else if lower_pack.contains("gm") || lower_name.contains("cream") || lower_name.contains("gel") {
        Some("Cream / Gel".to_string())
    } else if lower_pack.contains("sachet") {
        Some("Sachet".to_string())
    } else if lower_pack.contains("doses") || lower_name.contains("inhaler") {
        Some("Inhaler".to_string())
    } else if lower_name.contains("cap") {
        Some("Capsule".to_string())
    } else {
        Some("Tablet".to_string())
    };

    let mut pack_size = 1_i64;
    let mut strips_per_box = 1_i64;
    let mut tablets_per_strip = 1_i64;
    if let Some(ps) = pack_str {
        if lower_pack.contains("ml") || lower_pack.contains("gm") {
            // e.g. "10 Ampx2ml" or "60ml" -> count leading multiplier if "x" is followed by ml, else 1
            if let Some(first_num) = ps.split(|c: char| !c.is_ascii_digit()).find(|t| !t.is_empty()) {
                if lower_pack.contains("amp") || lower_pack.contains("vial") {
                    pack_size = first_num.parse::<i64>().unwrap_or(1).max(1);
                    tablets_per_strip = pack_size;
                }
            }
        } else {
            // Extract numbers like "1x14's" -> 1 strip x 14 tabs, "3x10's" -> 3 strips x 10 tabs = 30, "12" -> 1 x 12
            let nums: Vec<i64> = ps
                .split(|c: char| !c.is_ascii_digit())
                .filter(|t| !t.is_empty())
                .filter_map(|t| t.parse::<i64>().ok())
                .filter(|n| *n > 0 && *n <= 5000)
                .collect();
            if nums.len() >= 2 && (lower_pack.contains('x') || lower_pack.contains('*')) {
                strips_per_box = nums[0].clamp(1, 500);
                tablets_per_strip = nums[1].clamp(1, 500);
                pack_size = (strips_per_box.saturating_mul(tablets_per_strip)).clamp(1, 5000);
            } else if let Some(&first) = nums.first() {
                tablets_per_strip = first.clamp(1, 5000);
                pack_size = tablets_per_strip;
            }
        }
    }

    (pack_size, strips_per_box, tablets_per_strip, inferred_form)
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
    import_reference_from_reader(
        ctx,
        BufReader::new(Cursor::new(csv_content.as_bytes())),
        replace_existing,
        Some((&user.user_id, &user.username)),
    )
}

/// Streams RFC-4180 CSV records from any `BufRead` without loading the entire file into memory.
fn stream_csv_records<R: BufRead, F>(mut reader: R, mut on_row: F) -> CoreResult<()>
where
    F: FnMut(Vec<String>) -> CoreResult<()>,
{
    let mut raw = String::new();
    let mut current_row: Vec<String> = Vec::new();
    let mut current_field = String::new();
    let mut in_quotes = false;
    let mut first_line = true;

    loop {
        raw.clear();
        let bytes_read = reader
            .read_line(&mut raw)
            .map_err(|e| CoreError::Internal(format!("Failed reading CSV line: {e}")))?;
        if bytes_read == 0 {
            break;
        }
        let mut slice = raw.as_str();
        if first_line {
            first_line = false;
            slice = slice.strip_prefix('\u{FEFF}').unwrap_or(slice);
        }

        let mut chars = slice.chars().peekable();
        while let Some(c) = chars.next() {
            if in_quotes {
                if c == '"' {
                    if chars.peek() == Some(&'"') {
                        current_field.push('"');
                        chars.next();
                    } else {
                        in_quotes = false;
                    }
                } else {
                    current_field.push(c);
                }
            } else if c == '"' {
                in_quotes = true;
            } else if c == ',' {
                current_row.push(std::mem::take(&mut current_field));
            } else if c == '\r' {
                if chars.peek() == Some(&'\n') {
                    chars.next();
                }
                current_row.push(std::mem::take(&mut current_field));
                if current_row.iter().any(|f| !f.trim().is_empty()) {
                    on_row(std::mem::take(&mut current_row))?;
                } else {
                    current_row.clear();
                }
            } else if c == '\n' {
                current_row.push(std::mem::take(&mut current_field));
                if current_row.iter().any(|f| !f.trim().is_empty()) {
                    on_row(std::mem::take(&mut current_row))?;
                } else {
                    current_row.clear();
                }
            } else {
                current_field.push(c);
            }
        }
    }

    if !current_field.is_empty() || !current_row.is_empty() {
        current_row.push(current_field);
        if current_row.iter().any(|f| !f.trim().is_empty()) {
            on_row(current_row)?;
        }
    }

    Ok(())
}

fn import_reference_from_reader<R: BufRead>(
    ctx: &AppContext,
    reader: R,
    replace_existing: bool,
    actor: Option<(&str, &str)>,
) -> CoreResult<ReferenceImportSummaryDto> {
    let now = Utc::now().to_rfc3339();
    let mut col_map: HashMap<String, usize> = HashMap::new();
    let mut header_seen = false;
    let mut total_rows = 0_usize;
    let mut inserted_count = 0_usize;
    let mut updated_count = 0_usize;
    let mut skipped_count = 0_usize;
    let mut seen_in_batch: HashSet<(String, String, i64, i64)> = HashSet::new();

    ctx.db.with_tx(|tx| {
        if replace_existing {
            tx.execute("DELETE FROM reference_medicines", [])?;
        }

        let mut insert_stmt = tx.prepare(
            "INSERT INTO reference_medicines
             (id, sku, barcode, name, brand_name, generic_name, category_name, manufacturer_name,
              dosage_form, strength, pack_size, strips_per_box, tablets_per_strip,
              default_purchase_price_minor, default_selling_price_minor,
              prescription_type, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17)",
        )?;

        stream_csv_records(reader, |row| {
            if !header_seen {
                header_seen = true;
                for (idx, h) in row.iter().enumerate() {
                    let key = h.trim().to_ascii_lowercase().replace([' ', '-'], "_");
                    if !key.is_empty() {
                        col_map.insert(key, idx);
                    }
                }
                return Ok(());
            }

            total_rows += 1;
            let get_col = |keys: &[&str]| -> Option<String> {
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

            let Some(name) = get_col(&["name", "medicine_name", "med_name", "product_name", "item_name"]) else {
                skipped_count += 1;
                return Ok(());
            };
            let barcode = get_col(&["barcode", "gtin", "ean", "upc"]);
            let sku = get_col(&["sku", "code", "item_code"]);
            let brand_name = get_col(&["brand", "brand_name"]);
            let generic_name = clean_generic_name(get_col(&["generic", "generic_name", "formula", "salt"]));
            let category_name = clean_category_name(get_col(&["category", "category_name", "group", "disease_name"]));
            let manufacturer_name = clean_manufacturer(get_col(&[
                "manufacturer",
                "manufacturer_name",
                "company",
                "drug_manufacturer",
            ]));
            let strength = get_col(&["strength", "potency", "dose"]);
            let (mut pack_size, mut strips_per_box, mut tablets_per_strip, inferred_form) = parse_pack_size_and_form(
                get_col(&["pack_size", "pack", "units_per_pack", "drug_varient"]).as_deref(),
                get_col(&["availability"]).as_deref(),
                &name,
            );
            if let Some(s) = get_col(&["strips_per_box", "strips"]).and_then(|v| v.parse::<i64>().ok()) {
                if s > 0 {
                    strips_per_box = s.clamp(1, 500);
                    pack_size = (strips_per_box.saturating_mul(tablets_per_strip)).clamp(1, 5000);
                }
            }
            if let Some(t) = get_col(&["tablets_per_strip", "units_per_strip"]).and_then(|v| v.parse::<i64>().ok()) {
                if t > 0 {
                    tablets_per_strip = t.clamp(1, 500);
                    pack_size = (strips_per_box.saturating_mul(tablets_per_strip)).clamp(1, 5000);
                }
            }
            let dosage_form = get_col(&["dosage_form", "form", "type"]).or(inferred_form);

            let price_before = parse_money_to_minor_lenient(
                get_col(&["selling_price", "mrp", "price", "retail_price", "price_before"])
                    .as_deref(),
            );
            let price_after = parse_money_to_minor_lenient(
                get_col(&["price_after", "discounted_price", "final_price"]).as_deref(),
            );
            let selling_minor = if price_before > 0 {
                price_before
            } else {
                price_after
            };

            let explicit_purchase = parse_money_to_minor_lenient(
                get_col(&["purchase_price", "cost", "cost_price", "trade_price"]).as_deref(),
            );
            let purchase_minor = if explicit_purchase > 0 {
                explicit_purchase
            } else if price_after > 0 {
                price_after
            } else {
                selling_minor
            };

            let rx_type = normalize_rx_type(
                get_col(&["prescription_type", "rx_type", "rx", "prescription_required"]).as_deref(),
            );

            let dedup_key = (
                name.to_ascii_lowercase(),
                manufacturer_name.clone().unwrap_or_default().to_ascii_lowercase(),
                pack_size,
                selling_minor,
            );
            if barcode.is_none() && !seen_in_batch.insert(dedup_key) {
                skipped_count += 1;
                return Ok(());
            }

            // Skip per-row SELECT when replacing everything for high-speed bulk import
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
                        "SELECT id FROM reference_medicines
                         WHERE LOWER(name) = LOWER(?1) AND pack_size = ?2 AND default_selling_price_minor = ?3
                         LIMIT 1",
                        rusqlite::params![name, pack_size, selling_minor],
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
                         strips_per_box = ?11,
                         tablets_per_strip = ?12,
                         default_purchase_price_minor = ?13,
                         default_selling_price_minor = ?14,
                         prescription_type = ?15,
                         updated_at = ?16
                     WHERE id = ?17",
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
                        strips_per_box,
                        tablets_per_strip,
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
                insert_stmt.execute(rusqlite::params![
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
                    strips_per_box,
                    tablets_per_strip,
                    purchase_minor,
                    selling_minor,
                    rx_type,
                    now
                ])?;
                inserted_count += 1;
            }
            Ok(())
        })?;

        if !header_seen || total_rows == 0 {
            return Err(CoreError::Validation(
                "Reference CSV must contain a header row and at least one medicine row.".to_string(),
            ));
        }

        if let Some((uid, uname)) = actor {
            record_audit(
                tx,
                Some(uid),
                uname,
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
        }
        Ok(())
    })?;

    Ok(ReferenceImportSummaryDto {
        total_rows,
        inserted_count,
        updated_count,
        skipped_count,
    })
}

pub fn import_reference_csv_file(
    ctx: &AppContext,
    file_path: &Path,
    replace_existing: bool,
) -> CoreResult<ReferenceImportSummaryDto> {
    let user = ctx
        .session
        .require_any_permission(&["inventory.adjust", "medicine.create", "medicine.import"])?;
    let file = File::open(file_path).map_err(|e| {
        CoreError::Validation(format!("Cannot open CSV file {}: {e}", file_path.display()))
    })?;
    import_reference_from_reader(
        ctx,
        BufReader::with_capacity(64 * 1024, file),
        replace_existing,
        Some((&user.user_id, &user.username)),
    )
}

/// Automatically seeds `reference_medicines` from a bundled `medicines.csv` in the app/workspace
/// folder when `reference_medicines` is empty (without requiring an active login session).
pub fn auto_import_bundled_reference_csv_if_empty(ctx: &AppContext) -> CoreResult<Option<ReferenceImportSummaryDto>> {
    let existing_count: i64 = {
        let conn = ctx.db.lock_conn()?;
        conn.query_row("SELECT COUNT(*) FROM reference_medicines", [], |r| r.get(0))?
    };
    if existing_count > 0 {
        return Ok(None);
    }

    let mut candidates = vec![ctx.data_dir.join("medicines.csv")];
    if let Ok(cwd) = std::env::current_dir() {
        candidates.push(cwd.join("medicines.csv"));
        candidates.push(cwd.join("..").join("medicines.csv"));
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            candidates.push(dir.join("medicines.csv"));
        }
    }

    let Some(found) = candidates.into_iter().find(|p| p.is_file()) else {
        return Ok(None);
    };

    let file = File::open(&found).map_err(|e| {
        CoreError::Internal(format!("Failed to open bundled medicines.csv: {e}"))
    })?;
    let summary = import_reference_from_reader(
        ctx,
        BufReader::with_capacity(64 * 1024, file),
        true,
        None,
    )?;
    Ok(Some(summary))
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
                strips_per_box, tablets_per_strip,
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
                strips_per_box: r.get(11)?,
                tablets_per_strip: r.get(12)?,
                default_purchase_price_minor: r.get(13)?,
                default_selling_price_minor: r.get(14)?,
                prescription_type: r.get(15)?,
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
