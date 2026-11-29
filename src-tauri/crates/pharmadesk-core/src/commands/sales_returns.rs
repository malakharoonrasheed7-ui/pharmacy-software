use chrono::Utc;
use rusqlite::OptionalExtension;
use serde::{Deserialize, Serialize};
use serde_json::json;
use uuid::Uuid;

use crate::audit::record_audit;
use crate::commands::inventory::{apply_batch_delta_tx, record_stock_movement};
use crate::commands::pos::{
    append_customer_ledger_tx, business_today_and_warning, post_balanced_entries_tx, SaleDto,
    SaleItemDto, SalePaymentDto,
};
use crate::error::{CoreError, CoreResult};
use crate::AppContext;

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SalesHistoryFilter {
    pub search: Option<String>,
    pub date_from: Option<String>,
    pub date_to: Option<String>,
    pub customer_id: Option<String>,
    pub cashier_id: Option<String>,
    pub payment_method: Option<String>,
    pub status: Option<String>,
    pub limit: Option<i64>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SalesReturnItemInput {
    pub sale_item_id: String,
    pub quantity: i64,
    pub restock_action: Option<String>, // RESTOCK | QUARANTINE | DAMAGED
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateSalesReturnInput {
    pub idempotency_key: String,
    pub original_sale_id: String,
    pub cash_session_id: Option<String>,
    pub refund_method: String, // CASH | CARD | BANK | CREDIT_ADJUSTMENT | OTHER
    pub reason_code: Option<String>,
    pub reason: String,
    pub items: Vec<SalesReturnItemInput>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SalesReturnItemDto {
    pub id: String,
    pub sale_item_id: String,
    pub medicine_id: String,
    pub medicine_name: String,
    pub batch_id: String,
    pub batch_number: String,
    pub quantity: i64,
    pub unit_refund_minor: i64,
    pub line_refund_minor: i64,
    pub restock_action: String,
    pub restocked: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SalesReturnDto {
    pub id: String,
    pub return_number: String,
    pub original_sale_id: String,
    pub original_invoice_number: String,
    pub customer_id: Option<String>,
    pub customer_name: String,
    pub return_date: String,
    pub reason_code: Option<String>,
    pub reason: String,
    pub refund_method: String,
    pub total_refund_minor: i64,
    pub created_by_username: String,
    pub created_at: String,
    pub items: Vec<SalesReturnItemDto>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReceiptLineDto {
    pub medicine_name: String,
    pub batch_number: String,
    pub expiry_date: String,
    pub quantity: i64,
    pub unit_price_minor: i64,
    pub discount_minor: i64,
    pub line_total_minor: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReceiptPayloadDto {
    pub format: String, // 58mm | 80mm | A4
    pub pharmacy_name: String,
    pub pharmacy_phone: Option<String>,
    pub pharmacy_address: Option<String>,
    pub pharmacy_license: Option<String>,
    pub currency_symbol: String,
    pub invoice_number: String,
    pub sale_date: String,
    pub completed_at: String,
    pub cashier_name: String,
    pub customer_name: String,
    pub subtotal_minor: i64,
    pub discount_minor: i64,
    pub tax_minor: i64,
    pub total_minor: i64,
    pub paid_minor: i64,
    pub change_minor: i64,
    pub balance_due_minor: i64,
    pub footer_text: String,
    pub items: Vec<ReceiptLineDto>,
    pub payments: Vec<SalePaymentDto>,
    pub thermal_text: String,
}

pub trait EscPosPrinterTransport {
    fn write_bytes(&self, device_target: &str, payload: &[u8]) -> CoreResult<()>;
}

pub struct LocalPrinterGateway;

impl EscPosPrinterTransport for LocalPrinterGateway {
    fn write_bytes(&self, device_target: &str, payload: &[u8]) -> CoreResult<()> {
        let target = device_target.trim();
        if target.is_empty() || payload.is_empty() {
            return Err(CoreError::Validation(
                "Printer device path/name and non-empty receipt payload are required".to_string(),
            ));
        }
        Err(CoreError::NotFound(format!(
            "Raw ESC/POS device '{target}' is not attached or accessible; use system print dialog"
        )))
    }
}

pub fn list_sales(ctx: &AppContext, filter: SalesHistoryFilter) -> CoreResult<Vec<SaleDto>> {
    let session = ctx.session.require_permission("pos.sale.view")?;
    let conn = ctx.db.lock_conn()?;
    let limit = filter.limit.unwrap_or(200).clamp(1, 500);
    let search = clean_opt(filter.search.as_deref()).map(|s| format!("%{}%", s.to_lowercase()));

    let mut stmt = conn.prepare(
        "SELECT s.id, s.invoice_number, s.branch_id, s.customer_id,
                COALESCE(s.customer_name_snapshot, c.name, 'Walk-in Customer'),
                s.cash_session_id, s.cashier_id,
                COALESCE(s.cashier_name_snapshot, u.full_name, u.username),
                s.status, s.sale_date, s.subtotal_minor, s.discount_minor,
                s.invoice_discount_minor, s.tax_minor, s.total_minor,
                s.paid_minor, s.change_minor, s.balance_due_minor, s.total_cost_minor,
                s.notes, s.created_at, s.completed_at
         FROM sales s
         LEFT JOIN customers c ON c.id = s.customer_id
         JOIN users u ON u.id = s.cashier_id
         WHERE s.branch_id = ?1
           AND (?2 IS NULL OR (
                lower(s.invoice_number) LIKE ?2
                OR lower(COALESCE(s.customer_name_snapshot, c.name, '')) LIKE ?2
           ))
           AND (?3 IS NULL OR s.sale_date >= ?3)
           AND (?4 IS NULL OR s.sale_date <= ?4)
           AND (?5 IS NULL OR s.customer_id = ?5)
           AND (?6 IS NULL OR s.cashier_id = ?6)
           AND (?7 IS NULL OR s.status = ?7)
           AND (?8 IS NULL OR EXISTS (
                SELECT 1 FROM sale_payments sp
                WHERE sp.sale_id = s.id AND sp.payment_method = ?8 AND sp.status = 'POSTED'
           ))
         ORDER BY s.created_at DESC
         LIMIT ?9",
    )?;

    let mut sales = stmt
        .query_map(
            rusqlite::params![
                session.branch_id,
                search,
                clean_opt(filter.date_from.as_deref()),
                clean_opt(filter.date_to.as_deref()),
                clean_opt(filter.customer_id.as_deref()),
                clean_opt(filter.cashier_id.as_deref()),
                clean_opt(filter.status.as_deref()),
                clean_opt(filter.payment_method.as_deref()),
                limit,
            ],
            |r| {
                Ok(SaleDto {
                    id: r.get(0)?,
                    invoice_number: r.get(1)?,
                    branch_id: r.get(2)?,
                    customer_id: r.get(3)?,
                    customer_name: r.get(4)?,
                    cash_session_id: r.get(5)?,
                    cashier_id: r.get(6)?,
                    cashier_name: r.get(7)?,
                    status: r.get(8)?,
                    sale_date: r.get(9)?,
                    subtotal_minor: r.get(10)?,
                    discount_minor: r.get(11)?,
                    invoice_discount_minor: r.get(12)?,
                    tax_minor: r.get(13)?,
                    total_minor: r.get(14)?,
                    paid_minor: r.get(15)?,
                    change_minor: r.get(16)?,
                    balance_due_minor: r.get(17)?,
                    total_cost_minor: r.get(18)?,
                    notes: r.get(19)?,
                    created_at: r.get(20)?,
                    completed_at: r.get(21)?,
                    items: Vec::new(),
                    payments: Vec::new(),
                })
            },
        )?
        .collect::<Result<Vec<_>, _>>()?;

    for s in &mut sales {
        load_sale_children(&conn, s)?;
    }

    Ok(sales)
}

pub fn get_sale_detail(ctx: &AppContext, sale_id: &str) -> CoreResult<SaleDto> {
    ctx.session.require_permission("pos.sale.view")?;
    let conn = ctx.db.lock_conn()?;
    let mut sale: SaleDto = conn
        .query_row(
            "SELECT s.id, s.invoice_number, s.branch_id, s.customer_id,
                    COALESCE(s.customer_name_snapshot, c.name, 'Walk-in Customer'),
                    s.cash_session_id, s.cashier_id,
                    COALESCE(s.cashier_name_snapshot, u.full_name, u.username),
                    s.status, s.sale_date, s.subtotal_minor, s.discount_minor,
                    s.invoice_discount_minor, s.tax_minor, s.total_minor,
                    s.paid_minor, s.change_minor, s.balance_due_minor, s.total_cost_minor,
                    s.notes, s.created_at, s.completed_at
             FROM sales s
             LEFT JOIN customers c ON c.id = s.customer_id
             JOIN users u ON u.id = s.cashier_id
             WHERE s.id = ?1",
            rusqlite::params![sale_id],
            |r| {
                Ok(SaleDto {
                    id: r.get(0)?,
                    invoice_number: r.get(1)?,
                    branch_id: r.get(2)?,
                    customer_id: r.get(3)?,
                    customer_name: r.get(4)?,
                    cash_session_id: r.get(5)?,
                    cashier_id: r.get(6)?,
                    cashier_name: r.get(7)?,
                    status: r.get(8)?,
                    sale_date: r.get(9)?,
                    subtotal_minor: r.get(10)?,
                    discount_minor: r.get(11)?,
                    invoice_discount_minor: r.get(12)?,
                    tax_minor: r.get(13)?,
                    total_minor: r.get(14)?,
                    paid_minor: r.get(15)?,
                    change_minor: r.get(16)?,
                    balance_due_minor: r.get(17)?,
                    total_cost_minor: r.get(18)?,
                    notes: r.get(19)?,
                    created_at: r.get(20)?,
                    completed_at: r.get(21)?,
                    items: Vec::new(),
                    payments: Vec::new(),
                })
            },
        )
        .optional()?
        .ok_or_else(|| CoreError::NotFound("Sale record not found".to_string()))?;

    load_sale_children(&conn, &mut sale)?;
    Ok(sale)
}

fn load_sale_children(conn: &rusqlite::Connection, sale: &mut SaleDto) -> CoreResult<()> {
    let mut item_stmt = conn.prepare(
        "SELECT si.id, si.medicine_id,
                CASE WHEN si.medicine_name_snapshot != '' THEN si.medicine_name_snapshot ELSE m.name END,
                COALESCE(si.sku_snapshot, m.sku),
                COALESCE(si.barcode_snapshot, m.barcode),
                si.batch_id,
                CASE WHEN si.batch_number_snapshot != '' THEN si.batch_number_snapshot ELSE mb.batch_number END,
                CASE WHEN si.expiry_date_snapshot != '' THEN si.expiry_date_snapshot ELSE mb.expiry_date END,
                si.quantity, si.returned_qty,
                CASE WHEN si.original_unit_price_minor > 0 THEN si.original_unit_price_minor ELSE si.unit_price_minor END,
                si.unit_price_minor, si.unit_cost_minor, si.discount_minor,
                si.tax_rate_bps, si.tax_minor, si.line_total_minor
         FROM sale_items si
         JOIN medicines m ON m.id = si.medicine_id
         JOIN medicine_batches mb ON mb.id = si.batch_id
         WHERE si.sale_id = ?1",
    )?;
    sale.items = item_stmt
        .query_map(rusqlite::params![sale.id], |r| {
            let qty: i64 = r.get(8)?;
            let ret: i64 = r.get(9)?;
            Ok(SaleItemDto {
                id: r.get(0)?,
                medicine_id: r.get(1)?,
                medicine_name: r.get(2)?,
                sku: r.get(3)?,
                barcode: r.get(4)?,
                batch_id: r.get(5)?,
                batch_number: r.get(6)?,
                expiry_date: r.get(7)?,
                quantity: qty,
                returned_qty: ret,
                returnable_qty: (qty - ret).max(0),
                original_unit_price_minor: r.get(10)?,
                unit_price_minor: r.get(11)?,
                unit_cost_minor: r.get(12)?,
                discount_minor: r.get(13)?,
                tax_rate_bps: r.get(14)?,
                tax_minor: r.get(15)?,
                line_total_minor: r.get(16)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;

    let mut pay_stmt = conn.prepare(
        "SELECT id, payment_method, amount_minor, reference_no, created_at
         FROM sale_payments WHERE sale_id = ?1 AND status = 'POSTED'",
    )?;
    sale.payments = pay_stmt
        .query_map(rusqlite::params![sale.id], |r| {
            Ok(SalePaymentDto {
                id: r.get(0)?,
                payment_method: r.get(1)?,
                amount_minor: r.get(2)?,
                reference_no: r.get(3)?,
                created_at: r.get(4)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;

    Ok(())
}

// ---------------------------------------------------------------------------
// Sales Returns & Refunds
// ---------------------------------------------------------------------------

pub fn list_sales_returns(
    ctx: &AppContext,
    original_sale_id: Option<&str>,
) -> CoreResult<Vec<SalesReturnDto>> {
    ctx.session.require_permission("pos.sale.view")?;
    let conn = ctx.db.lock_conn()?;
    let mut stmt = conn.prepare(
        "SELECT sr.id, sr.return_number, sr.original_sale_id, s.invoice_number,
                sr.customer_id, COALESCE(s.customer_name_snapshot, c.name, 'Walk-in Customer'),
                sr.return_date, sr.reason_code, sr.reason, sr.refund_method,
                sr.total_refund_minor, u.username, sr.created_at
         FROM sales_returns sr
         JOIN sales s ON s.id = sr.original_sale_id
         LEFT JOIN customers c ON c.id = sr.customer_id
         JOIN users u ON u.id = sr.created_by
         WHERE (?1 IS NULL OR sr.original_sale_id = ?1)
         ORDER BY sr.created_at DESC
         LIMIT 200",
    )?;
    let mut returns = stmt
        .query_map(rusqlite::params![clean_opt(original_sale_id)], |r| {
            Ok(SalesReturnDto {
                id: r.get(0)?,
                return_number: r.get(1)?,
                original_sale_id: r.get(2)?,
                original_invoice_number: r.get(3)?,
                customer_id: r.get(4)?,
                customer_name: r.get(5)?,
                return_date: r.get(6)?,
                reason_code: r.get(7)?,
                reason: r.get(8)?,
                refund_method: r.get(9)?,
                total_refund_minor: r.get(10)?,
                created_by_username: r.get(11)?,
                created_at: r.get(12)?,
                items: Vec::new(),
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;

    let mut item_stmt = conn.prepare(
        "SELECT sri.id, sri.sale_item_id, sri.medicine_id,
                COALESCE(sri.medicine_name_snapshot, m.name),
                sri.batch_id,
                COALESCE(sri.batch_number_snapshot, mb.batch_number),
                sri.quantity, sri.unit_refund_minor, sri.line_refund_minor,
                sri.restock_action, sri.restocked
         FROM sales_return_items sri
         JOIN medicines m ON m.id = sri.medicine_id
         JOIN medicine_batches mb ON mb.id = sri.batch_id
         WHERE sri.sales_return_id = ?1",
    )?;
    for ret in &mut returns {
        ret.items = item_stmt
            .query_map(rusqlite::params![ret.id], |r| {
                Ok(SalesReturnItemDto {
                    id: r.get(0)?,
                    sale_item_id: r.get(1)?,
                    medicine_id: r.get(2)?,
                    medicine_name: r.get(3)?,
                    batch_id: r.get(4)?,
                    batch_number: r.get(5)?,
                    quantity: r.get(6)?,
                    unit_refund_minor: r.get(7)?,
                    line_refund_minor: r.get(8)?,
                    restock_action: r.get(9)?,
                    restocked: r.get::<_, i64>(10)? == 1,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
    }
    Ok(returns)
}

pub fn create_sales_return(
    ctx: &AppContext,
    input: CreateSalesReturnInput,
) -> CoreResult<SalesReturnDto> {
    let session = ctx.session.require_permission("pos.return.create")?;
    if !session.permissions.contains("pos.refund.create")
        && !session.permissions.contains("pos.return.create")
    {
        return Err(CoreError::PermissionDenied("pos.refund.create".to_string()));
    }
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
    let clean_reason = input.reason.trim();
    if clean_reason.len() < 3 {
        return Err(CoreError::Validation(
            "Return reason (at least 3 characters) is required".to_string(),
        ));
    }
    let refund_method = input.refund_method.trim().to_uppercase();
    if !matches!(
        refund_method.as_str(),
        "CASH" | "CARD" | "BANK" | "CREDIT_ADJUSTMENT" | "OTHER"
    ) {
        return Err(CoreError::Validation(format!(
            "Invalid refund_method '{refund_method}'"
        )));
    }

    let now = Utc::now().to_rfc3339();
    let ret_id = Uuid::new_v4().to_string();
    let ret_number = format!("SRET-{}", &ret_id[..8].to_uppercase());

    ctx.db.with_tx(|tx| {
        let dup: i64 = tx.query_row(
            "SELECT COUNT(*) FROM sales_returns WHERE idempotency_key = ?1",
            rusqlite::params![input.idempotency_key.trim()],
            |r| r.get(0),
        )?;
        if dup > 0 {
            return Err(CoreError::Conflict(
                "Duplicate sales return submission blocked".to_string(),
            ));
        }

        let (orig_inv_no, branch_id, customer_id, sale_status, sale_total_minor): (
            String,
            String,
            Option<String>,
            String,
            i64,
        ) = tx
            .query_row(
                "SELECT invoice_number, branch_id, customer_id, status, total_minor
                 FROM sales WHERE id = ?1",
                rusqlite::params![input.original_sale_id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
            )
            .optional()?
            .ok_or_else(|| CoreError::NotFound("Original sale not found".to_string()))?;

        if !matches!(sale_status.as_str(), "COMPLETED" | "PARTIAL_RETURN") {
            return Err(CoreError::Conflict(format!(
                "Cannot return items for sale {orig_inv_no} in status '{sale_status}'"
            )));
        }

        if refund_method == "CREDIT_ADJUSTMENT"
            && customer_id.as_deref().unwrap_or("cust-walk-in") == "cust-walk-in"
        {
            return Err(CoreError::Validation(
                "CREDIT_ADJUSTMENT refund requires a named customer".to_string(),
            ));
        }

        let default_restock: bool = tx
            .query_row(
                "SELECT allow_restock_on_return FROM pharmacy_settings LIMIT 1",
                [],
                |r| r.get::<_, i64>(0),
            )
            .unwrap_or(1)
            == 1;

        let active_cash_session_id = match clean_opt(input.cash_session_id.as_deref()) {
            Some(cs_id) => {
                let st: Option<String> = tx
                    .query_row(
                        "SELECT status FROM cash_sessions WHERE id = ?1",
                        rusqlite::params![cs_id],
                        |r| r.get(0),
                    )
                    .optional()?;
                if st.as_deref() != Some("OPEN") {
                    return Err(CoreError::Conflict(
                        "Selected cash session is not OPEN".to_string(),
                    ));
                }
                Some(cs_id)
            }
            None => {
                let open_id: Option<String> = tx
                    .query_row(
                        "SELECT cs.id FROM cash_sessions cs
                         JOIN cash_registers cr ON cr.id = cs.register_id
                         WHERE cr.branch_id = ?1 AND cs.status = 'OPEN'
                         ORDER BY cs.opened_at DESC LIMIT 1",
                        rusqlite::params![branch_id],
                        |r| r.get(0),
                    )
                    .optional()?;
                if refund_method == "CASH" && open_id.is_none() {
                    return Err(CoreError::Validation(
                        "Open a cash register session before issuing cash refunds".to_string(),
                    ));
                }
                open_id
            }
        };

        let (today, _) = business_today_and_warning(tx);
        let return_date = today.format("%Y-%m-%d").to_string();

        let mut total_refund_minor = 0_i64;
        let mut tax_refund_minor = 0_i64;
        let mut restocked_cost_minor = 0_i64;

        struct PreparedReturnLine {
            sale_item_id: String,
            medicine_id: String,
            medicine_name: String,
            batch_id: String,
            batch_number: String,
            quantity: i64,
            unit_refund_minor: i64,
            unit_cost_minor: i64,
            line_refund_minor: i64,
            restock_action: String,
            restocked: bool,
        }
        let mut prepared = Vec::with_capacity(input.items.len());

        for item in &input.items {
            if item.quantity <= 0 {
                return Err(CoreError::Validation(
                    "Return quantity must be positive".to_string(),
                ));
            }
            let (
                si_sale_id,
                med_id,
                med_name,
                batch_id,
                batch_number,
                orig_qty,
                returned_qty,
                unit_cost_minor,
                line_tax_minor,
                line_total_minor,
            ): (
                String,
                String,
                String,
                String,
                String,
                i64,
                i64,
                i64,
                i64,
                i64,
            ) = tx
                .query_row(
                    "SELECT si.sale_id, si.medicine_id,
                            CASE WHEN si.medicine_name_snapshot != '' THEN si.medicine_name_snapshot ELSE m.name END,
                            si.batch_id,
                            CASE WHEN si.batch_number_snapshot != '' THEN si.batch_number_snapshot ELSE mb.batch_number END,
                            si.quantity, si.returned_qty, si.unit_cost_minor, si.tax_minor, si.line_total_minor
                     FROM sale_items si
                     JOIN medicines m ON m.id = si.medicine_id
                     JOIN medicine_batches mb ON mb.id = si.batch_id
                     WHERE si.id = ?1",
                    rusqlite::params![item.sale_item_id],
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
                            r.get(9)?,
                        ))
                    },
                )
                .optional()?
                .ok_or_else(|| CoreError::NotFound("Original sale item not found".to_string()))?;

            if si_sale_id != input.original_sale_id {
                return Err(CoreError::Validation(
                    "Sale item does not belong to original sale".to_string(),
                ));
            }
            let returnable = orig_qty - returned_qty;
            if item.quantity > returnable {
                return Err(CoreError::Validation(format!(
                    "Return quantity ({}) exceeds returnable quantity ({}) for '{med_name}'",
                    item.quantity, returnable
                )));
            }

            let action = item
                .restock_action
                .as_deref()
                .map(|s| s.trim().to_uppercase())
                .unwrap_or_else(|| {
                    if default_restock {
                        "RESTOCK".to_string()
                    } else {
                        "QUARANTINE".to_string()
                    }
                });
            if !matches!(action.as_str(), "RESTOCK" | "QUARANTINE" | "DAMAGED") {
                return Err(CoreError::Validation(format!(
                    "Invalid restock_action '{action}'"
                )));
            }

            // Proportional exact integer refund
            let already_refunded_on_line: i64 = tx.query_row(
                "SELECT COALESCE(SUM(line_refund_minor), 0)
                 FROM sales_return_items WHERE sale_item_id = ?1",
                rusqlite::params![item.sale_item_id],
                |r| r.get(0),
            )?;
            let line_refund_minor = if item.quantity == returnable {
                (line_total_minor - already_refunded_on_line).max(0)
            } else {
                ((line_total_minor as i128 * item.quantity as i128) + (orig_qty as i128 / 2))
                    as i64
                    / orig_qty
            };
            let line_tax_refund = ((line_tax_minor as i128 * item.quantity as i128)
                + (orig_qty as i128 / 2)) as i64
                / orig_qty;
            let unit_refund_minor = line_refund_minor / item.quantity;

            // Execute restock vs quarantine/damaged policy
            let restocked = if action == "RESTOCK" {
                let (batch_status, expiry_date): (String, String) = tx.query_row(
                    "SELECT status, expiry_date FROM medicine_batches WHERE id = ?1",
                    rusqlite::params![batch_id],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )?;
                let is_expired = chrono::NaiveDate::parse_from_str(&expiry_date, "%Y-%m-%d")
                    .map(|d| d < today)
                    .unwrap_or(true);
                if matches!(batch_status.as_str(), "QUARANTINED" | "WRITTEN_OFF" | "EXPIRED")
                    || is_expired
                {
                    return Err(CoreError::Validation(format!(
                        "Cannot restock batch '{batch_number}' ({batch_status}, exp {expiry_date}) into sellable stock; choose QUARANTINE or DAMAGED"
                    )));
                }
                let (prev, next) =
                    apply_batch_delta_tx(tx, &batch_id, &branch_id, item.quantity, false)?;
                record_stock_movement(
                    tx,
                    &branch_id,
                    &med_id,
                    &batch_id,
                    "SALE_RETURN",
                    item.quantity,
                    prev,
                    next,
                    unit_cost_minor,
                    "sales_return",
                    &ret_id,
                    &format!("Restocked return {ret_number}: {clean_reason}"),
                    &session.user_id,
                )?;
                restocked_cost_minor += unit_cost_minor * item.quantity;
                true
            } else {
                // Non-restocked return: sellable batch_inventory remains untouched while
                // recording immutable quarantine/write-off audit movement entries.
                let curr_qty: i64 = tx.query_row(
                    "SELECT quantity_on_hand FROM batch_inventory WHERE batch_id = ?1 AND branch_id = ?2",
                    rusqlite::params![batch_id, branch_id],
                    |r| r.get(0),
                )?;
                record_stock_movement(
                    tx,
                    &branch_id,
                    &med_id,
                    &batch_id,
                    "SALE_RETURN",
                    item.quantity,
                    curr_qty,
                    curr_qty + item.quantity,
                    unit_cost_minor,
                    "sales_return",
                    &ret_id,
                    &format!("Returned ({action}) {ret_number}: {clean_reason}"),
                    &session.user_id,
                )?;
                record_stock_movement(
                    tx,
                    &branch_id,
                    &med_id,
                    &batch_id,
                    "EXPIRED_WRITEOFF",
                    -item.quantity,
                    curr_qty + item.quantity,
                    curr_qty,
                    unit_cost_minor,
                    "sales_return",
                    &ret_id,
                    &format!("Excluded non-sellable return ({action}) from sellable stock"),
                    &session.user_id,
                )?;
                false
            };

            tx.execute(
                "UPDATE sale_items SET returned_qty = returned_qty + ?1 WHERE id = ?2",
                rusqlite::params![item.quantity, item.sale_item_id],
            )?;

            total_refund_minor += line_refund_minor;
            tax_refund_minor += line_tax_refund;

            prepared.push(PreparedReturnLine {
                sale_item_id: item.sale_item_id.clone(),
                medicine_id: med_id,
                medicine_name: med_name,
                batch_id,
                batch_number,
                quantity: item.quantity,
                unit_refund_minor,
                unit_cost_minor,
                line_refund_minor,
                restock_action: action,
                restocked,
            });
        }

        let prev_refunds_total: i64 = tx.query_row(
            "SELECT COALESCE(SUM(total_refund_minor), 0)
             FROM sales_returns WHERE original_sale_id = ?1 AND status = 'POSTED'",
            rusqlite::params![input.original_sale_id],
            |r| r.get(0),
        )?;
        if prev_refunds_total + total_refund_minor > sale_total_minor {
            return Err(CoreError::Validation(
                "Total refunds cannot exceed original sale amount".to_string(),
            ));
        }

        tx.execute(
            "INSERT INTO sales_returns (
                id, return_number, idempotency_key, original_sale_id, branch_id,
                customer_id, cash_session_id, return_date, reason_code, reason,
                refund_method, total_refund_minor, status, created_by, created_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, 'POSTED', ?13, ?14)",
            rusqlite::params![
                ret_id,
                ret_number,
                input.idempotency_key.trim(),
                input.original_sale_id,
                branch_id,
                customer_id,
                active_cash_session_id,
                return_date,
                clean_opt(input.reason_code.as_deref()),
                clean_reason,
                refund_method,
                total_refund_minor,
                session.user_id,
                now,
            ],
        )?;

        for line in prepared {
            tx.execute(
                "INSERT INTO sales_return_items (
                    id, sales_return_id, sale_item_id, medicine_id, batch_id,
                    medicine_name_snapshot, batch_number_snapshot, quantity,
                    unit_refund_minor, unit_cost_minor, line_refund_minor,
                    restock_eligible, restocked, restock_action
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)",
                rusqlite::params![
                    Uuid::new_v4().to_string(),
                    ret_id,
                    line.sale_item_id,
                    line.medicine_id,
                    line.batch_id,
                    line.medicine_name,
                    line.batch_number,
                    line.quantity,
                    line.unit_refund_minor,
                    line.unit_cost_minor,
                    line.line_refund_minor,
                    if line.restocked { 1 } else { 0 },
                    if line.restocked { 1 } else { 0 },
                    line.restock_action,
                ],
            )?;
        }

        // Update sale status (PARTIAL_RETURN vs RETURNED)
        let remaining_returnable: i64 = tx.query_row(
            "SELECT COALESCE(SUM(quantity - returned_qty), 0) FROM sale_items WHERE sale_id = ?1",
            rusqlite::params![input.original_sale_id],
            |r| r.get(0),
        )?;
        let next_sale_status = if remaining_returnable <= 0 {
            "RETURNED"
        } else {
            "PARTIAL_RETURN"
        };
        tx.execute(
            "UPDATE sales SET status = ?1 WHERE id = ?2",
            rusqlite::params![next_sale_status, input.original_sale_id],
        )?;

        if refund_method == "CREDIT_ADJUSTMENT" {
            if let Some(ref cid) = customer_id {
                append_customer_ledger_tx(
                    tx,
                    cid,
                    &return_date,
                    "RETURN_CREDIT",
                    0,
                    total_refund_minor,
                    "sales_return",
                    &ret_id,
                    Some(&format!("Credit adjustment from return {ret_number}")),
                    &session.user_id,
                )?;
            }
        }

        // Balanced refund financial entries
        let net_refund_rev = total_refund_minor - tax_refund_minor;
        let refund_credit_acct = match refund_method.as_str() {
            "CASH" => "acct-cash",
            "CREDIT_ADJUSTMENT" => "acct-ar",
            _ => "acct-bank",
        };
        post_balanced_entries_tx(
            tx,
            &ret_number,
            &return_date,
            &[
                ("acct-sales-ret", net_refund_rev),
                ("acct-tax-pay", tax_refund_minor),
            ],
            &[(refund_credit_acct, total_refund_minor)],
            "sales_return",
            &ret_id,
            &format!("Sales return {ret_number} on {orig_inv_no}"),
            &session.user_id,
        )?;
        if restocked_cost_minor > 0 {
            post_balanced_entries_tx(
                tx,
                &format!("COGS-RET-{ret_number}"),
                &return_date,
                &[("acct-inv", restocked_cost_minor)],
                &[("acct-cogs", restocked_cost_minor)],
                "sales_return_cogs",
                &ret_id,
                &format!("Restock inventory cost reversal for {ret_number}"),
                &session.user_id,
            )?;
        }

        if let Some(ref cs_id) = active_cash_session_id {
            if refund_method == "CASH" {
                tx.execute(
                    "UPDATE cash_sessions SET expected_cash_minor = expected_cash_minor - ?1 WHERE id = ?2",
                    rusqlite::params![total_refund_minor, cs_id],
                )?;
            }
        }

        record_audit(
            tx,
            Some(&session.user_id),
            &session.username,
            "SALES_RETURN_CREATE",
            "pos",
            Some("sales_return"),
            Some(&ret_id),
            &format!(
                "Processed return {ret_number} on {orig_inv_no} (refund {total_refund_minor} minor via {refund_method})"
            ),
            Some(&json!({
                "returnNumber": ret_number,
                "originalSaleId": input.original_sale_id,
                "totalRefundMinor": total_refund_minor,
            })),
        )?;

        Ok(())
    })?;

    list_sales_returns(ctx, Some(&input.original_sale_id))?
        .into_iter()
        .find(|r| r.id == ret_id)
        .ok_or_else(|| CoreError::NotFound("Sales return not found".to_string()))
}

// ---------------------------------------------------------------------------
// Receipts (58mm, 80mm, A4) & Reprinting
// ---------------------------------------------------------------------------

pub fn get_sale_receipt(
    ctx: &AppContext,
    sale_id: &str,
    format_override: Option<&str>,
) -> CoreResult<ReceiptPayloadDto> {
    let sale = get_sale_detail(ctx, sale_id)?;
    let conn = ctx.db.lock_conn()?;
    let (
        pharmacy_name,
        pharmacy_phone,
        pharmacy_address,
        pharmacy_license,
        currency_symbol,
        default_format,
        footer_text,
    ): (
        String,
        Option<String>,
        Option<String>,
        Option<String>,
        String,
        String,
        String,
    ) = conn
        .query_row(
            "SELECT p.name, p.phone, p.address, p.license_no,
                    s.currency_symbol, s.receipt_format, s.receipt_footer
             FROM pharmacies p
             JOIN pharmacy_settings s ON s.pharmacy_id = p.id
             LIMIT 1",
            [],
            |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get(5)?,
                    r.get(6)?,
                ))
            },
        )
        .unwrap_or_else(|_| {
            (
                "PharmaDesk Pharmacy".to_string(),
                None,
                None,
                None,
                "Rs.".to_string(),
                "80mm".to_string(),
                "Thank you for choosing our pharmacy.".to_string(),
            )
        });

    let format = match format_override
        .map(str::trim)
        .filter(|s| matches!(*s, "58mm" | "80mm" | "A4"))
    {
        Some(f) => f.to_string(),
        None => default_format,
    };

    let items: Vec<ReceiptLineDto> = sale
        .items
        .iter()
        .map(|i| ReceiptLineDto {
            medicine_name: i.medicine_name.clone(),
            batch_number: i.batch_number.clone(),
            expiry_date: i.expiry_date.clone(),
            quantity: i.quantity,
            unit_price_minor: i.unit_price_minor,
            discount_minor: i.discount_minor,
            line_total_minor: i.line_total_minor,
        })
        .collect();

    let width = if format == "58mm" { 32 } else { 46 };
    let thermal_text = render_thermal_text(
        width,
        &pharmacy_name,
        pharmacy_phone.as_deref(),
        pharmacy_address.as_deref(),
        &currency_symbol,
        &sale,
        &items,
        &footer_text,
    );

    Ok(ReceiptPayloadDto {
        format,
        pharmacy_name,
        pharmacy_phone,
        pharmacy_address,
        pharmacy_license,
        currency_symbol,
        invoice_number: sale.invoice_number,
        sale_date: sale.sale_date,
        completed_at: sale.completed_at.unwrap_or(sale.created_at),
        cashier_name: sale.cashier_name,
        customer_name: sale.customer_name,
        subtotal_minor: sale.subtotal_minor,
        discount_minor: sale.discount_minor,
        tax_minor: sale.tax_minor,
        total_minor: sale.total_minor,
        paid_minor: sale.paid_minor,
        change_minor: sale.change_minor,
        balance_due_minor: sale.balance_due_minor,
        footer_text,
        items,
        payments: sale.payments,
        thermal_text,
    })
}

pub fn reprint_sale_receipt(
    ctx: &AppContext,
    sale_id: &str,
    format_override: Option<&str>,
) -> CoreResult<ReceiptPayloadDto> {
    let session = ctx.session.require_permission("pos.receipt.reprint")?;
    let payload = get_sale_receipt(ctx, sale_id, format_override)?;
    ctx.db.with_tx(|tx| {
        record_audit(
            tx,
            Some(&session.user_id),
            &session.username,
            "RECEIPT_REPRINT",
            "pos",
            Some("sale"),
            Some(sale_id),
            &format!(
                "Reprinted receipt {} ({})",
                payload.invoice_number, payload.format
            ),
            None,
        )
    })?;
    Ok(payload)
}

#[allow(clippy::too_many_arguments)]
fn render_thermal_text(
    width: usize,
    pharmacy_name: &str,
    phone: Option<&str>,
    address: Option<&str>,
    sym: &str,
    sale: &SaleDto,
    items: &[ReceiptLineDto],
    footer: &str,
) -> String {
    let sep = "-".repeat(width);
    let mut lines = Vec::new();
    lines.push(pharmacy_name.to_string());
    if let Some(addr) = address {
        lines.push(addr.to_string());
    }
    if let Some(ph) = phone {
        lines.push(format!("Tel: {ph}"));
    }
    lines.push(sep.clone());
    lines.push(format!("Receipt: {}", sale.invoice_number));
    lines.push(format!("Date:    {}", sale.sale_date));
    lines.push(format!("Cashier: {}", sale.cashier_name));
    lines.push(format!("Cust:    {}", sale.customer_name));
    lines.push(sep.clone());
    for item in items {
        lines.push(format!(
            "{} x{}  {}",
            item.medicine_name,
            item.quantity,
            fmt_minor(item.line_total_minor, sym)
        ));
        lines.push(format!(
            "  Lot {} Exp {} @ {}",
            item.batch_number,
            item.expiry_date,
            fmt_minor(item.unit_price_minor, sym)
        ));
    }
    lines.push(sep.clone());
    lines.push(format!("Subtotal: {}", fmt_minor(sale.subtotal_minor, sym)));
    if sale.discount_minor > 0 {
        lines.push(format!("Discount:-{}", fmt_minor(sale.discount_minor, sym)));
    }
    if sale.tax_minor > 0 {
        lines.push(format!("Tax:      {}", fmt_minor(sale.tax_minor, sym)));
    }
    lines.push(format!("TOTAL:    {}", fmt_minor(sale.total_minor, sym)));
    for p in &sale.payments {
        lines.push(format!(
            "Pay {}: {}",
            p.payment_method,
            fmt_minor(p.amount_minor, sym)
        ));
    }
    if sale.change_minor > 0 {
        lines.push(format!("Change:   {}", fmt_minor(sale.change_minor, sym)));
    }
    if sale.balance_due_minor > 0 {
        lines.push(format!("Due:      {}", fmt_minor(sale.balance_due_minor, sym)));
    }
    lines.push(sep);
    lines.push(footer.to_string());
    lines.join("\n")
}

fn fmt_minor(minor: i64, sym: &str) -> String {
    let neg = minor < 0;
    let abs = minor.unsigned_abs();
    format!("{}{} {}.{:02}", if neg { "-" } else { "" }, sym, abs / 100, abs % 100)
}

fn clean_opt(value: Option<&str>) -> Option<String> {
    value
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned)
}
