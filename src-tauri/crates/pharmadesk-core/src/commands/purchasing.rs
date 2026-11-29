use chrono::{NaiveDate, Utc};
use rusqlite::OptionalExtension;
use serde::{Deserialize, Serialize};
use serde_json::json;
use uuid::Uuid;

use crate::audit::record_audit;
use crate::commands::inventory::{apply_batch_delta_tx, record_stock_movement};
use crate::commands::suppliers::append_supplier_ledger_tx;
use crate::domain::inventory::parse_iso_date;
use crate::domain::money::{apply_bps_half_up, multiply_qty_minor};
use crate::error::{CoreError, CoreResult};
use crate::AppContext;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PurchaseOrderItemDto {
    pub id: String,
    pub medicine_id: String,
    pub medicine_name: String,
    pub medicine_sku: String,
    pub unit_id: Option<String>,
    pub unit_name: Option<String>,
    pub ordered_qty: i64,
    pub received_qty: i64,
    pub remaining_qty: i64,
    pub unit_cost_minor: i64,
    pub discount_minor: i64,
    pub tax_rate_bps: i64,
    pub tax_minor: i64,
    pub line_total_minor: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PurchaseOrderDto {
    pub id: String,
    pub po_number: String,
    pub branch_id: String,
    pub branch_name: String,
    pub supplier_id: String,
    pub supplier_name: String,
    pub order_date: String,
    pub expected_date: Option<String>,
    pub status: String,
    pub subtotal_minor: i64,
    pub discount_minor: i64,
    pub tax_minor: i64,
    pub total_minor: i64,
    pub notes: Option<String>,
    pub created_by_username: String,
    pub created_at: String,
    pub items: Vec<PurchaseOrderItemDto>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PurchaseOrderItemInput {
    pub medicine_id: String,
    pub unit_id: Option<String>,
    pub ordered_qty: i64,
    pub unit_cost_minor: i64,
    pub discount_minor: Option<i64>,
    pub tax_rate_bps: Option<i64>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpsertPurchaseOrderInput {
    pub id: Option<String>,
    pub supplier_id: String,
    pub branch_id: Option<String>,
    pub order_date: String,
    pub expected_date: Option<String>,
    pub notes: Option<String>,
    pub items: Vec<PurchaseOrderItemInput>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReceiveGoodsItemInput {
    pub po_item_id: Option<String>,
    pub medicine_id: String,
    pub batch_number: String,
    pub manufacturing_date: Option<String>,
    pub expiry_date: String,
    pub quantity_received: i64,
    pub bonus_quantity: Option<i64>,
    pub unit_cost_minor: i64,
    pub selling_price_minor: i64,
    pub discount_minor: Option<i64>,
    pub tax_rate_bps: Option<i64>,
    pub allow_expired_quarantine: Option<bool>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReceiveGoodsInput {
    pub idempotency_key: String,
    pub supplier_id: String,
    pub po_id: Option<String>,
    pub branch_id: Option<String>,
    pub supplier_invoice_no: Option<String>,
    pub received_date: String,
    pub due_date: Option<String>,
    pub create_invoice: Option<bool>,
    pub notes: Option<String>,
    pub items: Vec<ReceiveGoodsItemInput>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GoodsReceiptItemDto {
    pub id: String,
    pub po_item_id: Option<String>,
    pub medicine_id: String,
    pub medicine_name: String,
    pub batch_id: String,
    pub batch_number: String,
    pub manufacturing_date: Option<String>,
    pub expiry_date: String,
    pub quantity_received: i64,
    pub bonus_quantity: i64,
    pub returned_qty: i64,
    pub returnable_qty: i64,
    pub batch_available_qty: i64,
    pub unit_cost_minor: i64,
    pub selling_price_minor: i64,
    pub discount_minor: i64,
    pub tax_minor: i64,
    pub line_total_minor: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GoodsReceiptDto {
    pub id: String,
    pub grn_number: String,
    pub po_id: Option<String>,
    pub po_number: Option<String>,
    pub branch_id: String,
    pub branch_name: String,
    pub supplier_id: String,
    pub supplier_name: String,
    pub supplier_invoice_no: Option<String>,
    pub received_date: String,
    pub subtotal_minor: i64,
    pub discount_minor: i64,
    pub tax_minor: i64,
    pub total_minor: i64,
    pub invoice_id: Option<String>,
    pub invoice_number: Option<String>,
    pub notes: Option<String>,
    pub received_by_username: String,
    pub created_at: String,
    pub items: Vec<GoodsReceiptItemDto>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PurchaseInvoiceDto {
    pub id: String,
    pub invoice_number: String,
    pub grn_id: Option<String>,
    pub grn_number: Option<String>,
    pub po_id: Option<String>,
    pub supplier_id: String,
    pub supplier_name: String,
    pub supplier_invoice_no: Option<String>,
    pub invoice_date: String,
    pub due_date: Option<String>,
    pub subtotal_minor: i64,
    pub discount_minor: i64,
    pub tax_minor: i64,
    pub total_minor: i64,
    pub paid_minor: i64,
    pub balance_due_minor: i64,
    pub status: String,
    pub notes: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecordSupplierPaymentInput {
    pub idempotency_key: String,
    pub supplier_id: String,
    pub purchase_invoice_id: Option<String>,
    pub payment_date: String,
    pub payment_method: String,
    pub amount_minor: i64,
    pub is_advance: Option<bool>,
    pub reference_no: Option<String>,
    pub notes: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SupplierPaymentDto {
    pub id: String,
    pub payment_no: String,
    pub supplier_id: String,
    pub supplier_name: String,
    pub purchase_invoice_id: Option<String>,
    pub invoice_number: Option<String>,
    pub payment_date: String,
    pub payment_method: String,
    pub amount_minor: i64,
    pub is_advance: bool,
    pub reference_no: Option<String>,
    pub notes: Option<String>,
    pub status: String,
    pub reversal_reason: Option<String>,
    pub created_by_username: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PurchaseReturnItemInput {
    pub goods_receipt_item_id: String,
    pub quantity: i64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreatePurchaseReturnInput {
    pub idempotency_key: String,
    pub supplier_id: String,
    pub grn_id: String,
    pub purchase_invoice_id: Option<String>,
    pub return_date: String,
    pub reason_code: String,
    pub reason: String,
    pub supplier_credit_ref: Option<String>,
    pub notes: Option<String>,
    pub items: Vec<PurchaseReturnItemInput>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PurchaseReturnItemDto {
    pub id: String,
    pub medicine_id: String,
    pub medicine_name: String,
    pub batch_id: String,
    pub batch_number: String,
    pub quantity: i64,
    pub unit_cost_minor: i64,
    pub line_total_minor: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PurchaseReturnDto {
    pub id: String,
    pub return_number: String,
    pub grn_id: Option<String>,
    pub grn_number: Option<String>,
    pub purchase_invoice_id: Option<String>,
    pub supplier_id: String,
    pub supplier_name: String,
    pub return_date: String,
    pub reason_code: Option<String>,
    pub reason: String,
    pub supplier_credit_ref: Option<String>,
    pub total_minor: i64,
    pub status: String,
    pub created_by_username: String,
    pub created_at: String,
    pub items: Vec<PurchaseReturnItemDto>,
}

fn business_today(conn: &rusqlite::Connection) -> NaiveDate {
    let tz: String = conn
        .query_row(
            "SELECT timezone FROM pharmacy_settings LIMIT 1",
            [],
            |r| r.get(0),
        )
        .unwrap_or_else(|_| "Asia/Karachi".to_string());
    if tz == "Asia/Karachi" {
        (Utc::now() + chrono::Duration::hours(5)).date_naive()
    } else {
        Utc::now().date_naive()
    }
}

fn post_financial_pair_tx(
    tx: &rusqlite::Connection,
    txn_number: &str,
    txn_date: &str,
    debit_account_id: &str,
    credit_account_id: &str,
    amount_minor: i64,
    reference_type: &str,
    reference_id: &str,
    description: &str,
    user_id: &str,
) -> CoreResult<()> {
    if amount_minor <= 0 {
        return Ok(());
    }
    let now = Utc::now().to_rfc3339();
    tx.execute(
        "INSERT INTO financial_transactions (
            id, txn_number, txn_date, account_id, entry_type, amount_minor,
            reference_type, reference_id, description, created_by, created_at
         ) VALUES (?1, ?2, ?3, ?4, 'DEBIT', ?5, ?6, ?7, ?8, ?9, ?10)",
        rusqlite::params![
            Uuid::new_v4().to_string(),
            txn_number,
            txn_date,
            debit_account_id,
            amount_minor,
            reference_type,
            reference_id,
            description,
            user_id,
            now,
        ],
    )?;
    tx.execute(
        "INSERT INTO financial_transactions (
            id, txn_number, txn_date, account_id, entry_type, amount_minor,
            reference_type, reference_id, description, created_by, created_at
         ) VALUES (?1, ?2, ?3, ?4, 'CREDIT', ?5, ?6, ?7, ?8, ?9, ?10)",
        rusqlite::params![
            Uuid::new_v4().to_string(),
            txn_number,
            txn_date,
            credit_account_id,
            amount_minor,
            reference_type,
            reference_id,
            description,
            user_id,
            now,
        ],
    )?;
    Ok(())
}

// ---------------------------------------------------------------------------
// Purchase Orders
// ---------------------------------------------------------------------------

pub fn list_purchase_orders(ctx: &AppContext) -> CoreResult<Vec<PurchaseOrderDto>> {
    ctx.session.require_permission("purchase.view")?;
    let conn = ctx.db.lock_conn()?;
    let mut stmt = conn.prepare(
        "SELECT po.id, po.po_number, po.branch_id, br.name, po.supplier_id, s.name,
                po.order_date, po.expected_date, po.status, po.subtotal_minor,
                po.discount_minor, po.tax_minor, po.total_minor, po.notes, u.username, po.created_at
         FROM purchase_orders po
         JOIN branches br ON br.id = po.branch_id
         JOIN suppliers s ON s.id = po.supplier_id
         JOIN users u ON u.id = po.created_by
         ORDER BY po.created_at DESC
         LIMIT 200",
    )?;
    let mut orders = stmt
        .query_map([], |r| {
            Ok(PurchaseOrderDto {
                id: r.get(0)?,
                po_number: r.get(1)?,
                branch_id: r.get(2)?,
                branch_name: r.get(3)?,
                supplier_id: r.get(4)?,
                supplier_name: r.get(5)?,
                order_date: r.get(6)?,
                expected_date: r.get(7)?,
                status: r.get(8)?,
                subtotal_minor: r.get(9)?,
                discount_minor: r.get(10)?,
                tax_minor: r.get(11)?,
                total_minor: r.get(12)?,
                notes: r.get(13)?,
                created_by_username: r.get(14)?,
                created_at: r.get(15)?,
                items: Vec::new(),
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;

    let mut item_stmt = conn.prepare(
        "SELECT poi.id, poi.medicine_id, m.name, m.sku, poi.unit_id, u.name,
                poi.ordered_qty, poi.received_qty, poi.unit_cost_minor,
                poi.discount_minor, poi.tax_rate_bps, poi.tax_minor, poi.line_total_minor
         FROM purchase_order_items poi
         JOIN medicines m ON m.id = poi.medicine_id
         LEFT JOIN medicine_units u ON u.id = poi.unit_id
         WHERE poi.po_id = ?1",
    )?;
    for po in &mut orders {
        po.items = item_stmt
            .query_map(rusqlite::params![po.id], |r| {
                let ordered: i64 = r.get(6)?;
                let received: i64 = r.get(7)?;
                Ok(PurchaseOrderItemDto {
                    id: r.get(0)?,
                    medicine_id: r.get(1)?,
                    medicine_name: r.get(2)?,
                    medicine_sku: r.get(3)?,
                    unit_id: r.get(4)?,
                    unit_name: r.get(5)?,
                    ordered_qty: ordered,
                    received_qty: received,
                    remaining_qty: (ordered - received).max(0),
                    unit_cost_minor: r.get(8)?,
                    discount_minor: r.get(9)?,
                    tax_rate_bps: r.get(10)?,
                    tax_minor: r.get(11)?,
                    line_total_minor: r.get(12)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
    }

    Ok(orders)
}

pub fn upsert_purchase_order(
    ctx: &AppContext,
    input: UpsertPurchaseOrderInput,
) -> CoreResult<PurchaseOrderDto> {
    let is_edit = input.id.is_some();
    let session = ctx.session.require_permission(if is_edit {
        "purchase.update"
    } else {
        "purchase.create"
    })?;

    if input.items.is_empty() {
        return Err(CoreError::Validation(
            "Purchase order must contain at least one medicine item".to_string(),
        ));
    }
    parse_iso_date(&input.order_date, "Order date")?;
    if let Some(ref exp) = input.expected_date {
        if !exp.trim().is_empty() {
            parse_iso_date(exp, "Expected date")?;
        }
    }

    let branch_id = input.branch_id.unwrap_or_else(|| session.branch_id.clone());
    let now = Utc::now().to_rfc3339();

    let po_id = ctx.db.with_tx(|tx| {
        let supp_active: Option<i64> = tx
            .query_row(
                "SELECT is_active FROM suppliers WHERE id = ?1",
                rusqlite::params![input.supplier_id],
                |r| r.get(0),
            )
            .optional()?;
        if supp_active != Some(1) {
            return Err(CoreError::Validation(
                "Supplier does not exist or is inactive".to_string(),
            ));
        }

        let mut subtotal_minor = 0_i64;
        let mut discount_total = 0_i64;
        let mut tax_total = 0_i64;
        let mut computed_lines = Vec::with_capacity(input.items.len());

        for item in &input.items {
            if item.ordered_qty <= 0 {
                return Err(CoreError::Validation(
                    "Ordered quantity must be greater than zero".to_string(),
                ));
            }
            if item.unit_cost_minor < 0 {
                return Err(CoreError::Validation(
                    "Unit purchase cost cannot be negative".to_string(),
                ));
            }
            let disc = item.discount_minor.unwrap_or(0);
            if disc < 0 {
                return Err(CoreError::Validation(
                    "Item discount cannot be negative".to_string(),
                ));
            }
            let line_gross = multiply_qty_minor(item.unit_cost_minor, item.ordered_qty)?;
            if disc > line_gross {
                return Err(CoreError::Validation(
                    "Item discount cannot exceed line subtotal".to_string(),
                ));
            }
            let taxable = line_gross - disc;
            let bps = item.tax_rate_bps.unwrap_or(0);
            let tax = apply_bps_half_up(taxable, bps)?;
            let line_total = taxable + tax;

            subtotal_minor += line_gross;
            discount_total += disc;
            tax_total += tax;
            computed_lines.push((item, disc, bps, tax, line_total));
        }

        let grand_total = subtotal_minor - discount_total + tax_total;

        let po_id = match input.id {
            Some(existing_id) => {
                let current_status: String = tx
                    .query_row(
                        "SELECT status FROM purchase_orders WHERE id = ?1",
                        rusqlite::params![existing_id],
                        |r| r.get(0),
                    )
                    .optional()?
                    .ok_or_else(|| CoreError::NotFound("Purchase order not found".to_string()))?;
                if current_status != "DRAFT" {
                    return Err(CoreError::Conflict(format!(
                        "Only DRAFT purchase orders can be edited (current status: {current_status})"
                    )));
                }
                tx.execute(
                    "UPDATE purchase_orders SET
                        supplier_id = ?1, branch_id = ?2, order_date = ?3, expected_date = ?4,
                        subtotal_minor = ?5, discount_minor = ?6, tax_minor = ?7, total_minor = ?8,
                        notes = ?9, updated_at = ?10
                     WHERE id = ?11",
                    rusqlite::params![
                        input.supplier_id,
                        branch_id,
                        input.order_date,
                        clean_opt(input.expected_date.as_deref()),
                        subtotal_minor,
                        discount_total,
                        tax_total,
                        grand_total,
                        clean_opt(input.notes.as_deref()),
                        now,
                        existing_id,
                    ],
                )?;
                tx.execute(
                    "DELETE FROM purchase_order_items WHERE po_id = ?1",
                    rusqlite::params![existing_id],
                )?;
                existing_id
            }
            None => {
                let new_id = Uuid::new_v4().to_string();
                let po_number = format!("PO-{}", &new_id[..8].to_uppercase());
                tx.execute(
                    "INSERT INTO purchase_orders (
                        id, po_number, branch_id, supplier_id, order_date, expected_date, status,
                        subtotal_minor, discount_minor, tax_minor, total_minor, notes, created_by, created_at, updated_at
                     ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, 'DRAFT', ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?13)",
                    rusqlite::params![
                        new_id,
                        po_number,
                        branch_id,
                        input.supplier_id,
                        input.order_date,
                        clean_opt(input.expected_date.as_deref()),
                        subtotal_minor,
                        discount_total,
                        tax_total,
                        grand_total,
                        clean_opt(input.notes.as_deref()),
                        session.user_id,
                        now,
                    ],
                )?;
                new_id
            }
        };

        for (item, disc, bps, tax, line_total) in computed_lines {
            tx.execute(
                "INSERT INTO purchase_order_items (
                    id, po_id, medicine_id, unit_id, ordered_qty, received_qty,
                    unit_cost_minor, discount_minor, tax_rate_bps, tax_minor, line_total_minor
                 ) VALUES (?1, ?2, ?3, ?4, ?5, 0, ?6, ?7, ?8, ?9, ?10)",
                rusqlite::params![
                    Uuid::new_v4().to_string(),
                    po_id,
                    item.medicine_id,
                    clean_opt(item.unit_id.as_deref()),
                    item.ordered_qty,
                    item.unit_cost_minor,
                    disc,
                    bps,
                    tax,
                    line_total,
                ],
            )?;
        }

        record_audit(
            tx,
            Some(&session.user_id),
            &session.username,
            if is_edit { "PO_UPDATE" } else { "PO_CREATE" },
            "purchases",
            Some("purchase_order"),
            Some(&po_id),
            &format!("Saved draft purchase order (total {} minor)", grand_total),
            None,
        )?;
        Ok(po_id)
    })?;

    list_purchase_orders(ctx)?
        .into_iter()
        .find(|p| p.id == po_id)
        .ok_or_else(|| CoreError::NotFound("Purchase order not found".to_string()))
}

pub fn submit_purchase_order(ctx: &AppContext, po_id: &str) -> CoreResult<PurchaseOrderDto> {
    let session = ctx.session.require_permission("purchase.approve")?;
    let now = Utc::now().to_rfc3339();
    ctx.db.with_tx(|tx| {
        let (po_number, status): (String, String) = tx
            .query_row(
                "SELECT po_number, status FROM purchase_orders WHERE id = ?1",
                rusqlite::params![po_id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?
            .ok_or_else(|| CoreError::NotFound("Purchase order not found".to_string()))?;

        if status != "DRAFT" {
            return Err(CoreError::Conflict(format!(
                "Cannot submit PO '{po_number}' in status '{status}'; only DRAFT orders can be submitted"
            )));
        }
        tx.execute(
            "UPDATE purchase_orders SET status = 'ORDERED', ordered_at = ?1, updated_at = ?1 WHERE id = ?2",
            rusqlite::params![now, po_id],
        )?;
        record_audit(
            tx,
            Some(&session.user_id),
            &session.username,
            "PO_SUBMIT",
            "purchases",
            Some("purchase_order"),
            Some(po_id),
            &format!("Submitted purchase order {po_number}"),
            None,
        )?;
        Ok(())
    })?;

    list_purchase_orders(ctx)?
        .into_iter()
        .find(|p| p.id == po_id)
        .ok_or_else(|| CoreError::NotFound("Purchase order not found".to_string()))
}

pub fn cancel_purchase_order(ctx: &AppContext, po_id: &str) -> CoreResult<PurchaseOrderDto> {
    let session = ctx.session.require_permission("purchase.update")?;
    let now = Utc::now().to_rfc3339();
    ctx.db.with_tx(|tx| {
        let (po_number, status): (String, String) = tx
            .query_row(
                "SELECT po_number, status FROM purchase_orders WHERE id = ?1",
                rusqlite::params![po_id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?
            .ok_or_else(|| CoreError::NotFound("Purchase order not found".to_string()))?;

        if !matches!(status.as_str(), "DRAFT" | "ORDERED") {
            return Err(CoreError::Conflict(format!(
                "Cannot cancel PO '{po_number}' in status '{status}'"
            )));
        }

        let any_received: i64 = tx.query_row(
            "SELECT COALESCE(SUM(received_qty), 0) FROM purchase_order_items WHERE po_id = ?1",
            rusqlite::params![po_id],
            |r| r.get(0),
        )?;
        if any_received > 0 {
            return Err(CoreError::Conflict(
                "Cannot cancel a purchase order that already has received items".to_string(),
            ));
        }

        tx.execute(
            "UPDATE purchase_orders SET status = 'CANCELLED', cancelled_by = ?1, cancelled_at = ?2, updated_at = ?2 WHERE id = ?3",
            rusqlite::params![session.user_id, now, po_id],
        )?;
        record_audit(
            tx,
            Some(&session.user_id),
            &session.username,
            "PO_CANCEL",
            "purchases",
            Some("purchase_order"),
            Some(po_id),
            &format!("Cancelled purchase order {po_number}"),
            None,
        )?;
        Ok(())
    })?;

    list_purchase_orders(ctx)?
        .into_iter()
        .find(|p| p.id == po_id)
        .ok_or_else(|| CoreError::NotFound("Purchase order not found".to_string()))
}

// ---------------------------------------------------------------------------
// Goods Receiving (Atomic GRN + Batches + Stock Movements + Invoice + Ledger)
// ---------------------------------------------------------------------------

pub fn receive_goods(ctx: &AppContext, input: ReceiveGoodsInput) -> CoreResult<GoodsReceiptDto> {
    let session = ctx.session.require_permission("purchase.receive")?;
    if input.idempotency_key.trim().is_empty() {
        return Err(CoreError::Validation(
            "Idempotency key is required".to_string(),
        ));
    }
    if input.items.is_empty() {
        return Err(CoreError::Validation(
            "Goods receipt must include at least one item".to_string(),
        ));
    }
    parse_iso_date(&input.received_date, "Received date")?;
    if let Some(ref due) = input.due_date {
        if !due.trim().is_empty() {
            parse_iso_date(due, "Due date")?;
        }
    }

    let branch_id = input.branch_id.unwrap_or_else(|| session.branch_id.clone());
    let supplier_inv_no = clean_opt(input.supplier_invoice_no.as_deref());
    let create_invoice = input.create_invoice.unwrap_or(true);
    let now = Utc::now().to_rfc3339();
    let grn_id = Uuid::new_v4().to_string();
    let grn_number = format!("GRN-{}", &grn_id[..8].to_uppercase());

    ctx.db.with_tx(|tx| {
        let dup_grn: i64 = tx.query_row(
            "SELECT COUNT(*) FROM goods_receipts WHERE idempotency_key = ?1",
            rusqlite::params![input.idempotency_key.trim()],
            |r| r.get(0),
        )?;
        if dup_grn > 0 {
            return Err(CoreError::Conflict(
                "Duplicate goods receipt submission blocked".to_string(),
            ));
        }

        if let Some(ref inv_no) = supplier_inv_no {
            let dup_inv: i64 = tx.query_row(
                "SELECT COUNT(*) FROM goods_receipts
                 WHERE supplier_id = ?1 AND lower(supplier_invoice_no) = lower(?2)",
                rusqlite::params![input.supplier_id, inv_no],
                |r| r.get(0),
            )?;
            if dup_inv > 0 {
                return Err(CoreError::Conflict(format!(
                    "Supplier invoice '{inv_no}' has already been posted for this supplier"
                )));
            }
        }

        let supp_active: Option<i64> = tx
            .query_row(
                "SELECT is_active FROM suppliers WHERE id = ?1",
                rusqlite::params![input.supplier_id],
                |r| r.get(0),
            )
            .optional()?;
        if supp_active != Some(1) {
            return Err(CoreError::Validation(
                "Supplier not found or inactive".to_string(),
            ));
        }

        let branch_active: Option<i64> = tx
            .query_row(
                "SELECT is_active FROM branches WHERE id = ?1",
                rusqlite::params![branch_id],
                |r| r.get(0),
            )
            .optional()?;
        if branch_active != Some(1) {
            return Err(CoreError::Validation(
                "Branch not found or inactive".to_string(),
            ));
        }

        if let Some(ref po_id) = input.po_id {
            let (po_supp, po_status): (String, String) = tx
                .query_row(
                    "SELECT supplier_id, status FROM purchase_orders WHERE id = ?1",
                    rusqlite::params![po_id],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .optional()?
                .ok_or_else(|| CoreError::NotFound("Purchase order not found".to_string()))?;
            if po_supp != input.supplier_id {
                return Err(CoreError::Validation(
                    "Selected purchase order belongs to a different supplier".to_string(),
                ));
            }
            if !matches!(po_status.as_str(), "ORDERED" | "PARTIAL") {
                return Err(CoreError::Conflict(format!(
                    "Purchase order must be ORDERED or PARTIAL to receive goods (status: {po_status})"
                )));
            }
        }

        let today = business_today(tx);

        // Compute header totals first so we can insert goods_receipts before items (FK)
        let mut subtotal_minor = 0_i64;
        let mut discount_total = 0_i64;
        let mut tax_total = 0_i64;
        for item in &input.items {
            if item.quantity_received <= 0 {
                return Err(CoreError::Validation(
                    "Received quantity must be positive".to_string(),
                ));
            }
            if item.unit_cost_minor < 0 || item.selling_price_minor < 0 {
                return Err(CoreError::Validation(
                    "Cost and selling price cannot be negative".to_string(),
                ));
            }
            let disc = item.discount_minor.unwrap_or(0);
            let line_gross = multiply_qty_minor(item.unit_cost_minor, item.quantity_received)?;
            if disc < 0 || disc > line_gross {
                return Err(CoreError::Validation(
                    "Invalid item discount".to_string(),
                ));
            }
            let taxable = line_gross - disc;
            let tax = apply_bps_half_up(taxable, item.tax_rate_bps.unwrap_or(0))?;
            subtotal_minor += line_gross;
            discount_total += disc;
            tax_total += tax;
        }
        let grand_total = subtotal_minor - discount_total + tax_total;

        tx.execute(
            "INSERT INTO goods_receipts (
                id, grn_number, idempotency_key, po_id, branch_id, supplier_id,
                supplier_invoice_no, received_date, status, subtotal_minor,
                discount_minor, tax_minor, total_minor, notes, received_by, created_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 'POSTED', ?9, ?10, ?11, ?12, ?13, ?14, ?15)",
            rusqlite::params![
                grn_id,
                grn_number,
                input.idempotency_key.trim(),
                clean_opt(input.po_id.as_deref()),
                branch_id,
                input.supplier_id,
                supplier_inv_no,
                input.received_date,
                subtotal_minor,
                discount_total,
                tax_total,
                grand_total,
                clean_opt(input.notes.as_deref()),
                session.user_id,
                now,
            ],
        )?;

        let mut invoice_items_data = Vec::with_capacity(input.items.len());

        for item in &input.items {
            let med_name: String = tx
                .query_row(
                    "SELECT name FROM medicines WHERE id = ?1",
                    rusqlite::params![item.medicine_id],
                    |r| r.get(0),
                )
                .optional()?
                .ok_or_else(|| CoreError::NotFound("Medicine not found".to_string()))?;

            let batch_number = item.batch_number.trim();
            if batch_number.is_empty() {
                return Err(CoreError::Validation(format!(
                    "Batch number is required for '{med_name}'"
                )));
            }

            let exp_date = parse_iso_date(&item.expiry_date, "Expiry date")?;
            let mfg_date = match clean_opt(item.manufacturing_date.as_deref()) {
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

            let allow_quar = item.allow_expired_quarantine.unwrap_or(false);
            let is_expired = exp_date < today;
            if is_expired {
                if !allow_quar {
                    return Err(CoreError::Validation(format!(
                        "Cannot receive already-expired batch '{batch_number}' ({}) into sellable stock",
                        item.expiry_date
                    )));
                }
                ctx.session.require_permission("inventory.expiry.quarantine")?;
            }

            // PO line validation & update
            if let Some(ref po_item_id) = item.po_item_id {
                let (poi_med, ordered_qty, received_qty): (String, i64, i64) = tx
                    .query_row(
                        "SELECT medicine_id, ordered_qty, received_qty FROM purchase_order_items WHERE id = ?1",
                        rusqlite::params![po_item_id],
                        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
                    )
                    .optional()?
                    .ok_or_else(|| CoreError::NotFound("PO line item not found".to_string()))?;
                if poi_med != item.medicine_id {
                    return Err(CoreError::Validation(
                        "PO line medicine does not match received medicine".to_string(),
                    ));
                }
                if received_qty + item.quantity_received > ordered_qty {
                    return Err(CoreError::Validation(format!(
                        "Over-receiving blocked for '{med_name}': ordered {ordered_qty}, already received {received_qty}, attempting {}",
                        item.quantity_received
                    )));
                }
                tx.execute(
                    "UPDATE purchase_order_items SET received_qty = received_qty + ?1 WHERE id = ?2",
                    rusqlite::params![item.quantity_received, po_item_id],
                )?;
            }

            let bonus_qty = item.bonus_quantity.unwrap_or(0);
            if bonus_qty < 0 {
                return Err(CoreError::Validation(
                    "Bonus quantity cannot be negative".to_string(),
                ));
            }
            let total_physical_qty = item.quantity_received + bonus_qty;
            let exp_str = exp_date.format("%Y-%m-%d").to_string();

            // Create or update medicine_batches
            let existing_batch_id: Option<String> = tx
                .query_row(
                    "SELECT id FROM medicine_batches
                     WHERE medicine_id = ?1 AND lower(batch_number) = lower(?2) AND expiry_date = ?3",
                    rusqlite::params![item.medicine_id, batch_number, exp_str],
                    |r| r.get(0),
                )
                .optional()?;

            let grn_item_id = Uuid::new_v4().to_string();
            let batch_id = match existing_batch_id {
                Some(bid) => {
                    tx.execute(
                        "UPDATE medicine_batches SET
                            purchase_cost_minor = ?1, selling_price_minor = ?2,
                            supplier_id = ?3, updated_at = ?4
                         WHERE id = ?5",
                        rusqlite::params![
                            item.unit_cost_minor,
                            item.selling_price_minor,
                            input.supplier_id,
                            now,
                            bid,
                        ],
                    )?;
                    bid
                }
                None => {
                    let bid = Uuid::new_v4().to_string();
                    let batch_status = if is_expired { "QUARANTINED" } else { "ACTIVE" };
                    let quar_reason = if is_expired {
                        Some("Received expired into quarantine".to_string())
                    } else {
                        None
                    };
                    tx.execute(
                        "INSERT INTO medicine_batches (
                            id, medicine_id, batch_number, manufacturing_date, expiry_date,
                            purchase_cost_minor, selling_price_minor, supplier_id,
                            goods_receipt_item_id, status, quarantine_reason,
                            quarantined_at, quarantined_by, created_at, updated_at
                         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?14)",
                        rusqlite::params![
                            bid,
                            item.medicine_id,
                            batch_number,
                            mfg_date,
                            exp_str,
                            item.unit_cost_minor,
                            item.selling_price_minor,
                            input.supplier_id,
                            grn_item_id,
                            batch_status,
                            quar_reason,
                            if is_expired { Some(now.clone()) } else { None },
                            if is_expired { Some(session.user_id.clone()) } else { None },
                            now,
                        ],
                    )?;
                    bid
                }
            };

            // Update or insert branch batch_inventory
            let inv_exists: Option<i64> = tx
                .query_row(
                    "SELECT quantity_on_hand FROM batch_inventory WHERE batch_id = ?1 AND branch_id = ?2",
                    rusqlite::params![batch_id, branch_id],
                    |r| r.get(0),
                )
                .optional()?;

            let (prev_qty, next_qty) = match inv_exists {
                Some(_) => apply_batch_delta_tx(tx, &batch_id, &branch_id, total_physical_qty, false)?,
                None => {
                    tx.execute(
                        "INSERT INTO batch_inventory (id, batch_id, branch_id, quantity_on_hand, reserved_quantity, updated_at)
                         VALUES (?1, ?2, ?3, ?4, 0, ?5)",
                        rusqlite::params![
                            Uuid::new_v4().to_string(),
                            batch_id,
                            branch_id,
                            total_physical_qty,
                            now,
                        ],
                    )?;
                    (0, total_physical_qty)
                }
            };

            record_stock_movement(
                tx,
                &branch_id,
                &item.medicine_id,
                &batch_id,
                "PURCHASE_RECEIPT",
                total_physical_qty,
                prev_qty,
                next_qty,
                item.unit_cost_minor,
                "goods_receipt",
                &grn_id,
                &format!("Received via {grn_number} (batch {batch_number})"),
                &session.user_id,
            )?;

            let disc = item.discount_minor.unwrap_or(0);
            let line_gross = multiply_qty_minor(item.unit_cost_minor, item.quantity_received)?;
            let tax = apply_bps_half_up(line_gross - disc, item.tax_rate_bps.unwrap_or(0))?;
            let line_total = line_gross - disc + tax;

            tx.execute(
                "INSERT INTO goods_receipt_items (
                    id, grn_id, po_item_id, medicine_id, batch_id, batch_number,
                    manufacturing_date, expiry_date, quantity_received, bonus_quantity,
                    unit_cost_minor, selling_price_minor, discount_minor, tax_minor, line_total_minor
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)",
                rusqlite::params![
                    grn_item_id,
                    grn_id,
                    clean_opt(item.po_item_id.as_deref()),
                    item.medicine_id,
                    batch_id,
                    batch_number,
                    mfg_date,
                    exp_str,
                    item.quantity_received,
                    bonus_qty,
                    item.unit_cost_minor,
                    item.selling_price_minor,
                    disc,
                    tax,
                    line_total,
                ],
            )?;

            invoice_items_data.push((
                item.medicine_id.clone(),
                batch_id,
                item.quantity_received,
                item.unit_cost_minor,
                disc,
                tax,
                line_total,
            ));
        }

        // Update PO status if linked
        if let Some(ref po_id) = input.po_id {
            let (total_ord, total_rec): (i64, i64) = tx.query_row(
                "SELECT COALESCE(SUM(ordered_qty), 0), COALESCE(SUM(received_qty), 0)
                 FROM purchase_order_items WHERE po_id = ?1",
                rusqlite::params![po_id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )?;
            let next_po_status = if total_rec >= total_ord && total_ord > 0 {
                "RECEIVED"
            } else {
                "PARTIAL"
            };
            tx.execute(
                "UPDATE purchase_orders SET status = ?1, updated_at = ?2 WHERE id = ?3",
                rusqlite::params![next_po_status, now, po_id],
            )?;
        }

        if create_invoice {
            create_invoice_inside_tx(
                tx,
                &grn_id,
                clean_opt(input.po_id.as_deref()).as_deref(),
                &input.supplier_id,
                supplier_inv_no.as_deref(),
                &input.received_date,
                clean_opt(input.due_date.as_deref()).as_deref(),
                subtotal_minor,
                discount_total,
                tax_total,
                grand_total,
                clean_opt(input.notes.as_deref()).as_deref(),
                &invoice_items_data,
                &session.user_id,
                &session.username,
            )?;
        }

        record_audit(
            tx,
            Some(&session.user_id),
            &session.username,
            "GOODS_RECEIVED",
            "purchases",
            Some("goods_receipt"),
            Some(&grn_id),
            &format!(
                "Posted goods receipt {} (total {} minor, invoiceCreated={})",
                grn_number, grand_total, create_invoice
            ),
            Some(&json!({ "grnNumber": grn_number, "totalMinor": grand_total })),
        )?;

        Ok(())
    })?;

    list_goods_receipts(ctx)?
        .into_iter()
        .find(|g| g.id == grn_id)
        .ok_or_else(|| CoreError::NotFound("Goods receipt not found".to_string()))
}

#[allow(clippy::too_many_arguments)]
fn create_invoice_inside_tx(
    tx: &rusqlite::Connection,
    grn_id: &str,
    po_id: Option<&str>,
    supplier_id: &str,
    supplier_invoice_no: Option<&str>,
    invoice_date: &str,
    due_date: Option<&str>,
    subtotal_minor: i64,
    discount_minor: i64,
    tax_minor: i64,
    total_minor: i64,
    notes: Option<&str>,
    items: &[(String, String, i64, i64, i64, i64, i64)],
    user_id: &str,
    username: &str,
) -> CoreResult<String> {
    let existing_active: i64 = tx.query_row(
        "SELECT COUNT(*) FROM purchase_invoices WHERE grn_id = ?1 AND status != 'CANCELLED'",
        rusqlite::params![grn_id],
        |r| r.get(0),
    )?;
    if existing_active > 0 {
        return Err(CoreError::Conflict(
            "An active purchase invoice already exists for this goods receipt".to_string(),
        ));
    }

    let now = Utc::now().to_rfc3339();
    let inv_id = Uuid::new_v4().to_string();
    let inv_number = format!("PINV-{}", &inv_id[..8].to_uppercase());

    tx.execute(
        "INSERT INTO purchase_invoices (
            id, invoice_number, grn_id, po_id, supplier_id, supplier_invoice_no,
            invoice_date, due_date, subtotal_minor, discount_minor, tax_minor,
            total_minor, paid_minor, balance_due_minor, status, notes, created_by, created_at
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, 0, ?12, 'UNPAID', ?13, ?14, ?15)",
        rusqlite::params![
            inv_id,
            inv_number,
            grn_id,
            po_id,
            supplier_id,
            supplier_invoice_no,
            invoice_date,
            due_date,
            subtotal_minor,
            discount_minor,
            tax_minor,
            total_minor,
            notes,
            user_id,
            now,
        ],
    )?;

    for (med_id, batch_id, qty, unit_cost, disc, tax, line_total) in items {
        tx.execute(
            "INSERT INTO purchase_invoice_items (
                id, purchase_invoice_id, medicine_id, batch_id, quantity,
                unit_cost_minor, discount_minor, tax_minor, line_total_minor
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            rusqlite::params![
                Uuid::new_v4().to_string(),
                inv_id,
                med_id,
                batch_id,
                qty,
                unit_cost,
                disc,
                tax,
                line_total,
            ],
        )?;
    }

    if total_minor > 0 {
        append_supplier_ledger_tx(
            tx,
            supplier_id,
            invoice_date,
            "PURCHASE_INVOICE",
            0,
            total_minor,
            "purchase_invoice",
            &inv_id,
            Some(&format!("Purchase Invoice {inv_number}")),
            user_id,
        )?;
        post_financial_pair_tx(
            tx,
            &inv_number,
            invoice_date,
            "acct-inv",
            "acct-ap",
            total_minor,
            "purchase_invoice",
            &inv_id,
            &format!("Inventory purchase invoice {inv_number}"),
            user_id,
        )?;
    }

    record_audit(
        tx,
        Some(user_id),
        username,
        "PURCHASE_INVOICE_CREATE",
        "purchases",
        Some("purchase_invoice"),
        Some(&inv_id),
        &format!("Created purchase invoice {inv_number} ({total_minor} minor)"),
        None,
    )?;

    Ok(inv_id)
}

pub fn list_goods_receipts(ctx: &AppContext) -> CoreResult<Vec<GoodsReceiptDto>> {
    ctx.session.require_permission("purchase.view")?;
    let conn = ctx.db.lock_conn()?;
    let mut stmt = conn.prepare(
        "SELECT gr.id, gr.grn_number, gr.po_id, po.po_number, gr.branch_id, br.name,
                gr.supplier_id, s.name, gr.supplier_invoice_no, gr.received_date,
                gr.subtotal_minor, gr.discount_minor, gr.tax_minor, gr.total_minor,
                (SELECT pi.id FROM purchase_invoices pi WHERE pi.grn_id = gr.id AND pi.status != 'CANCELLED' LIMIT 1),
                (SELECT pi.invoice_number FROM purchase_invoices pi WHERE pi.grn_id = gr.id AND pi.status != 'CANCELLED' LIMIT 1),
                gr.notes, u.username, gr.created_at
         FROM goods_receipts gr
         LEFT JOIN purchase_orders po ON po.id = gr.po_id
         JOIN branches br ON br.id = gr.branch_id
         JOIN suppliers s ON s.id = gr.supplier_id
         JOIN users u ON u.id = gr.received_by
         ORDER BY gr.created_at DESC
         LIMIT 200",
    )?;
    let mut grns = stmt
        .query_map([], |r| {
            Ok(GoodsReceiptDto {
                id: r.get(0)?,
                grn_number: r.get(1)?,
                po_id: r.get(2)?,
                po_number: r.get(3)?,
                branch_id: r.get(4)?,
                branch_name: r.get(5)?,
                supplier_id: r.get(6)?,
                supplier_name: r.get(7)?,
                supplier_invoice_no: r.get(8)?,
                received_date: r.get(9)?,
                subtotal_minor: r.get(10)?,
                discount_minor: r.get(11)?,
                tax_minor: r.get(12)?,
                total_minor: r.get(13)?,
                invoice_id: r.get(14)?,
                invoice_number: r.get(15)?,
                notes: r.get(16)?,
                received_by_username: r.get(17)?,
                created_at: r.get(18)?,
                items: Vec::new(),
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;

    let mut item_stmt = conn.prepare(
        "SELECT gri.id, gri.po_item_id, gri.medicine_id, m.name, gri.batch_id,
                gri.batch_number, gri.manufacturing_date, gri.expiry_date,
                gri.quantity_received, gri.bonus_quantity,
                COALESCE((
                    SELECT SUM(pri.quantity)
                    FROM purchase_return_items pri
                    JOIN purchase_returns pr ON pr.id = pri.purchase_return_id
                    WHERE pri.goods_receipt_item_id = gri.id AND pr.status = 'POSTED'
                ), 0) AS returned_qty,
                COALESCE((
                    SELECT bi.quantity_on_hand - bi.reserved_quantity
                    FROM batch_inventory bi
                    WHERE bi.batch_id = gri.batch_id AND bi.branch_id = gr.branch_id
                ), 0) AS batch_avail,
                gri.unit_cost_minor, gri.selling_price_minor, gri.discount_minor,
                gri.tax_minor, gri.line_total_minor
         FROM goods_receipt_items gri
         JOIN goods_receipts gr ON gr.id = gri.grn_id
         JOIN medicines m ON m.id = gri.medicine_id
         WHERE gri.grn_id = ?1",
    )?;
    for grn in &mut grns {
        grn.items = item_stmt
            .query_map(rusqlite::params![grn.id], |r| {
                let qty_rec: i64 = r.get(8)?;
                let ret_qty: i64 = r.get(10)?;
                let batch_avail: i64 = r.get(11)?;
                let returnable = (qty_rec - ret_qty).max(0).min(batch_avail.max(0));
                Ok(GoodsReceiptItemDto {
                    id: r.get(0)?,
                    po_item_id: r.get(1)?,
                    medicine_id: r.get(2)?,
                    medicine_name: r.get(3)?,
                    batch_id: r.get(4)?,
                    batch_number: r.get(5)?,
                    manufacturing_date: r.get(6)?,
                    expiry_date: r.get(7)?,
                    quantity_received: qty_rec,
                    bonus_quantity: r.get(9)?,
                    returned_qty: ret_qty,
                    returnable_qty: returnable,
                    batch_available_qty: batch_avail,
                    unit_cost_minor: r.get(12)?,
                    selling_price_minor: r.get(13)?,
                    discount_minor: r.get(14)?,
                    tax_minor: r.get(15)?,
                    line_total_minor: r.get(16)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
    }

    Ok(grns)
}

// ---------------------------------------------------------------------------
// Purchase Invoices
// ---------------------------------------------------------------------------

pub fn list_purchase_invoices(
    ctx: &AppContext,
    supplier_id: Option<&str>,
) -> CoreResult<Vec<PurchaseInvoiceDto>> {
    ctx.session.require_permission("purchase.invoice.view")?;
    let conn = ctx.db.lock_conn()?;
    let today_str = business_today(&conn).format("%Y-%m-%d").to_string();

    let mut stmt = conn.prepare(
        "SELECT pi.id, pi.invoice_number, pi.grn_id, gr.grn_number, pi.po_id,
                pi.supplier_id, s.name, pi.supplier_invoice_no, pi.invoice_date, pi.due_date,
                pi.subtotal_minor, pi.discount_minor, pi.tax_minor, pi.total_minor,
                pi.paid_minor, pi.balance_due_minor, pi.status, pi.notes, pi.created_at
         FROM purchase_invoices pi
         LEFT JOIN goods_receipts gr ON gr.id = pi.grn_id
         JOIN suppliers s ON s.id = pi.supplier_id
         WHERE (?1 IS NULL OR pi.supplier_id = ?1)
         ORDER BY pi.invoice_date DESC, pi.created_at DESC
         LIMIT 300",
    )?;
    let rows = stmt
        .query_map(rusqlite::params![clean_opt(supplier_id)], |r| {
            let raw_status: String = r.get(16)?;
            let due_date: Option<String> = r.get(9)?;
            let status = if matches!(raw_status.as_str(), "UNPAID" | "PARTIAL") {
                if let Some(ref dd) = due_date {
                    if dd.as_str() < today_str.as_str() {
                        "OVERDUE".to_string()
                    } else {
                        raw_status
                    }
                } else {
                    raw_status
                }
            } else {
                raw_status
            };
            Ok(PurchaseInvoiceDto {
                id: r.get(0)?,
                invoice_number: r.get(1)?,
                grn_id: r.get(2)?,
                grn_number: r.get(3)?,
                po_id: r.get(4)?,
                supplier_id: r.get(5)?,
                supplier_name: r.get(6)?,
                supplier_invoice_no: r.get(7)?,
                invoice_date: r.get(8)?,
                due_date,
                subtotal_minor: r.get(10)?,
                discount_minor: r.get(11)?,
                tax_minor: r.get(12)?,
                total_minor: r.get(13)?,
                paid_minor: r.get(14)?,
                balance_due_minor: r.get(15)?,
                status,
                notes: r.get(17)?,
                created_at: r.get(18)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}

pub fn create_invoice_from_grn(
    ctx: &AppContext,
    grn_id: &str,
    due_date: Option<&str>,
) -> CoreResult<PurchaseInvoiceDto> {
    let session = ctx.session.require_permission("purchase.receive")?;
    if let Some(d) = clean_opt(due_date) {
        parse_iso_date(&d, "Due date")?;
    }

    let inv_id = ctx.db.with_tx(|tx| {
        let (po_id, supplier_id, sup_inv_no, rec_date, sub, disc, tax, total, notes): (
            Option<String>,
            String,
            Option<String>,
            String,
            i64,
            i64,
            i64,
            i64,
            Option<String>,
        ) = tx
            .query_row(
                "SELECT po_id, supplier_id, supplier_invoice_no, received_date,
                        subtotal_minor, discount_minor, tax_minor, total_minor, notes
                 FROM goods_receipts WHERE id = ?1",
                rusqlite::params![grn_id],
                |r| {
                    Ok((
                        r.get(0)?,
                        r.get(1)?,
                        r.get(2)?,
                        r.get(3)?,
                        r.get(4)?,
                        r.get(5)?,
                        r.get(6)?,
                        r.get(7)?,
                        r.get(8)?,
                    ))
                },
            )
            .optional()?
            .ok_or_else(|| CoreError::NotFound("Goods receipt not found".to_string()))?;

        let mut stmt = tx.prepare(
            "SELECT medicine_id, batch_id, quantity_received, unit_cost_minor,
                    discount_minor, tax_minor, line_total_minor
             FROM goods_receipt_items WHERE grn_id = ?1",
        )?;
        let items = stmt
            .query_map(rusqlite::params![grn_id], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, i64>(2)?,
                    r.get::<_, i64>(3)?,
                    r.get::<_, i64>(4)?,
                    r.get::<_, i64>(5)?,
                    r.get::<_, i64>(6)?,
                ))
            })?
            .collect::<Result<Vec<_>, _>>()?;
        drop(stmt);

        create_invoice_inside_tx(
            tx,
            grn_id,
            po_id.as_deref(),
            &supplier_id,
            sup_inv_no.as_deref(),
            &rec_date,
            clean_opt(due_date).as_deref(),
            sub,
            disc,
            tax,
            total,
            notes.as_deref(),
            &items,
            &session.user_id,
            &session.username,
        )
    })?;

    list_purchase_invoices(ctx, None)?
        .into_iter()
        .find(|i| i.id == inv_id)
        .ok_or_else(|| CoreError::NotFound("Purchase invoice not found".to_string()))
}

// ---------------------------------------------------------------------------
// Supplier Payments & Reversals
// ---------------------------------------------------------------------------

pub fn list_supplier_payments(
    ctx: &AppContext,
    supplier_id: Option<&str>,
) -> CoreResult<Vec<SupplierPaymentDto>> {
    ctx.session.require_permission("purchase.view")?;
    let conn = ctx.db.lock_conn()?;
    let mut stmt = conn.prepare(
        "SELECT sp.id, sp.payment_no, sp.supplier_id, s.name,
                sp.purchase_invoice_id, pi.invoice_number, sp.payment_date,
                sp.payment_method, sp.amount_minor, sp.is_advance,
                sp.reference_no, sp.notes, sp.status, sp.reversal_reason,
                u.username, sp.created_at
         FROM supplier_payments sp
         JOIN suppliers s ON s.id = sp.supplier_id
         LEFT JOIN purchase_invoices pi ON pi.id = sp.purchase_invoice_id
         JOIN users u ON u.id = sp.created_by
         WHERE (?1 IS NULL OR sp.supplier_id = ?1)
         ORDER BY sp.created_at DESC
         LIMIT 300",
    )?;
    let rows = stmt
        .query_map(rusqlite::params![clean_opt(supplier_id)], |r| {
            Ok(SupplierPaymentDto {
                id: r.get(0)?,
                payment_no: r.get(1)?,
                supplier_id: r.get(2)?,
                supplier_name: r.get(3)?,
                purchase_invoice_id: r.get(4)?,
                invoice_number: r.get(5)?,
                payment_date: r.get(6)?,
                payment_method: r.get(7)?,
                amount_minor: r.get(8)?,
                is_advance: r.get::<_, i64>(9)? == 1,
                reference_no: r.get(10)?,
                notes: r.get(11)?,
                status: r.get(12)?,
                reversal_reason: r.get(13)?,
                created_by_username: r.get(14)?,
                created_at: r.get(15)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}

pub fn record_supplier_payment(
    ctx: &AppContext,
    input: RecordSupplierPaymentInput,
) -> CoreResult<SupplierPaymentDto> {
    let session = ctx.session.require_permission("purchase.payment.create")?;
    if input.idempotency_key.trim().is_empty() {
        return Err(CoreError::Validation(
            "Idempotency key is required".to_string(),
        ));
    }
    if input.amount_minor <= 0 {
        return Err(CoreError::Validation(
            "Payment amount must be greater than zero".to_string(),
        ));
    }
    parse_iso_date(&input.payment_date, "Payment date")?;
    let method = input.payment_method.trim().to_uppercase();
    if !matches!(
        method.as_str(),
        "CASH" | "BANK" | "CARD" | "CHEQUE" | "OTHER"
    ) {
        return Err(CoreError::Validation(format!(
            "Invalid payment method '{method}'"
        )));
    }

    let is_advance = input.is_advance.unwrap_or(false) && input.purchase_invoice_id.is_none();
    let now = Utc::now().to_rfc3339();
    let payment_id = Uuid::new_v4().to_string();
    let payment_no = format!("SPAY-{}", &payment_id[..8].to_uppercase());

    ctx.db.with_tx(|tx| {
        let dup: i64 = tx.query_row(
            "SELECT COUNT(*) FROM supplier_payments WHERE idempotency_key = ?1",
            rusqlite::params![input.idempotency_key.trim()],
            |r| r.get(0),
        )?;
        if dup > 0 {
            return Err(CoreError::Conflict(
                "Duplicate payment submission blocked".to_string(),
            ));
        }

        let supp_exists: i64 = tx.query_row(
            "SELECT COUNT(*) FROM suppliers WHERE id = ?1",
            rusqlite::params![input.supplier_id],
            |r| r.get(0),
        )?;
        if supp_exists == 0 {
            return Err(CoreError::NotFound("Supplier not found".to_string()));
        }

        if let Some(ref inv_id) = input.purchase_invoice_id {
            let (inv_supp, inv_num, total_minor, paid_minor, bal_due, inv_status): (
                String,
                String,
                i64,
                i64,
                i64,
                String,
            ) = tx
                .query_row(
                    "SELECT supplier_id, invoice_number, total_minor, paid_minor, balance_due_minor, status
                     FROM purchase_invoices WHERE id = ?1",
                    rusqlite::params![inv_id],
                    |r| {
                        Ok((
                            r.get(0)?,
                            r.get(1)?,
                            r.get(2)?,
                            r.get(3)?,
                            r.get(4)?,
                            r.get(5)?,
                        ))
                    },
                )
                .optional()?
                .ok_or_else(|| CoreError::NotFound("Purchase invoice not found".to_string()))?;

            if inv_supp != input.supplier_id {
                return Err(CoreError::Validation(
                    "Invoice belongs to a different supplier".to_string(),
                ));
            }
            if inv_status == "CANCELLED" {
                return Err(CoreError::Conflict(
                    "Cannot pay a cancelled invoice".to_string(),
                ));
            }
            if input.amount_minor > bal_due {
                return Err(CoreError::Validation(format!(
                    "Payment ({}) exceeds remaining invoice balance ({}) for {inv_num}",
                    input.amount_minor, bal_due
                )));
            }

            let next_paid = paid_minor + input.amount_minor;
            let next_bal = total_minor - next_paid;
            let next_status = if next_bal <= 0 { "PAID" } else { "PARTIAL" };
            tx.execute(
                "UPDATE purchase_invoices SET paid_minor = ?1, balance_due_minor = ?2, status = ?3 WHERE id = ?4",
                rusqlite::params![next_paid, next_bal, next_status, inv_id],
            )?;
        }

        tx.execute(
            "INSERT INTO supplier_payments (
                id, payment_no, idempotency_key, supplier_id, purchase_invoice_id,
                payment_date, payment_method, amount_minor, is_advance,
                reference_no, notes, status, created_by, created_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, 'POSTED', ?12, ?13)",
            rusqlite::params![
                payment_id,
                payment_no,
                input.idempotency_key.trim(),
                input.supplier_id,
                clean_opt(input.purchase_invoice_id.as_deref()),
                input.payment_date,
                method,
                input.amount_minor,
                if is_advance { 1 } else { 0 },
                clean_opt(input.reference_no.as_deref()),
                clean_opt(input.notes.as_deref()),
                session.user_id,
                now,
            ],
        )?;

        append_supplier_ledger_tx(
            tx,
            &input.supplier_id,
            &input.payment_date,
            "PAYMENT",
            input.amount_minor,
            0,
            "supplier_payment",
            &payment_id,
            Some(
                clean_opt(input.notes.as_deref())
                    .as_deref()
                    .unwrap_or(&format!("Payment {payment_no} ({method})")),
            ),
            &session.user_id,
        )?;

        let credit_acct = if method == "CASH" {
            "acct-cash"
        } else {
            "acct-bank"
        };
        post_financial_pair_tx(
            tx,
            &payment_no,
            &input.payment_date,
            "acct-ap",
            credit_acct,
            input.amount_minor,
            "supplier_payment",
            &payment_id,
            &format!("Supplier payment {payment_no} via {method}"),
            &session.user_id,
        )?;

        record_audit(
            tx,
            Some(&session.user_id),
            &session.username,
            "SUPPLIER_PAYMENT_CREATE",
            "purchases",
            Some("supplier_payment"),
            Some(&payment_id),
            &format!("Recorded supplier payment {payment_no} ({} minor, {method})", input.amount_minor),
            Some(&json!({ "isAdvance": is_advance, "invoiceId": input.purchase_invoice_id })),
        )?;

        Ok(())
    })?;

    list_supplier_payments(ctx, None)?
        .into_iter()
        .find(|p| p.id == payment_id)
        .ok_or_else(|| CoreError::NotFound("Supplier payment not found".to_string()))
}

pub fn reverse_supplier_payment(
    ctx: &AppContext,
    payment_id: &str,
    reason: &str,
) -> CoreResult<SupplierPaymentDto> {
    let session = ctx.session.require_permission("purchase.payment.reverse")?;
    let clean_reason = reason.trim();
    if clean_reason.len() < 3 {
        return Err(CoreError::Validation(
            "Reversal reason (at least 3 characters) is required".to_string(),
        ));
    }
    let now = Utc::now().to_rfc3339();
    let rev_date = Utc::now().format("%Y-%m-%d").to_string();

    ctx.db.with_tx(|tx| {
        let (payment_no, supplier_id, inv_id, method, amount_minor, status): (
            String,
            String,
            Option<String>,
            String,
            i64,
            String,
        ) = tx
            .query_row(
                "SELECT payment_no, supplier_id, purchase_invoice_id, payment_method, amount_minor, status
                 FROM supplier_payments WHERE id = ?1",
                rusqlite::params![payment_id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?)),
            )
            .optional()?
            .ok_or_else(|| CoreError::NotFound("Supplier payment not found".to_string()))?;

        if status == "REVERSED" {
            return Err(CoreError::Conflict(
                "Supplier payment is already reversed".to_string(),
            ));
        }

        if let Some(ref iid) = inv_id {
            let (total_minor, paid_minor): (i64, i64) = tx.query_row(
                "SELECT total_minor, paid_minor FROM purchase_invoices WHERE id = ?1",
                rusqlite::params![iid],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )?;
            let next_paid = (paid_minor - amount_minor).max(0);
            let next_bal = total_minor - next_paid;
            let next_status = if next_paid <= 0 {
                "UNPAID"
            } else if next_bal <= 0 {
                "PAID"
            } else {
                "PARTIAL"
            };
            tx.execute(
                "UPDATE purchase_invoices SET paid_minor = ?1, balance_due_minor = ?2, status = ?3 WHERE id = ?4",
                rusqlite::params![next_paid, next_bal, next_status, iid],
            )?;
        }

        tx.execute(
            "UPDATE supplier_payments SET status = 'REVERSED', reversed_by = ?1, reversed_at = ?2, reversal_reason = ?3 WHERE id = ?4",
            rusqlite::params![session.user_id, now, clean_reason, payment_id],
        )?;

        append_supplier_ledger_tx(
            tx,
            &supplier_id,
            &rev_date,
            "PAYMENT_REVERSAL",
            0,
            amount_minor,
            "supplier_payment_reversal",
            payment_id,
            Some(&format!("Reversal of {payment_no}: {clean_reason}")),
            &session.user_id,
        )?;

        let debit_acct = if method == "CASH" {
            "acct-cash"
        } else {
            "acct-bank"
        };
        post_financial_pair_tx(
            tx,
            &format!("REV-{payment_no}"),
            &rev_date,
            debit_acct,
            "acct-ap",
            amount_minor,
            "supplier_payment_reversal",
            payment_id,
            &format!("Reversal of {payment_no}: {clean_reason}"),
            &session.user_id,
        )?;

        record_audit(
            tx,
            Some(&session.user_id),
            &session.username,
            "SUPPLIER_PAYMENT_REVERSE",
            "purchases",
            Some("supplier_payment"),
            Some(payment_id),
            &format!("Reversed supplier payment {payment_no}: {clean_reason}"),
            None,
        )?;

        Ok(())
    })?;

    list_supplier_payments(ctx, None)?
        .into_iter()
        .find(|p| p.id == payment_id)
        .ok_or_else(|| CoreError::NotFound("Supplier payment not found".to_string()))
}

// ---------------------------------------------------------------------------
// Purchase Returns
// ---------------------------------------------------------------------------

pub fn list_purchase_returns(
    ctx: &AppContext,
    supplier_id: Option<&str>,
) -> CoreResult<Vec<PurchaseReturnDto>> {
    ctx.session.require_permission("purchase.view")?;
    let conn = ctx.db.lock_conn()?;
    let mut stmt = conn.prepare(
        "SELECT pr.id, pr.return_number, pr.grn_id, gr.grn_number, pr.purchase_invoice_id,
                pr.supplier_id, s.name, pr.return_date, pr.reason_code, pr.reason,
                pr.supplier_credit_ref, pr.total_minor, pr.status, u.username, pr.created_at
         FROM purchase_returns pr
         LEFT JOIN goods_receipts gr ON gr.id = pr.grn_id
         JOIN suppliers s ON s.id = pr.supplier_id
         JOIN users u ON u.id = pr.created_by
         WHERE (?1 IS NULL OR pr.supplier_id = ?1)
         ORDER BY pr.created_at DESC
         LIMIT 200",
    )?;
    let mut returns = stmt
        .query_map(rusqlite::params![clean_opt(supplier_id)], |r| {
            Ok(PurchaseReturnDto {
                id: r.get(0)?,
                return_number: r.get(1)?,
                grn_id: r.get(2)?,
                grn_number: r.get(3)?,
                purchase_invoice_id: r.get(4)?,
                supplier_id: r.get(5)?,
                supplier_name: r.get(6)?,
                return_date: r.get(7)?,
                reason_code: r.get(8)?,
                reason: r.get(9)?,
                supplier_credit_ref: r.get(10)?,
                total_minor: r.get(11)?,
                status: r.get(12)?,
                created_by_username: r.get(13)?,
                created_at: r.get(14)?,
                items: Vec::new(),
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;

    let mut item_stmt = conn.prepare(
        "SELECT pri.id, pri.medicine_id, m.name, pri.batch_id, mb.batch_number,
                pri.quantity, pri.unit_cost_minor, pri.line_total_minor
         FROM purchase_return_items pri
         JOIN medicines m ON m.id = pri.medicine_id
         JOIN medicine_batches mb ON mb.id = pri.batch_id
         WHERE pri.purchase_return_id = ?1",
    )?;
    for ret in &mut returns {
        ret.items = item_stmt
            .query_map(rusqlite::params![ret.id], |r| {
                Ok(PurchaseReturnItemDto {
                    id: r.get(0)?,
                    medicine_id: r.get(1)?,
                    medicine_name: r.get(2)?,
                    batch_id: r.get(3)?,
                    batch_number: r.get(4)?,
                    quantity: r.get(5)?,
                    unit_cost_minor: r.get(6)?,
                    line_total_minor: r.get(7)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
    }

    Ok(returns)
}

pub fn create_purchase_return(
    ctx: &AppContext,
    input: CreatePurchaseReturnInput,
) -> CoreResult<PurchaseReturnDto> {
    let session = ctx.session.require_permission("purchase.return.create")?;
    if input.idempotency_key.trim().is_empty() {
        return Err(CoreError::Validation(
            "Idempotency key is required".to_string(),
        ));
    }
    if input.items.is_empty() {
        return Err(CoreError::Validation(
            "Return must include at least one item".to_string(),
        ));
    }
    parse_iso_date(&input.return_date, "Return date")?;
    let reason = input.reason.trim();
    if reason.len() < 3 {
        return Err(CoreError::Validation(
            "Return reason (at least 3 characters) is required".to_string(),
        ));
    }
    let reason_code = input.reason_code.trim().to_uppercase();
    if !matches!(
        reason_code.as_str(),
        "DAMAGED" | "EXPIRED" | "INCORRECT_SUPPLY" | "QUALITY_ISSUE" | "OTHER"
    ) {
        return Err(CoreError::Validation(format!(
            "Invalid return reason_code '{reason_code}'"
        )));
    }

    let now = Utc::now().to_rfc3339();
    let ret_id = Uuid::new_v4().to_string();
    let ret_number = format!("PRET-{}", &ret_id[..8].to_uppercase());

    ctx.db.with_tx(|tx| {
        let dup: i64 = tx.query_row(
            "SELECT COUNT(*) FROM purchase_returns WHERE idempotency_key = ?1",
            rusqlite::params![input.idempotency_key.trim()],
            |r| r.get(0),
        )?;
        if dup > 0 {
            return Err(CoreError::Conflict(
                "Duplicate purchase return submission blocked".to_string(),
            ));
        }

        let (grn_supp, branch_id): (String, String) = tx
            .query_row(
                "SELECT supplier_id, branch_id FROM goods_receipts WHERE id = ?1",
                rusqlite::params![input.grn_id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?
            .ok_or_else(|| CoreError::NotFound("Original goods receipt not found".to_string()))?;

        if grn_supp != input.supplier_id {
            return Err(CoreError::Validation(
                "Goods receipt belongs to a different supplier".to_string(),
            ));
        }

        let linked_inv_id: Option<String> = match clean_opt(input.purchase_invoice_id.as_deref()) {
            Some(id) => Some(id),
            None => tx
                .query_row(
                    "SELECT id FROM purchase_invoices WHERE grn_id = ?1 AND status != 'CANCELLED' LIMIT 1",
                    rusqlite::params![input.grn_id],
                    |r| r.get(0),
                )
                .optional()?,
        };

        let mut total_minor = 0_i64;
        let mut return_lines = Vec::with_capacity(input.items.len());

        for item in &input.items {
            if item.quantity <= 0 {
                return Err(CoreError::Validation(
                    "Return quantity must be positive".to_string(),
                ));
            }
            let (gri_grn, med_id, batch_id, qty_received, unit_cost_minor): (
                String,
                String,
                String,
                i64,
                i64,
            ) = tx
                .query_row(
                    "SELECT grn_id, medicine_id, batch_id, quantity_received, unit_cost_minor
                     FROM goods_receipt_items WHERE id = ?1",
                    rusqlite::params![item.goods_receipt_item_id],
                    |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
                )
                .optional()?
                .ok_or_else(|| CoreError::NotFound("Goods receipt item not found".to_string()))?;

            if gri_grn != input.grn_id {
                return Err(CoreError::Validation(
                    "Goods receipt item does not belong to selected goods receipt".to_string(),
                ));
            }

            let prev_returned: i64 = tx.query_row(
                "SELECT COALESCE(SUM(pri.quantity), 0)
                 FROM purchase_return_items pri
                 JOIN purchase_returns pr ON pr.id = pri.purchase_return_id
                 WHERE pri.goods_receipt_item_id = ?1 AND pr.status = 'POSTED'",
                rusqlite::params![item.goods_receipt_item_id],
                |r| r.get(0),
            )?;

            if prev_returned + item.quantity > qty_received {
                return Err(CoreError::Validation(format!(
                    "Return quantity ({}) exceeds remaining returnable receipt quantity ({})",
                    item.quantity,
                    (qty_received - prev_returned).max(0)
                )));
            }

            // Deduct physical batch inventory (fails cleanly if already sold/depleted!)
            let (prev_stock, next_stock) =
                apply_batch_delta_tx(tx, &batch_id, &branch_id, -item.quantity, false)?;

            record_stock_movement(
                tx,
                &branch_id,
                &med_id,
                &batch_id,
                "PURCHASE_RETURN",
                -item.quantity,
                prev_stock,
                next_stock,
                unit_cost_minor,
                "purchase_return",
                &ret_id,
                &format!("Purchase return {ret_number} ({reason_code}): {reason}"),
                &session.user_id,
            )?;

            let line_total = multiply_qty_minor(unit_cost_minor, item.quantity)?;
            total_minor += line_total;
            return_lines.push((
                item.goods_receipt_item_id.clone(),
                med_id,
                batch_id,
                item.quantity,
                unit_cost_minor,
                line_total,
            ));
        }

        tx.execute(
            "INSERT INTO purchase_returns (
                id, return_number, idempotency_key, grn_id, purchase_invoice_id,
                supplier_id, branch_id, return_date, reason_code, reason,
                supplier_credit_ref, notes, total_minor, status, created_by, created_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, 'POSTED', ?14, ?15)",
            rusqlite::params![
                ret_id,
                ret_number,
                input.idempotency_key.trim(),
                input.grn_id,
                linked_inv_id,
                input.supplier_id,
                branch_id,
                input.return_date,
                reason_code,
                reason,
                clean_opt(input.supplier_credit_ref.as_deref()),
                clean_opt(input.notes.as_deref()),
                total_minor,
                session.user_id,
                now,
            ],
        )?;

        for (gri_id, med_id, batch_id, qty, unit_cost, line_total) in return_lines {
            tx.execute(
                "INSERT INTO purchase_return_items (
                    id, purchase_return_id, goods_receipt_item_id, medicine_id, batch_id,
                    quantity, unit_cost_minor, line_total_minor, physical_stock_deducted
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 1)",
                rusqlite::params![
                    Uuid::new_v4().to_string(),
                    ret_id,
                    gri_id,
                    med_id,
                    batch_id,
                    qty,
                    unit_cost,
                    line_total,
                ],
            )?;
        }

        // Apply credit against open linked purchase invoice balance if unpaid/partial
        if let Some(ref inv_id) = linked_inv_id {
            let (total_inv, paid_inv, bal_due): (i64, i64, i64) = tx.query_row(
                "SELECT total_minor, paid_minor, balance_due_minor FROM purchase_invoices WHERE id = ?1",
                rusqlite::params![inv_id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )?;
            let credit_applied = total_minor.min(bal_due.max(0));
            if credit_applied > 0 {
                let next_bal = bal_due - credit_applied;
                let next_status = if next_bal <= 0 {
                    "PAID"
                } else if paid_inv > 0 || next_bal < total_inv {
                    "PARTIAL"
                } else {
                    "UNPAID"
                };
                tx.execute(
                    "UPDATE purchase_invoices SET balance_due_minor = ?1, status = ?2 WHERE id = ?3",
                    rusqlite::params![next_bal, next_status, inv_id],
                )?;
            }
        }

        append_supplier_ledger_tx(
            tx,
            &input.supplier_id,
            &input.return_date,
            "PURCHASE_RETURN",
            total_minor,
            0,
            "purchase_return",
            &ret_id,
            Some(&format!("Purchase return {ret_number}: {reason}")),
            &session.user_id,
        )?;

        post_financial_pair_tx(
            tx,
            &ret_number,
            &input.return_date,
            "acct-ap",
            "acct-inv",
            total_minor,
            "purchase_return",
            &ret_id,
            &format!("Purchase return {ret_number} ({reason_code})"),
            &session.user_id,
        )?;

        record_audit(
            tx,
            Some(&session.user_id),
            &session.username,
            "PURCHASE_RETURN_CREATE",
            "purchases",
            Some("purchase_return"),
            Some(&ret_id),
            &format!("Created purchase return {ret_number} (credit {} minor)", total_minor),
            None,
        )?;

        Ok(())
    })?;

    list_purchase_returns(ctx, None)?
        .into_iter()
        .find(|r| r.id == ret_id)
        .ok_or_else(|| CoreError::NotFound("Purchase return not found".to_string()))
}

fn clean_opt(value: Option<&str>) -> Option<String> {
    value
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned)
}
