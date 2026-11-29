use std::collections::BTreeMap;

use chrono::{NaiveDate, Utc};
use rusqlite::OptionalExtension;
use serde::{Deserialize, Serialize};
use serde_json::json;
use uuid::Uuid;

use crate::audit::record_audit;
use crate::domain::inventory::{
    batch_cost_value_minor, classify_expiry_state, parse_iso_date, suggest_fefo_allocation,
    BatchCandidate, ExpiryState, FefoSuggestion,
};
use crate::error::{CoreError, CoreResult};
use crate::AppContext;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BatchDto {
    pub id: String,
    pub medicine_id: String,
    pub medicine_name: String,
    pub medicine_sku: String,
    pub category_name: Option<String>,
    pub branch_id: String,
    pub branch_name: String,
    pub batch_number: String,
    pub manufacturing_date: Option<String>,
    pub expiry_date: String,
    pub purchase_cost_minor: i64,
    pub selling_price_minor: i64,
    pub supplier_id: Option<String>,
    pub supplier_name: Option<String>,
    pub goods_receipt_item_id: Option<String>,
    pub status: String,
    pub expiry_state: ExpiryState,
    pub days_to_expiry: i64,
    pub quantity_on_hand: i64,
    pub reserved_quantity: i64,
    pub available_quantity: i64,
    pub cost_value_minor: i64,
    pub quarantine_reason: Option<String>,
    pub written_off_reason: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BatchFilter {
    pub medicine_id: Option<String>,
    pub branch_id: Option<String>,
    pub expiry_filter: Option<String>,
    pub search: Option<String>,
    pub warning_days: Option<i64>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateBatchInput {
    pub medicine_id: String,
    pub branch_id: Option<String>,
    pub batch_number: String,
    pub manufacturing_date: Option<String>,
    pub expiry_date: String,
    pub purchase_cost_minor: i64,
    pub selling_price_minor: i64,
    pub initial_quantity: i64,
    pub supplier_id: Option<String>,
    pub notes: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateBatchInput {
    pub batch_id: String,
    pub manufacturing_date: Option<String>,
    pub selling_price_minor: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StockMovementDto {
    pub id: String,
    pub branch_id: String,
    pub branch_name: String,
    pub medicine_id: String,
    pub medicine_name: String,
    pub batch_id: String,
    pub batch_number: String,
    pub movement_type: String,
    pub quantity_delta: i64,
    pub previous_quantity: i64,
    pub balance_after: i64,
    pub unit_cost_minor: i64,
    pub reference_type: String,
    pub reference_id: String,
    pub reason: String,
    pub created_by_username: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MovementFilter {
    pub medicine_id: Option<String>,
    pub batch_id: Option<String>,
    pub movement_type: Option<String>,
    pub limit: Option<i64>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateStockAdjustmentInput {
    pub branch_id: Option<String>,
    pub medicine_id: String,
    pub batch_id: String,
    pub quantity_delta: i64,
    pub reason_code: String,
    pub notes: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StockAdjustmentDto {
    pub id: String,
    pub adjustment_no: String,
    pub branch_name: String,
    pub medicine_id: String,
    pub medicine_name: String,
    pub batch_id: String,
    pub batch_number: String,
    pub quantity_delta: i64,
    pub reason_code: String,
    pub notes: Option<String>,
    pub created_by_username: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TransferItemInput {
    pub medicine_id: String,
    pub batch_id: String,
    pub quantity: i64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateStockTransferInput {
    pub from_branch_id: String,
    pub to_branch_id: String,
    pub notes: Option<String>,
    pub items: Vec<TransferItemInput>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StockTransferItemDto {
    pub id: String,
    pub medicine_id: String,
    pub medicine_name: String,
    pub batch_id: String,
    pub batch_number: String,
    pub expiry_date: String,
    pub quantity: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StockTransferDto {
    pub id: String,
    pub transfer_no: String,
    pub from_branch_id: String,
    pub from_branch_name: String,
    pub to_branch_id: String,
    pub to_branch_name: String,
    pub status: String,
    pub notes: Option<String>,
    pub created_by_username: String,
    pub approved_at: Option<String>,
    pub dispatched_at: Option<String>,
    pub received_at: Option<String>,
    pub cancelled_at: Option<String>,
    pub created_at: String,
    pub items: Vec<StockTransferItemDto>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MedicineValuationRow {
    pub medicine_id: String,
    pub medicine_name: String,
    pub category_name: Option<String>,
    pub sellable_qty: i64,
    pub sellable_cost_minor: i64,
    pub expired_qty: i64,
    pub expired_cost_minor: i64,
    pub quarantined_qty: i64,
    pub quarantined_cost_minor: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CategoryValuationRow {
    pub category_name: String,
    pub sellable_qty: i64,
    pub sellable_cost_minor: i64,
    pub expired_cost_minor: i64,
    pub quarantined_cost_minor: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InventoryValuationDto {
    pub business_date: String,
    pub warning_days: i64,
    pub total_sellable_qty: i64,
    pub total_sellable_cost_minor: i64,
    pub near_expiry_qty: i64,
    pub near_expiry_cost_minor: i64,
    pub expired_qty: i64,
    pub expired_cost_minor: i64,
    pub quarantined_qty: i64,
    pub quarantined_cost_minor: i64,
    pub written_off_qty: i64,
    pub medicine_breakdown: Vec<MedicineValuationRow>,
    pub category_breakdown: Vec<CategoryValuationRow>,
}

fn load_business_today_and_warning(conn: &rusqlite::Connection) -> (NaiveDate, i64, bool) {
    let row: Option<(String, i64, i64)> = conn
        .query_row(
            "SELECT timezone, expiry_warning_days, allow_negative_stock FROM pharmacy_settings LIMIT 1",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()
        .unwrap_or(None);

    let (tz, warning_days, allow_neg) = row.unwrap_or(("Asia/Karachi".to_string(), 90, 0));
    let today = if tz == "Asia/Karachi" {
        (Utc::now() + chrono::Duration::hours(5)).date_naive()
    } else {
        Utc::now().date_naive()
    };
    (today, warning_days, allow_neg == 1)
}

pub fn record_stock_movement(
    tx: &rusqlite::Connection,
    branch_id: &str,
    medicine_id: &str,
    batch_id: &str,
    movement_type: &str,
    quantity_delta: i64,
    previous_quantity: i64,
    balance_after: i64,
    unit_cost_minor: i64,
    reference_type: &str,
    reference_id: &str,
    reason: &str,
    user_id: &str,
) -> CoreResult<()> {
    tx.execute(
        "INSERT INTO stock_movements (
            id, branch_id, medicine_id, batch_id, movement_type,
            quantity_delta, previous_quantity, balance_after, unit_cost_minor,
            reference_type, reference_id, reason, created_by, created_at
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)",
        rusqlite::params![
            Uuid::new_v4().to_string(),
            branch_id,
            medicine_id,
            batch_id,
            movement_type,
            quantity_delta,
            previous_quantity,
            balance_after,
            unit_cost_minor,
            reference_type,
            reference_id,
            reason,
            user_id,
            Utc::now().to_rfc3339(),
        ],
    )?;
    Ok(())
}

/// Atomically adjusts `batch_inventory.quantity_on_hand` inside an active transaction,
/// enforcing negative-stock prevention (`WHERE quantity_on_hand + delta >= 0` when disabled)
/// so concurrent deductions cannot oversell available stock.
pub fn apply_batch_delta_tx(
    tx: &rusqlite::Connection,
    batch_id: &str,
    branch_id: &str,
    quantity_delta: i64,
    allow_negative_stock: bool,
) -> CoreResult<(i64, i64)> {
    if quantity_delta == 0 {
        return Err(CoreError::Validation(
            "Quantity change cannot be zero".to_string(),
        ));
    }

    let current: (i64, i64) = tx
        .query_row(
            "SELECT quantity_on_hand, reserved_quantity FROM batch_inventory WHERE batch_id = ?1 AND branch_id = ?2",
            rusqlite::params![batch_id, branch_id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?
        .ok_or_else(|| {
            CoreError::NotFound("Batch inventory record not found for branch".to_string())
        })?;

    let prev_qty = current.0;
    let reserved = current.1;
    let next_qty = prev_qty
        .checked_add(quantity_delta)
        .ok_or_else(|| CoreError::Validation("Quantity overflow".to_string()))?;

    if !allow_negative_stock && (next_qty < reserved || next_qty < 0) {
        return Err(CoreError::Validation(format!(
            "Insufficient available stock in batch (available: {}, requested change: {})",
            prev_qty - reserved,
            quantity_delta
        )));
    }

    let now = Utc::now().to_rfc3339();
    let updated = if allow_negative_stock {
        tx.execute(
            "UPDATE batch_inventory SET quantity_on_hand = quantity_on_hand + ?1, updated_at = ?2
             WHERE batch_id = ?3 AND branch_id = ?4",
            rusqlite::params![quantity_delta, now, batch_id, branch_id],
        )?
    } else {
        tx.execute(
            "UPDATE batch_inventory SET quantity_on_hand = quantity_on_hand + ?1, updated_at = ?2
             WHERE batch_id = ?3 AND branch_id = ?4 AND (quantity_on_hand + ?1) >= reserved_quantity",
            rusqlite::params![quantity_delta, now, batch_id, branch_id],
        )?
    };

    if updated == 0 {
        return Err(CoreError::Conflict(
            "Concurrent stock update rejected: insufficient available batch stock".to_string(),
        ));
    }

    // Update batch status between ACTIVE and DEPLETED if not expired/quarantined/written off
    let total_branch_qty: i64 = tx.query_row(
        "SELECT COALESCE(SUM(quantity_on_hand), 0) FROM batch_inventory WHERE batch_id = ?1",
        rusqlite::params![batch_id],
        |r| r.get(0),
    )?;
    if total_branch_qty <= 0 {
        tx.execute(
            "UPDATE medicine_batches SET status = 'DEPLETED', updated_at = ?1
             WHERE id = ?2 AND status = 'ACTIVE'",
            rusqlite::params![now, batch_id],
        )?;
    } else {
        tx.execute(
            "UPDATE medicine_batches SET status = 'ACTIVE', updated_at = ?1
             WHERE id = ?2 AND status = 'DEPLETED'",
            rusqlite::params![now, batch_id],
        )?;
    }

    Ok((prev_qty, next_qty))
}

pub fn list_batches(ctx: &AppContext, filter: BatchFilter) -> CoreResult<Vec<BatchDto>> {
    ctx.session.require_permission("inventory.view")?;
    let conn = ctx.db.lock_conn()?;
    let (today, default_warning_days, _) = load_business_today_and_warning(&conn);
    let warning_days = filter.warning_days.unwrap_or(default_warning_days).max(1);
    let search = filter
        .search
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| format!("%{}%", s.to_lowercase()));

    let mut stmt = conn.prepare(
        "SELECT
            mb.id, mb.medicine_id, m.name, m.sku, c.name,
            bi.branch_id, br.name,
            mb.batch_number, mb.manufacturing_date, mb.expiry_date,
            mb.purchase_cost_minor, mb.selling_price_minor,
            mb.supplier_id, s.name, mb.goods_receipt_item_id,
            mb.status, bi.quantity_on_hand, bi.reserved_quantity,
            mb.quarantine_reason, mb.written_off_reason,
            mb.created_at, mb.updated_at
         FROM medicine_batches mb
         JOIN medicines m ON m.id = mb.medicine_id
         LEFT JOIN medicine_categories c ON c.id = m.category_id
         JOIN batch_inventory bi ON bi.batch_id = mb.id
         JOIN branches br ON br.id = bi.branch_id
         LEFT JOIN suppliers s ON s.id = mb.supplier_id
         WHERE (?1 IS NULL OR mb.medicine_id = ?1)
           AND (?2 IS NULL OR bi.branch_id = ?2)
           AND (?3 IS NULL OR (
                lower(m.name) LIKE ?3
                OR lower(mb.batch_number) LIKE ?3
                OR lower(m.sku) LIKE ?3
                OR lower(COALESCE(m.barcode, '')) LIKE ?3
           ))
         ORDER BY mb.expiry_date ASC, m.name COLLATE NOCASE ASC",
    )?;

    let raw_rows = stmt
        .query_map(
            rusqlite::params![
                clean_opt(filter.medicine_id.as_deref()),
                clean_opt(filter.branch_id.as_deref()),
                search,
            ],
            |r| {
                let qty: i64 = r.get(16)?;
                let reserved: i64 = r.get(17)?;
                let cost: i64 = r.get(10)?;
                let expiry_date: String = r.get(9)?;
                let status: String = r.get(15)?;
                let expiry_state =
                    classify_expiry_state(&status, &expiry_date, qty, today, warning_days);
                let days_to_expiry = NaiveDate::parse_from_str(&expiry_date, "%Y-%m-%d")
                    .map(|d| (d - today).num_days())
                    .unwrap_or(-1);
                let cost_value_minor = batch_cost_value_minor(qty, cost).unwrap_or(0);
                Ok(BatchDto {
                    id: r.get(0)?,
                    medicine_id: r.get(1)?,
                    medicine_name: r.get(2)?,
                    medicine_sku: r.get(3)?,
                    category_name: r.get(4)?,
                    branch_id: r.get(5)?,
                    branch_name: r.get(6)?,
                    batch_number: r.get(7)?,
                    manufacturing_date: r.get(8)?,
                    expiry_date,
                    purchase_cost_minor: cost,
                    selling_price_minor: r.get(11)?,
                    supplier_id: r.get(12)?,
                    supplier_name: r.get(13)?,
                    goods_receipt_item_id: r.get(14)?,
                    status,
                    expiry_state,
                    days_to_expiry,
                    quantity_on_hand: qty,
                    reserved_quantity: reserved,
                    available_quantity: qty - reserved,
                    cost_value_minor,
                    quarantine_reason: r.get(18)?,
                    written_off_reason: r.get(19)?,
                    created_at: r.get(20)?,
                    updated_at: r.get(21)?,
                })
            },
        )?
        .collect::<Result<Vec<_>, _>>()?;

    let filtered = match filter.expiry_filter.as_deref().map(str::to_uppercase).as_deref() {
        Some("SELLABLE") => raw_rows
            .into_iter()
            .filter(|b| matches!(b.expiry_state, ExpiryState::Sellable | ExpiryState::NearExpiry))
            .collect(),
        Some("NEAR_EXPIRY") => raw_rows
            .into_iter()
            .filter(|b| b.expiry_state == ExpiryState::NearExpiry)
            .collect(),
        Some("EXPIRED") => raw_rows
            .into_iter()
            .filter(|b| b.expiry_state == ExpiryState::Expired)
            .collect(),
        Some("QUARANTINED") => raw_rows
            .into_iter()
            .filter(|b| b.expiry_state == ExpiryState::Quarantined)
            .collect(),
        Some("WRITTEN_OFF") => raw_rows
            .into_iter()
            .filter(|b| b.expiry_state == ExpiryState::WrittenOff)
            .collect(),
        _ => raw_rows,
    };

    Ok(filtered)
}

pub fn create_batch(ctx: &AppContext, input: CreateBatchInput) -> CoreResult<BatchDto> {
    let session = ctx.session.require_permission("inventory.adjust")?;
    let batch_number = input.batch_number.trim();
    if batch_number.is_empty() {
        return Err(CoreError::Validation("Batch number is required".to_string()));
    }
    let exp_date = parse_iso_date(&input.expiry_date, "Expiry date")?;
    let mfg_date = match clean_opt(input.manufacturing_date.as_deref()) {
        Some(ref s) => {
            let d = parse_iso_date(s, "Manufacturing date")?;
            if d > exp_date {
                return Err(CoreError::Validation(
                    "Manufacturing date cannot be after expiry date".to_string(),
                ));
            }
            Some(d.format("%Y-%m-%d").to_string())
        }
        None => None,
    };
    if input.purchase_cost_minor < 0 || input.selling_price_minor < 0 {
        return Err(CoreError::Validation(
            "Batch cost and selling price cannot be negative".to_string(),
        ));
    }
    if input.initial_quantity <= 0 {
        return Err(CoreError::Validation(
            "Initial batch quantity must be greater than zero".to_string(),
        ));
    }

    let branch_id = input.branch_id.unwrap_or_else(|| session.branch_id.clone());
    let now = Utc::now().to_rfc3339();
    let exp_str = exp_date.format("%Y-%m-%d").to_string();

    let batch_id = ctx.db.with_tx(|tx| {
        let med_name: String = tx
            .query_row(
                "SELECT name FROM medicines WHERE id = ?1",
                rusqlite::params![input.medicine_id],
                |r| r.get(0),
            )
            .optional()?
            .ok_or_else(|| CoreError::NotFound("Medicine not found".to_string()))?;

        let dup: i64 = tx.query_row(
            "SELECT COUNT(*) FROM medicine_batches
             WHERE medicine_id = ?1 AND lower(batch_number) = lower(?2) AND expiry_date = ?3",
            rusqlite::params![input.medicine_id, batch_number, exp_str],
            |r| r.get(0),
        )?;
        if dup > 0 {
            return Err(CoreError::Conflict(format!(
                "Batch '{batch_number}' with expiry {exp_str} already exists for '{med_name}'"
            )));
        }

        let (today, _, _) = load_business_today_and_warning(tx);
        let initial_status = if exp_date < today { "EXPIRED" } else { "ACTIVE" };
        let new_batch_id = Uuid::new_v4().to_string();

        tx.execute(
            "INSERT INTO medicine_batches (
                id, medicine_id, batch_number, manufacturing_date, expiry_date,
                purchase_cost_minor, selling_price_minor, supplier_id, status, created_at, updated_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?10)",
            rusqlite::params![
                new_batch_id,
                input.medicine_id,
                batch_number,
                mfg_date,
                exp_str,
                input.purchase_cost_minor,
                input.selling_price_minor,
                clean_opt(input.supplier_id.as_deref()),
                initial_status,
                now,
            ],
        )?;

        tx.execute(
            "INSERT INTO batch_inventory (id, batch_id, branch_id, quantity_on_hand, reserved_quantity, updated_at)
             VALUES (?1, ?2, ?3, ?4, 0, ?5)",
            rusqlite::params![
                Uuid::new_v4().to_string(),
                new_batch_id,
                branch_id,
                input.initial_quantity,
                now,
            ],
        )?;

        let reason = clean_opt(input.notes.as_deref())
            .unwrap_or_else(|| "Initial batch opening stock".to_string());
        record_stock_movement(
            tx,
            &branch_id,
            &input.medicine_id,
            &new_batch_id,
            "OPENING_STOCK",
            input.initial_quantity,
            0,
            input.initial_quantity,
            input.purchase_cost_minor,
            "batch",
            &new_batch_id,
            &reason,
            &session.user_id,
        )?;

        record_audit(
            tx,
            Some(&session.user_id),
            &session.username,
            "BATCH_CREATE",
            "inventory",
            Some("medicine_batch"),
            Some(&new_batch_id),
            &format!(
                "Created batch '{}' for '{}' (qty {}, expiry {})",
                batch_number, med_name, input.initial_quantity, exp_str
            ),
            Some(&json!({
                "batchNumber": batch_number,
                "quantity": input.initial_quantity,
                "expiryDate": exp_str,
            })),
        )?;

        Ok(new_batch_id)
    })?;

    list_batches(
        ctx,
        BatchFilter {
            medicine_id: Some(input.medicine_id),
            branch_id: Some(branch_id),
            ..Default::default()
        },
    )?
    .into_iter()
    .find(|b| b.id == batch_id)
    .ok_or_else(|| CoreError::NotFound("Created batch not found".to_string()))
}

pub fn update_batch(ctx: &AppContext, input: UpdateBatchInput) -> CoreResult<BatchDto> {
    let session = ctx.session.require_permission("inventory.adjust")?;
    if input.selling_price_minor < 0 {
        return Err(CoreError::Validation(
            "Selling price cannot be negative".to_string(),
        ));
    }

    let now = Utc::now().to_rfc3339();
    ctx.db.with_tx(|tx| {
        let (med_id, batch_number, expiry_date): (String, String, String) = tx
            .query_row(
                "SELECT medicine_id, batch_number, expiry_date FROM medicine_batches WHERE id = ?1",
                rusqlite::params![input.batch_id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()?
            .ok_or_else(|| CoreError::NotFound("Batch not found".to_string()))?;

        let mfg_date = match clean_opt(input.manufacturing_date.as_deref()) {
            Some(ref s) => {
                let d = parse_iso_date(s, "Manufacturing date")?;
                let exp = parse_iso_date(&expiry_date, "Expiry date")?;
                if d > exp {
                    return Err(CoreError::Validation(
                        "Manufacturing date cannot be after expiry date".to_string(),
                    ));
                }
                Some(d.format("%Y-%m-%d").to_string())
            }
            None => None,
        };

        tx.execute(
            "UPDATE medicine_batches SET manufacturing_date = ?1, selling_price_minor = ?2, updated_at = ?3 WHERE id = ?4",
            rusqlite::params![mfg_date, input.selling_price_minor, now, input.batch_id],
        )?;

        record_audit(
            tx,
            Some(&session.user_id),
            &session.username,
            "BATCH_PRICE_UPDATE",
            "inventory",
            Some("medicine_batch"),
            Some(&input.batch_id),
            &format!("Updated batch '{}' metadata/selling price", batch_number),
            Some(&json!({ "medicineId": med_id, "sellingPriceMinor": input.selling_price_minor })),
        )?;
        Ok(())
    })?;

    list_batches(ctx, BatchFilter::default())?
        .into_iter()
        .find(|b| b.id == input.batch_id)
        .ok_or_else(|| CoreError::NotFound("Batch not found".to_string()))
}

pub fn get_fefo_suggestions(
    ctx: &AppContext,
    medicine_id: &str,
    branch_id: Option<&str>,
    requested_qty: i64,
    business_date_override: Option<&str>,
) -> CoreResult<Vec<FefoSuggestion>> {
    let session = ctx.session.require_permission("inventory.view")?;
    let target_branch = branch_id.unwrap_or(&session.branch_id);
    let conn = ctx.db.lock_conn()?;
    let (default_today, _, _) = load_business_today_and_warning(&conn);
    let today = match business_date_override {
        Some(s) => parse_iso_date(s, "Business date")?,
        None => default_today,
    };

    let mut stmt = conn.prepare(
        "SELECT mb.id, mb.batch_number, mb.expiry_date, mb.created_at, mb.status,
                (bi.quantity_on_hand - bi.reserved_quantity) AS available_qty,
                mb.purchase_cost_minor, mb.selling_price_minor
         FROM medicine_batches mb
         JOIN batch_inventory bi ON bi.batch_id = mb.id
         WHERE mb.medicine_id = ?1 AND bi.branch_id = ?2",
    )?;
    let candidates = stmt
        .query_map(rusqlite::params![medicine_id, target_branch], |r| {
            Ok(BatchCandidate {
                batch_id: r.get(0)?,
                batch_number: r.get(1)?,
                expiry_date: r.get(2)?,
                created_at: r.get(3)?,
                status: r.get(4)?,
                available_qty: r.get(5)?,
                purchase_cost_minor: r.get(6)?,
                selling_price_minor: r.get(7)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;

    suggest_fefo_allocation(&candidates, today, requested_qty)
}

pub fn create_stock_adjustment(
    ctx: &AppContext,
    input: CreateStockAdjustmentInput,
) -> CoreResult<StockAdjustmentDto> {
    let session = ctx.session.require_permission("inventory.adjust")?;
    if input.quantity_delta == 0 {
        return Err(CoreError::Validation(
            "Adjustment quantity change cannot be zero".to_string(),
        ));
    }
    let reason_code = input.reason_code.trim().to_uppercase();
    if !matches!(
        reason_code.as_str(),
        "DAMAGE" | "COUNT_VARIANCE" | "EXPIRY_WRITEOFF" | "OPENING_BALANCE" | "OTHER"
    ) {
        return Err(CoreError::Validation(format!(
            "Invalid reason_code '{reason_code}'"
        )));
    }
    let notes = input.notes.trim();
    if notes.len() < 3 {
        return Err(CoreError::Validation(
            "Mandatory adjustment reason/notes (at least 3 characters) required".to_string(),
        ));
    }

    let branch_id = input.branch_id.unwrap_or_else(|| session.branch_id.clone());
    let now = Utc::now().to_rfc3339();
    let adj_id = Uuid::new_v4().to_string();
    let adj_no = format!("ADJ-{}", &adj_id[..8].to_uppercase());

    ctx.db.with_tx(|tx| {
        let (_, _, allow_neg) = load_business_today_and_warning(tx);
        let (batch_med_id, batch_number, unit_cost_minor, batch_status): (String, String, i64, String) = tx
            .query_row(
                "SELECT medicine_id, batch_number, purchase_cost_minor, status FROM medicine_batches WHERE id = ?1",
                rusqlite::params![input.batch_id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
            )
            .optional()?
            .ok_or_else(|| CoreError::NotFound("Batch not found".to_string()))?;

        if batch_med_id != input.medicine_id {
            return Err(CoreError::Validation(
                "Selected batch does not belong to the selected medicine".to_string(),
            ));
        }
        if batch_status == "WRITTEN_OFF" {
            return Err(CoreError::Conflict(
                "Written-off batches cannot be adjusted".to_string(),
            ));
        }

        let (prev_qty, next_qty) = apply_batch_delta_tx(
            tx,
            &input.batch_id,
            &branch_id,
            input.quantity_delta,
            allow_neg,
        )?;

        tx.execute(
            "INSERT INTO stock_adjustments (
                id, adjustment_no, branch_id, medicine_id, batch_id,
                quantity_delta, reason_code, notes, approved_by, created_by, created_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?9, ?10)",
            rusqlite::params![
                adj_id,
                adj_no,
                branch_id,
                input.medicine_id,
                input.batch_id,
                input.quantity_delta,
                reason_code,
                notes,
                session.user_id,
                now,
            ],
        )?;

        let movement_type = if reason_code == "EXPIRY_WRITEOFF" {
            "EXPIRED_WRITEOFF"
        } else if reason_code == "OPENING_BALANCE" && input.quantity_delta > 0 {
            "OPENING_STOCK"
        } else if input.quantity_delta > 0 {
            "ADJUSTMENT_IN"
        } else {
            "ADJUSTMENT_OUT"
        };

        record_stock_movement(
            tx,
            &branch_id,
            &input.medicine_id,
            &input.batch_id,
            movement_type,
            input.quantity_delta,
            prev_qty,
            next_qty,
            unit_cost_minor,
            "stock_adjustment",
            &adj_id,
            &format!("{reason_code}: {notes}"),
            &session.user_id,
        )?;

        record_audit(
            tx,
            Some(&session.user_id),
            &session.username,
            "STOCK_ADJUSTMENT",
            "inventory",
            Some("stock_adjustment"),
            Some(&adj_id),
            &format!(
                "Adjusted batch '{}' by {} ({})",
                batch_number, input.quantity_delta, reason_code
            ),
            Some(&json!({
                "adjustmentNo": adj_no,
                "batchId": input.batch_id,
                "delta": input.quantity_delta,
                "previousQty": prev_qty,
                "balanceAfter": next_qty,
            })),
        )?;

        Ok(())
    })?;

    list_stock_adjustments(ctx)?
        .into_iter()
        .find(|a| a.id == adj_id)
        .ok_or_else(|| CoreError::NotFound("Adjustment not found after save".to_string()))
}

pub fn list_stock_adjustments(ctx: &AppContext) -> CoreResult<Vec<StockAdjustmentDto>> {
    ctx.session.require_permission("inventory.view")?;
    let conn = ctx.db.lock_conn()?;
    let mut stmt = conn.prepare(
        "SELECT sa.id, sa.adjustment_no, br.name, sa.medicine_id, m.name,
                sa.batch_id, mb.batch_number, sa.quantity_delta, sa.reason_code,
                sa.notes, u.username, sa.created_at
         FROM stock_adjustments sa
         JOIN branches br ON br.id = sa.branch_id
         JOIN medicines m ON m.id = sa.medicine_id
         JOIN medicine_batches mb ON mb.id = sa.batch_id
         JOIN users u ON u.id = sa.created_by
         ORDER BY sa.created_at DESC
         LIMIT 200",
    )?;
    let rows = stmt
        .query_map([], |r| {
            Ok(StockAdjustmentDto {
                id: r.get(0)?,
                adjustment_no: r.get(1)?,
                branch_name: r.get(2)?,
                medicine_id: r.get(3)?,
                medicine_name: r.get(4)?,
                batch_id: r.get(5)?,
                batch_number: r.get(6)?,
                quantity_delta: r.get(7)?,
                reason_code: r.get(8)?,
                notes: r.get(9)?,
                created_by_username: r.get(10)?,
                created_at: r.get(11)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}

pub fn list_stock_movements(
    ctx: &AppContext,
    filter: MovementFilter,
) -> CoreResult<Vec<StockMovementDto>> {
    ctx.session.require_permission("inventory.view")?;
    let conn = ctx.db.lock_conn()?;
    let limit = filter.limit.unwrap_or(250).clamp(1, 1000);
    let mut stmt = conn.prepare(
        "SELECT sm.id, sm.branch_id, br.name, sm.medicine_id, m.name,
                sm.batch_id, mb.batch_number, sm.movement_type, sm.quantity_delta,
                sm.previous_quantity, sm.balance_after, sm.unit_cost_minor,
                sm.reference_type, sm.reference_id, sm.reason, u.username, sm.created_at
         FROM stock_movements sm
         JOIN branches br ON br.id = sm.branch_id
         JOIN medicines m ON m.id = sm.medicine_id
         JOIN medicine_batches mb ON mb.id = sm.batch_id
         JOIN users u ON u.id = sm.created_by
         WHERE (?1 IS NULL OR sm.medicine_id = ?1)
           AND (?2 IS NULL OR sm.batch_id = ?2)
           AND (?3 IS NULL OR sm.movement_type = ?3)
         ORDER BY sm.created_at DESC
         LIMIT ?4",
    )?;
    let rows = stmt
        .query_map(
            rusqlite::params![
                clean_opt(filter.medicine_id.as_deref()),
                clean_opt(filter.batch_id.as_deref()),
                clean_opt(filter.movement_type.as_deref()),
                limit,
            ],
            |r| {
                Ok(StockMovementDto {
                    id: r.get(0)?,
                    branch_id: r.get(1)?,
                    branch_name: r.get(2)?,
                    medicine_id: r.get(3)?,
                    medicine_name: r.get(4)?,
                    batch_id: r.get(5)?,
                    batch_number: r.get(6)?,
                    movement_type: r.get(7)?,
                    quantity_delta: r.get(8)?,
                    previous_quantity: r.get(9)?,
                    balance_after: r.get(10)?,
                    unit_cost_minor: r.get(11)?,
                    reference_type: r.get(12)?,
                    reference_id: r.get(13)?,
                    reason: r.get(14)?,
                    created_by_username: r.get(15)?,
                    created_at: r.get(16)?,
                })
            },
        )?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}

pub fn create_stock_transfer(
    ctx: &AppContext,
    input: CreateStockTransferInput,
) -> CoreResult<StockTransferDto> {
    let session = ctx.session.require_permission("inventory.transfer")?;
    if input.from_branch_id == input.to_branch_id {
        return Err(CoreError::Validation(
            "Source and destination branches must be different".to_string(),
        ));
    }
    if input.items.is_empty() {
        return Err(CoreError::Validation(
            "Transfer must include at least one batch item".to_string(),
        ));
    }

    let now = Utc::now().to_rfc3339();
    let transfer_id = Uuid::new_v4().to_string();
    let transfer_no = format!("TRF-{}", &transfer_id[..8].to_uppercase());

    ctx.db.with_tx(|tx| {
        let from_exists: i64 = tx.query_row(
            "SELECT COUNT(*) FROM branches WHERE id = ?1 AND is_active = 1",
            rusqlite::params![input.from_branch_id],
            |r| r.get(0),
        )?;
        let to_exists: i64 = tx.query_row(
            "SELECT COUNT(*) FROM branches WHERE id = ?1 AND is_active = 1",
            rusqlite::params![input.to_branch_id],
            |r| r.get(0),
        )?;
        if from_exists == 0 || to_exists == 0 {
            return Err(CoreError::NotFound(
                "Source or destination branch not found or inactive".to_string(),
            ));
        }

        tx.execute(
            "INSERT INTO stock_transfers (
                id, transfer_no, from_branch_id, to_branch_id, status, notes, created_by, created_at
             ) VALUES (?1, ?2, ?3, ?4, 'DRAFT', ?5, ?6, ?7)",
            rusqlite::params![
                transfer_id,
                transfer_no,
                input.from_branch_id,
                input.to_branch_id,
                clean_opt(input.notes.as_deref()),
                session.user_id,
                now,
            ],
        )?;

        for item in &input.items {
            if item.quantity <= 0 {
                return Err(CoreError::Validation(
                    "Transfer item quantity must be positive".to_string(),
                ));
            }
            let avail: i64 = tx
                .query_row(
                    "SELECT (quantity_on_hand - reserved_quantity) FROM batch_inventory WHERE batch_id = ?1 AND branch_id = ?2",
                    rusqlite::params![item.batch_id, input.from_branch_id],
                    |r| r.get(0),
                )
                .optional()?
                .ok_or_else(|| {
                    CoreError::NotFound("Source batch inventory not found".to_string())
                })?;
            if avail < item.quantity {
                return Err(CoreError::Validation(format!(
                    "Insufficient stock in source branch (available: {avail}, requested: {})",
                    item.quantity
                )));
            }
            tx.execute(
                "INSERT INTO stock_transfer_items (id, transfer_id, medicine_id, batch_id, quantity)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                rusqlite::params![
                    Uuid::new_v4().to_string(),
                    transfer_id,
                    item.medicine_id,
                    item.batch_id,
                    item.quantity,
                ],
            )?;
        }

        record_audit(
            tx,
            Some(&session.user_id),
            &session.username,
            "STOCK_TRANSFER_CREATE",
            "inventory",
            Some("stock_transfer"),
            Some(&transfer_id),
            &format!("Created draft stock transfer {}", transfer_no),
            None,
        )?;
        Ok(())
    })?;

    list_stock_transfers(ctx)?
        .into_iter()
        .find(|t| t.id == transfer_id)
        .ok_or_else(|| CoreError::NotFound("Transfer not found".to_string()))
}

pub fn transition_stock_transfer(
    ctx: &AppContext,
    transfer_id: &str,
    action: &str,
) -> CoreResult<StockTransferDto> {
    let session = ctx.session.require_permission("inventory.transfer")?;
    let action_up = action.trim().to_uppercase();
    let now = Utc::now().to_rfc3339();

    ctx.db.with_tx(|tx| {
        let (transfer_no, from_branch_id, to_branch_id, current_status): (String, String, String, String) = tx
            .query_row(
                "SELECT transfer_no, from_branch_id, to_branch_id, status FROM stock_transfers WHERE id = ?1",
                rusqlite::params![transfer_id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
            )
            .optional()?
            .ok_or_else(|| CoreError::NotFound("Stock transfer not found".to_string()))?;

        let mut stmt = tx.prepare(
            "SELECT ti.medicine_id, ti.batch_id, ti.quantity, mb.purchase_cost_minor
             FROM stock_transfer_items ti
             JOIN medicine_batches mb ON mb.id = ti.batch_id
             WHERE ti.transfer_id = ?1",
        )?;
        let items = stmt
            .query_map(rusqlite::params![transfer_id], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, i64>(2)?,
                    r.get::<_, i64>(3)?,
                ))
            })?
            .collect::<Result<Vec<_>, _>>()?;
        drop(stmt);

        match (current_status.as_str(), action_up.as_str()) {
            ("DRAFT", "APPROVE") => {
                tx.execute(
                    "UPDATE stock_transfers SET status = 'APPROVED', approved_by = ?1, approved_at = ?2 WHERE id = ?3",
                    rusqlite::params![session.user_id, now, transfer_id],
                )?;
            }
            ("APPROVED", "DISPATCH") => {
                for (med_id, batch_id, qty, cost) in &items {
                    let (prev, next) = apply_batch_delta_tx(tx, batch_id, &from_branch_id, -qty, false)?;
                    record_stock_movement(
                        tx,
                        &from_branch_id,
                        med_id,
                        batch_id,
                        "TRANSFER_OUT",
                        -qty,
                        prev,
                        next,
                        *cost,
                        "stock_transfer",
                        transfer_id,
                        &format!("Dispatched transfer {transfer_no}"),
                        &session.user_id,
                    )?;
                }
                tx.execute(
                    "UPDATE stock_transfers SET status = 'IN_TRANSIT', dispatched_at = ?1 WHERE id = ?2",
                    rusqlite::params![now, transfer_id],
                )?;
            }
            ("IN_TRANSIT", "RECEIVE") => {
                for (med_id, batch_id, qty, cost) in &items {
                    let existing_dest: Option<i64> = tx
                        .query_row(
                            "SELECT quantity_on_hand FROM batch_inventory WHERE batch_id = ?1 AND branch_id = ?2",
                            rusqlite::params![batch_id, to_branch_id],
                            |r| r.get(0),
                        )
                        .optional()?;
                    let (prev, next) = match existing_dest {
                        Some(_) => apply_batch_delta_tx(tx, batch_id, &to_branch_id, *qty, false)?,
                        None => {
                            tx.execute(
                                "INSERT INTO batch_inventory (id, batch_id, branch_id, quantity_on_hand, reserved_quantity, updated_at)
                                 VALUES (?1, ?2, ?3, ?4, 0, ?5)",
                                rusqlite::params![Uuid::new_v4().to_string(), batch_id, to_branch_id, qty, now],
                            )?;
                            (0, *qty)
                        }
                    };
                    record_stock_movement(
                        tx,
                        &to_branch_id,
                        med_id,
                        batch_id,
                        "TRANSFER_IN",
                        *qty,
                        prev,
                        next,
                        *cost,
                        "stock_transfer",
                        transfer_id,
                        &format!("Received transfer {transfer_no}"),
                        &session.user_id,
                    )?;
                }
                tx.execute(
                    "UPDATE stock_transfers SET status = 'RECEIVED', received_by = ?1, received_at = ?2 WHERE id = ?3",
                    rusqlite::params![session.user_id, now, transfer_id],
                )?;
            }
            ("DRAFT" | "APPROVED", "CANCEL") => {
                tx.execute(
                    "UPDATE stock_transfers SET status = 'CANCELLED', cancelled_by = ?1, cancelled_at = ?2 WHERE id = ?3",
                    rusqlite::params![session.user_id, now, transfer_id],
                )?;
            }
            ("IN_TRANSIT", "CANCEL") => {
                // Return in-transit stock back to source branch
                for (med_id, batch_id, qty, cost) in &items {
                    let (prev, next) = apply_batch_delta_tx(tx, batch_id, &from_branch_id, *qty, false)?;
                    record_stock_movement(
                        tx,
                        &from_branch_id,
                        med_id,
                        batch_id,
                        "TRANSFER_IN",
                        *qty,
                        prev,
                        next,
                        *cost,
                        "stock_transfer",
                        transfer_id,
                        &format!("Cancelled in-transit transfer {transfer_no}; stock returned"),
                        &session.user_id,
                    )?;
                }
                tx.execute(
                    "UPDATE stock_transfers SET status = 'CANCELLED', cancelled_by = ?1, cancelled_at = ?2 WHERE id = ?3",
                    rusqlite::params![session.user_id, now, transfer_id],
                )?;
            }
            _ => {
                return Err(CoreError::Conflict(format!(
                    "Cannot perform '{action_up}' on transfer in status '{current_status}'"
                )));
            }
        }

        record_audit(
            tx,
            Some(&session.user_id),
            &session.username,
            "STOCK_TRANSFER_TRANSITION",
            "inventory",
            Some("stock_transfer"),
            Some(transfer_id),
            &format!("Transitioned transfer {} via {}", transfer_no, action_up),
            None,
        )?;
        Ok(())
    })?;

    list_stock_transfers(ctx)?
        .into_iter()
        .find(|t| t.id == transfer_id)
        .ok_or_else(|| CoreError::NotFound("Transfer not found".to_string()))
}

pub fn list_stock_transfers(ctx: &AppContext) -> CoreResult<Vec<StockTransferDto>> {
    ctx.session.require_permission("inventory.view")?;
    let conn = ctx.db.lock_conn()?;
    let mut stmt = conn.prepare(
        "SELECT st.id, st.transfer_no, st.from_branch_id, fb.name,
                st.to_branch_id, tb.name, st.status, st.notes, u.username,
                st.approved_at, st.dispatched_at, st.received_at, st.cancelled_at, st.created_at
         FROM stock_transfers st
         JOIN branches fb ON fb.id = st.from_branch_id
         JOIN branches tb ON tb.id = st.to_branch_id
         JOIN users u ON u.id = st.created_by
         ORDER BY st.created_at DESC
         LIMIT 100",
    )?;
    let mut transfers = stmt
        .query_map([], |r| {
            Ok(StockTransferDto {
                id: r.get(0)?,
                transfer_no: r.get(1)?,
                from_branch_id: r.get(2)?,
                from_branch_name: r.get(3)?,
                to_branch_id: r.get(4)?,
                to_branch_name: r.get(5)?,
                status: r.get(6)?,
                notes: r.get(7)?,
                created_by_username: r.get(8)?,
                approved_at: r.get(9)?,
                dispatched_at: r.get(10)?,
                received_at: r.get(11)?,
                cancelled_at: r.get(12)?,
                created_at: r.get(13)?,
                items: Vec::new(),
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;

    let mut item_stmt = conn.prepare(
        "SELECT ti.id, ti.medicine_id, m.name, ti.batch_id, mb.batch_number, mb.expiry_date, ti.quantity
         FROM stock_transfer_items ti
         JOIN medicines m ON m.id = ti.medicine_id
         JOIN medicine_batches mb ON mb.id = ti.batch_id
         WHERE ti.transfer_id = ?1",
    )?;
    for tr in &mut transfers {
        tr.items = item_stmt
            .query_map(rusqlite::params![tr.id], |r| {
                Ok(StockTransferItemDto {
                    id: r.get(0)?,
                    medicine_id: r.get(1)?,
                    medicine_name: r.get(2)?,
                    batch_id: r.get(3)?,
                    batch_number: r.get(4)?,
                    expiry_date: r.get(5)?,
                    quantity: r.get(6)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
    }

    Ok(transfers)
}

pub fn quarantine_batch(ctx: &AppContext, batch_id: &str, reason: &str) -> CoreResult<BatchDto> {
    let session = ctx.session.require_permission("inventory.expiry.quarantine")?;
    let clean_reason = reason.trim();
    if clean_reason.len() < 3 {
        return Err(CoreError::Validation(
            "Quarantine reason (at least 3 characters) is required".to_string(),
        ));
    }
    let now = Utc::now().to_rfc3339();
    ctx.db.with_tx(|tx| {
        let (batch_number, status): (String, String) = tx
            .query_row(
                "SELECT batch_number, status FROM medicine_batches WHERE id = ?1",
                rusqlite::params![batch_id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?
            .ok_or_else(|| CoreError::NotFound("Batch not found".to_string()))?;

        if status == "WRITTEN_OFF" {
            return Err(CoreError::Conflict(
                "Written-off batches cannot be quarantined".to_string(),
            ));
        }

        tx.execute(
            "UPDATE medicine_batches
             SET status = 'QUARANTINED', quarantine_reason = ?1, quarantined_at = ?2, quarantined_by = ?3, updated_at = ?2
             WHERE id = ?4",
            rusqlite::params![clean_reason, now, session.user_id, batch_id],
        )?;

        record_audit(
            tx,
            Some(&session.user_id),
            &session.username,
            "BATCH_QUARANTINE",
            "expiry",
            Some("medicine_batch"),
            Some(batch_id),
            &format!("Quarantined batch '{}': {}", batch_number, clean_reason),
            None,
        )?;
        Ok(())
    })?;

    list_batches(ctx, BatchFilter::default())?
        .into_iter()
        .find(|b| b.id == batch_id)
        .ok_or_else(|| CoreError::NotFound("Batch not found".to_string()))
}

pub fn restore_quarantined_batch(
    ctx: &AppContext,
    batch_id: &str,
    reason: &str,
) -> CoreResult<BatchDto> {
    let session = ctx.session.require_permission("inventory.expiry.quarantine")?;
    let clean_reason = reason.trim();
    if clean_reason.len() < 3 {
        return Err(CoreError::Validation(
            "Reason (at least 3 characters) is required to release quarantine".to_string(),
        ));
    }
    let now = Utc::now().to_rfc3339();
    ctx.db.with_tx(|tx| {
        let (batch_number, status, expiry_date): (String, String, String) = tx
            .query_row(
                "SELECT batch_number, status, expiry_date FROM medicine_batches WHERE id = ?1",
                rusqlite::params![batch_id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()?
            .ok_or_else(|| CoreError::NotFound("Batch not found".to_string()))?;

        if status != "QUARANTINED" {
            return Err(CoreError::Conflict("Batch is not quarantined".to_string()));
        }

        let (today, _, _) = load_business_today_and_warning(tx);
        let exp = parse_iso_date(&expiry_date, "Expiry date")?;
        let next_status = if exp < today { "EXPIRED" } else { "ACTIVE" };

        tx.execute(
            "UPDATE medicine_batches SET status = ?1, updated_at = ?2 WHERE id = ?3",
            rusqlite::params![next_status, now, batch_id],
        )?;

        record_audit(
            tx,
            Some(&session.user_id),
            &session.username,
            "BATCH_QUARANTINE_RELEASE",
            "expiry",
            Some("medicine_batch"),
            Some(batch_id),
            &format!(
                "Released batch '{}' from quarantine -> {} ({})",
                batch_number, next_status, clean_reason
            ),
            None,
        )?;
        Ok(())
    })?;

    list_batches(ctx, BatchFilter::default())?
        .into_iter()
        .find(|b| b.id == batch_id)
        .ok_or_else(|| CoreError::NotFound("Batch not found".to_string()))
}

pub fn write_off_batch(
    ctx: &AppContext,
    batch_id: &str,
    branch_id: Option<&str>,
    reason: &str,
) -> CoreResult<BatchDto> {
    let session = ctx.session.require_permission("inventory.expiry.writeoff")?;
    let clean_reason = reason.trim();
    if clean_reason.len() < 3 {
        return Err(CoreError::Validation(
            "Mandatory write-off reason (at least 3 characters) is required".to_string(),
        ));
    }

    let target_branch = branch_id.unwrap_or(&session.branch_id).to_string();
    let now = Utc::now().to_rfc3339();
    let adj_id = Uuid::new_v4().to_string();
    let adj_no = format!("WO-{}", &adj_id[..8].to_uppercase());

    ctx.db.with_tx(|tx| {
        let (medicine_id, batch_number, unit_cost_minor, status): (String, String, i64, String) = tx
            .query_row(
                "SELECT medicine_id, batch_number, purchase_cost_minor, status FROM medicine_batches WHERE id = ?1",
                rusqlite::params![batch_id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
            )
            .optional()?
            .ok_or_else(|| CoreError::NotFound("Batch not found".to_string()))?;

        if status == "WRITTEN_OFF" {
            return Err(CoreError::Conflict("Batch is already written off".to_string()));
        }

        let qty: i64 = tx
            .query_row(
                "SELECT quantity_on_hand FROM batch_inventory WHERE batch_id = ?1 AND branch_id = ?2",
                rusqlite::params![batch_id, target_branch],
                |r| r.get(0),
            )
            .optional()?
            .unwrap_or(0);

        if qty > 0 {
            let (prev, next) = apply_batch_delta_tx(tx, batch_id, &target_branch, -qty, false)?;
            tx.execute(
                "INSERT INTO stock_adjustments (
                    id, adjustment_no, branch_id, medicine_id, batch_id,
                    quantity_delta, reason_code, notes, approved_by, created_by, created_at
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, 'EXPIRY_WRITEOFF', ?7, ?8, ?8, ?9)",
                rusqlite::params![
                    adj_id,
                    adj_no,
                    target_branch,
                    medicine_id,
                    batch_id,
                    -qty,
                    clean_reason,
                    session.user_id,
                    now,
                ],
            )?;
            record_stock_movement(
                tx,
                &target_branch,
                &medicine_id,
                batch_id,
                "EXPIRED_WRITEOFF",
                -qty,
                prev,
                next,
                unit_cost_minor,
                "stock_adjustment",
                &adj_id,
                &format!("Expiry write-off: {clean_reason}"),
                &session.user_id,
            )?;
        }

        tx.execute(
            "UPDATE medicine_batches
             SET status = 'WRITTEN_OFF', written_off_reason = ?1, written_off_at = ?2, written_off_by = ?3, updated_at = ?2
             WHERE id = ?4",
            rusqlite::params![clean_reason, now, session.user_id, batch_id],
        )?;

        record_audit(
            tx,
            Some(&session.user_id),
            &session.username,
            "BATCH_EXPIRY_WRITEOFF",
            "expiry",
            Some("medicine_batch"),
            Some(batch_id),
            &format!(
                "Wrote off batch '{}' (qty {}): {}",
                batch_number, qty, clean_reason
            ),
            Some(&json!({ "quantityWrittenOff": qty, "unitCostMinor": unit_cost_minor })),
        )?;
        Ok(())
    })?;

    list_batches(
        ctx,
        BatchFilter {
            branch_id: Some(target_branch),
            ..Default::default()
        },
    )?
    .into_iter()
    .find(|b| b.id == batch_id)
    .ok_or_else(|| CoreError::NotFound("Batch not found".to_string()))
}

pub fn get_inventory_valuation(
    ctx: &AppContext,
    warning_days_override: Option<i64>,
) -> CoreResult<InventoryValuationDto> {
    ctx.session.require_permission("inventory.view")?;
    let conn = ctx.db.lock_conn()?;
    let (today, default_warning_days, _) = load_business_today_and_warning(&conn);
    let warning_days = warning_days_override.unwrap_or(default_warning_days).max(1);
    drop(conn);

    let batches = list_batches(
        ctx,
        BatchFilter {
            warning_days: Some(warning_days),
            ..Default::default()
        },
    )?;

    let mut total_sellable_qty = 0_i64;
    let mut total_sellable_cost_minor = 0_i64;
    let mut near_expiry_qty = 0_i64;
    let mut near_expiry_cost_minor = 0_i64;
    let mut expired_qty = 0_i64;
    let mut expired_cost_minor = 0_i64;
    let mut quarantined_qty = 0_i64;
    let mut quarantined_cost_minor = 0_i64;
    let mut written_off_qty = 0_i64;

    let mut med_map: BTreeMap<String, MedicineValuationRow> = BTreeMap::new();
    let mut cat_map: BTreeMap<String, CategoryValuationRow> = BTreeMap::new();

    for b in batches {
        let qty = b.quantity_on_hand.max(0);
        let val = batch_cost_value_minor(qty, b.purchase_cost_minor)?;
        let cat_name = b
            .category_name
            .clone()
            .unwrap_or_else(|| "Uncategorized".to_string());

        let med_entry = med_map
            .entry(b.medicine_id.clone())
            .or_insert_with(|| MedicineValuationRow {
                medicine_id: b.medicine_id.clone(),
                medicine_name: b.medicine_name.clone(),
                category_name: Some(cat_name.clone()),
                sellable_qty: 0,
                sellable_cost_minor: 0,
                expired_qty: 0,
                expired_cost_minor: 0,
                quarantined_qty: 0,
                quarantined_cost_minor: 0,
            });
        let cat_entry = cat_map
            .entry(cat_name.clone())
            .or_insert_with(|| CategoryValuationRow {
                category_name: cat_name,
                sellable_qty: 0,
                sellable_cost_minor: 0,
                expired_cost_minor: 0,
                quarantined_cost_minor: 0,
            });

        match b.expiry_state {
            ExpiryState::Sellable => {
                total_sellable_qty += qty;
                total_sellable_cost_minor += val;
                med_entry.sellable_qty += qty;
                med_entry.sellable_cost_minor += val;
                cat_entry.sellable_qty += qty;
                cat_entry.sellable_cost_minor += val;
            }
            ExpiryState::NearExpiry => {
                total_sellable_qty += qty;
                total_sellable_cost_minor += val;
                near_expiry_qty += qty;
                near_expiry_cost_minor += val;
                med_entry.sellable_qty += qty;
                med_entry.sellable_cost_minor += val;
                cat_entry.sellable_qty += qty;
                cat_entry.sellable_cost_minor += val;
            }
            ExpiryState::Expired => {
                expired_qty += qty;
                expired_cost_minor += val;
                med_entry.expired_qty += qty;
                med_entry.expired_cost_minor += val;
                cat_entry.expired_cost_minor += val;
            }
            ExpiryState::Quarantined => {
                quarantined_qty += qty;
                quarantined_cost_minor += val;
                med_entry.quarantined_qty += qty;
                med_entry.quarantined_cost_minor += val;
                cat_entry.quarantined_cost_minor += val;
            }
            ExpiryState::WrittenOff => {
                written_off_qty += qty;
            }
            ExpiryState::Depleted => {}
        }
    }

    let mut medicine_breakdown: Vec<MedicineValuationRow> = med_map.into_values().collect();
    medicine_breakdown.sort_by(|a, b| a.medicine_name.cmp(&b.medicine_name));
    let category_breakdown: Vec<CategoryValuationRow> = cat_map.into_values().collect();

    Ok(InventoryValuationDto {
        business_date: today.format("%Y-%m-%d").to_string(),
        warning_days,
        total_sellable_qty,
        total_sellable_cost_minor,
        near_expiry_qty,
        near_expiry_cost_minor,
        expired_qty,
        expired_cost_minor,
        quarantined_qty,
        quarantined_cost_minor,
        written_off_qty,
        medicine_breakdown,
        category_breakdown,
    })
}

fn clean_opt(value: Option<&str>) -> Option<String> {
    value
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned)
}
