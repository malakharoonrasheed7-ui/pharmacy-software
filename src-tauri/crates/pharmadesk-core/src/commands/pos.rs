use chrono::{NaiveDate, Utc};
use rusqlite::OptionalExtension;
use serde::{Deserialize, Serialize};
use serde_json::json;
use uuid::Uuid;

use crate::audit::record_audit;
use crate::commands::inventory::{apply_batch_delta_tx, record_stock_movement};
use crate::domain::inventory::{classify_expiry_state, select_fefo_batches, BatchCandidate, ExpiryState};
use crate::domain::money::{apply_bps_half_up, multiply_qty_minor};
use crate::error::{CoreError, CoreResult};
use crate::AppContext;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PosBatchOptionDto {
    pub batch_id: String,
    pub batch_number: String,
    pub expiry_date: String,
    pub expiry_state: ExpiryState,
    pub days_to_expiry: i64,
    pub available_qty: i64,
    pub purchase_cost_minor: i64,
    pub selling_price_minor: i64,
    pub is_fefo_recommended: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PosSearchMedicineDto {
    pub medicine_id: String,
    pub sku: String,
    pub name: String,
    pub brand_name: Option<String>,
    pub generic_name: Option<String>,
    pub manufacturer_name: Option<String>,
    pub strength: Option<String>,
    pub dosage_form: Option<String>,
    pub barcode: Option<String>,
    pub rack_location: Option<String>,
    pub tax_rate_bps: i64,
    pub prescription_type: String,
    pub pack_size: i64,
    pub strips_per_box: i64,
    pub tablets_per_strip: i64,
    pub default_selling_price_minor: i64,
    pub total_available_qty: i64,
    pub eligible_batches: Vec<PosBatchOptionDto>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PosCustomerDto {
    pub id: String,
    pub code: String,
    pub name: String,
    pub phone: Option<String>,
    pub credit_limit_minor: i64,
    pub current_balance_minor: i64,
    pub is_walk_in: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CashRegisterDto {
    pub id: String,
    pub branch_id: String,
    pub name: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CashSessionDto {
    pub id: String,
    pub register_id: String,
    pub register_name: String,
    pub opened_by_username: String,
    pub closed_by_username: Option<String>,
    pub opened_at: String,
    pub closed_at: Option<String>,
    pub opening_cash_minor: i64,
    pub cash_sales_minor: i64,
    pub cash_refunds_minor: i64,
    pub expected_cash_minor: i64,
    pub counted_cash_minor: Option<i64>,
    pub variance_minor: Option<i64>,
    pub status: String,
    pub notes: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CheckoutItemInput {
    pub medicine_id: String,
    pub batch_id: String,
    pub quantity: i64,
    pub discount_minor: Option<i64>,
    pub discount_bps: Option<i64>,
    pub prescription_item_id: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CheckoutPaymentInput {
    pub payment_method: String, // CASH | CARD | BANK | CREDIT | OTHER
    pub amount_minor: i64,
    pub reference_no: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CheckoutSaleInput {
    pub idempotency_key: String,
    pub branch_id: Option<String>,
    pub customer_id: Option<String>,
    pub prescription_id: Option<String>,
    pub cash_session_id: Option<String>,
    pub held_sale_id: Option<String>,
    pub invoice_discount_minor: Option<i64>,
    pub invoice_discount_bps: Option<i64>,
    pub notes: Option<String>,
    pub items: Vec<CheckoutItemInput>,
    pub payments: Vec<CheckoutPaymentInput>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SaleItemDto {
    pub id: String,
    pub medicine_id: String,
    pub medicine_name: String,
    pub sku: Option<String>,
    pub barcode: Option<String>,
    pub batch_id: String,
    pub batch_number: String,
    pub expiry_date: String,
    pub quantity: i64,
    pub returned_qty: i64,
    pub returnable_qty: i64,
    pub original_unit_price_minor: i64,
    pub unit_price_minor: i64,
    pub unit_cost_minor: i64,
    pub discount_minor: i64,
    pub tax_rate_bps: i64,
    pub tax_minor: i64,
    pub line_total_minor: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SalePaymentDto {
    pub id: String,
    pub payment_method: String,
    pub amount_minor: i64,
    pub reference_no: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SaleDto {
    pub id: String,
    pub invoice_number: String,
    pub branch_id: String,
    pub customer_id: Option<String>,
    pub customer_name: String,
    pub cash_session_id: Option<String>,
    pub cashier_id: String,
    pub cashier_name: String,
    pub status: String,
    pub sale_date: String,
    pub subtotal_minor: i64,
    pub discount_minor: i64,
    pub invoice_discount_minor: i64,
    pub tax_minor: i64,
    pub total_minor: i64,
    pub paid_minor: i64,
    pub change_minor: i64,
    pub balance_due_minor: i64,
    pub total_cost_minor: i64,
    pub notes: Option<String>,
    pub created_at: String,
    pub completed_at: Option<String>,
    pub items: Vec<SaleItemDto>,
    pub payments: Vec<SalePaymentDto>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HoldSaleInput {
    pub hold_reference: String,
    pub customer_id: Option<String>,
    pub invoice_discount_minor: Option<i64>,
    pub notes: Option<String>,
    pub items: Vec<CheckoutItemInput>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HeldSaleDto {
    pub id: String,
    pub hold_number: String,
    pub hold_reference: String,
    pub customer_id: Option<String>,
    pub customer_name: String,
    pub cashier_username: String,
    pub invoice_discount_minor: i64,
    pub notes: Option<String>,
    pub status: String,
    pub items: Vec<CheckoutItemInput>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResumedCartItemDto {
    pub medicine_id: String,
    pub medicine_name: String,
    pub batch_id: String,
    pub batch_number: String,
    pub expiry_date: String,
    pub requested_qty: i64,
    pub available_qty: i64,
    pub current_unit_price_minor: i64,
    pub tax_rate_bps: i64,
    pub discount_minor: i64,
    pub stock_ok: bool,
    pub warning: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResumedHeldSaleDto {
    pub held_sale: HeldSaleDto,
    pub validated_items: Vec<ResumedCartItemDto>,
}

pub fn business_today_and_warning(conn: &rusqlite::Connection) -> (NaiveDate, i64) {
    let row: Option<(String, i64)> = conn
        .query_row(
            "SELECT timezone, expiry_warning_days FROM pharmacy_settings LIMIT 1",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()
        .unwrap_or(None);
    let (tz, warning_days) = row.unwrap_or(("Asia/Karachi".to_string(), 90));
    let today = if tz == "Asia/Karachi" {
        (Utc::now() + chrono::Duration::hours(5)).date_naive()
    } else {
        Utc::now().date_naive()
    };
    (today, warning_days)
}

pub fn append_customer_ledger_tx(
    tx: &rusqlite::Connection,
    customer_id: &str,
    entry_date: &str,
    entry_type: &str,
    debit_minor: i64,
    credit_minor: i64,
    reference_type: &str,
    reference_id: &str,
    notes: Option<&str>,
    user_id: &str,
) -> CoreResult<i64> {
    let prev: i64 = tx
        .query_row(
            "SELECT balance_after_minor FROM customer_ledger
             WHERE customer_id = ?1
             ORDER BY created_at DESC, rowid DESC LIMIT 1",
            rusqlite::params![customer_id],
            |r| r.get(0),
        )
        .optional()?
        .unwrap_or_else(|| {
            tx.query_row(
                "SELECT opening_balance_minor FROM customers WHERE id = ?1",
                rusqlite::params![customer_id],
                |r| r.get(0),
            )
            .unwrap_or(0)
        });

    let next_balance = prev
        .checked_add(debit_minor)
        .and_then(|v| v.checked_sub(credit_minor))
        .ok_or_else(|| CoreError::Validation("Customer ledger balance overflow".to_string()))?;

    tx.execute(
        "INSERT INTO customer_ledger (
            id, customer_id, entry_date, entry_type, debit_minor, credit_minor,
            balance_after_minor, reference_type, reference_id, notes, created_by, created_at
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
        rusqlite::params![
            Uuid::new_v4().to_string(),
            customer_id,
            entry_date,
            entry_type,
            debit_minor,
            credit_minor,
            next_balance,
            reference_type,
            reference_id,
            notes,
            user_id,
            Utc::now().to_rfc3339(),
        ],
    )?;

    Ok(next_balance)
}

pub fn post_balanced_entries_tx(
    tx: &rusqlite::Connection,
    txn_number: &str,
    txn_date: &str,
    debits: &[(&str, i64)],
    credits: &[(&str, i64)],
    reference_type: &str,
    reference_id: &str,
    description: &str,
    user_id: &str,
) -> CoreResult<()> {
    let debit_sum: i64 = debits.iter().map(|(_, a)| *a).sum();
    let credit_sum: i64 = credits.iter().map(|(_, a)| *a).sum();
    if debit_sum != credit_sum {
        return Err(CoreError::Internal(format!(
            "Unbalanced accounting entry ({debit_sum} debit != {credit_sum} credit)"
        )));
    }
    let now = Utc::now().to_rfc3339();
    for (acct, amt) in debits {
        if *amt <= 0 {
            continue;
        }
        tx.execute(
            "INSERT INTO financial_transactions (
                id, txn_number, txn_date, account_id, entry_type, amount_minor,
                reference_type, reference_id, description, created_by, created_at
             ) VALUES (?1, ?2, ?3, ?4, 'DEBIT', ?5, ?6, ?7, ?8, ?9, ?10)",
            rusqlite::params![
                Uuid::new_v4().to_string(),
                txn_number,
                txn_date,
                acct,
                amt,
                reference_type,
                reference_id,
                description,
                user_id,
                now,
            ],
        )?;
    }
    for (acct, amt) in credits {
        if *amt <= 0 {
            continue;
        }
        tx.execute(
            "INSERT INTO financial_transactions (
                id, txn_number, txn_date, account_id, entry_type, amount_minor,
                reference_type, reference_id, description, created_by, created_at
             ) VALUES (?1, ?2, ?3, ?4, 'CREDIT', ?5, ?6, ?7, ?8, ?9, ?10)",
            rusqlite::params![
                Uuid::new_v4().to_string(),
                txn_number,
                txn_date,
                acct,
                amt,
                reference_type,
                reference_id,
                description,
                user_id,
                now,
            ],
        )?;
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// POS Medicine Search & Barcode Lookup
// ---------------------------------------------------------------------------

pub fn search_pos_medicines(
    ctx: &AppContext,
    query: &str,
    branch_id: Option<&str>,
) -> CoreResult<Vec<PosSearchMedicineDto>> {
    let session = ctx.session.require_permission("pos.sale.create")?;
    let target_branch = branch_id.unwrap_or(&session.branch_id);
    let trimmed = query.trim();
    let like = if trimmed.is_empty() {
        None
    } else {
        Some(format!("%{}%", trimmed.to_lowercase()))
    };
    let exact_low = trimmed.to_lowercase();

    let conn = ctx.db.lock_conn()?;
    let (today, warning_days) = business_today_and_warning(&conn);

    let mut stmt = conn.prepare(
        "SELECT m.id, m.sku, m.name, m.brand_name, g.name, mfr.name,
                m.strength, m.dosage_form, m.barcode, COALESCE(tr.rate_bps, 0),
                m.prescription_type, m.default_selling_price_minor, m.pack_size,
                m.strips_per_box, m.tablets_per_strip, m.rack_location
         FROM medicines m
         LEFT JOIN generic_medicines g ON g.id = m.generic_id
         LEFT JOIN manufacturers mfr ON mfr.id = m.manufacturer_id
         LEFT JOIN tax_rates tr ON tr.id = m.tax_rate_id
         WHERE m.is_active = 1
           AND (?1 IS NULL OR (
                lower(COALESCE(m.barcode, '')) = ?2
                OR lower(m.sku) = ?2
                OR EXISTS (
                    SELECT 1 FROM medicine_barcodes mbc
                    WHERE mbc.medicine_id = m.id AND lower(mbc.barcode) = ?2
                )
                OR lower(m.name) LIKE ?1
                OR lower(COALESCE(m.brand_name, '')) LIKE ?1
                OR lower(COALESCE(g.name, '')) LIKE ?1
                OR lower(COALESCE(mfr.name, '')) LIKE ?1
                OR lower(COALESCE(m.barcode, '')) LIKE ?1
                OR lower(m.sku) LIKE ?1
           ))
         ORDER BY
            CASE
                WHEN lower(COALESCE(m.barcode, '')) = ?2 THEN 0
                WHEN lower(m.sku) = ?2 THEN 1
                WHEN lower(m.name) LIKE (?2 || '%') THEN 2
                ELSE 3
            END,
            m.name COLLATE NOCASE ASC
         LIMIT 40",
    )?;

    let med_rows = stmt
        .query_map(rusqlite::params![like, exact_low], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, Option<String>>(3)?,
                r.get::<_, Option<String>>(4)?,
                r.get::<_, Option<String>>(5)?,
                r.get::<_, Option<String>>(6)?,
                r.get::<_, Option<String>>(7)?,
                r.get::<_, Option<String>>(8)?,
                r.get::<_, i64>(9)?,
                r.get::<_, String>(10)?,
                r.get::<_, i64>(11)?,
                r.get::<_, i64>(12)?,
                r.get::<_, i64>(13)?,
                r.get::<_, i64>(14)?,
                r.get::<_, Option<String>>(15)?,
            ))
        })?
        .collect::<Result<Vec<_>, _>>()?;

    let mut batch_stmt = conn.prepare(
        "SELECT mb.id, mb.batch_number, mb.expiry_date, mb.created_at, mb.status,
                (bi.quantity_on_hand - bi.reserved_quantity) AS avail_qty,
                mb.purchase_cost_minor, mb.selling_price_minor
         FROM medicine_batches mb
         JOIN batch_inventory bi ON bi.batch_id = mb.id
         WHERE mb.medicine_id = ?1 AND bi.branch_id = ?2",
    )?;

    let mut results = Vec::with_capacity(med_rows.len());
    for (
        medicine_id,
        sku,
        name,
        brand_name,
        generic_name,
        manufacturer_name,
        strength,
        dosage_form,
        barcode,
        tax_rate_bps,
        prescription_type,
        default_selling_price_minor,
        pack_size,
        strips_per_box,
        tablets_per_strip,
        rack_location,
    ) in med_rows
    {
        let raw_batches = batch_stmt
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

        let fefo = select_fefo_batches(&raw_batches, today);
        let total_available_qty: i64 = fefo.iter().map(|b| b.available_qty).sum();
        let eligible_batches: Vec<PosBatchOptionDto> = fefo
            .into_iter()
            .enumerate()
            .map(|(idx, b)| {
                let state = classify_expiry_state(
                    &b.status,
                    &b.expiry_date,
                    b.available_qty,
                    today,
                    warning_days,
                );
                let days = NaiveDate::parse_from_str(&b.expiry_date, "%Y-%m-%d")
                    .map(|d| (d - today).num_days())
                    .unwrap_or(0);
                PosBatchOptionDto {
                    batch_id: b.batch_id,
                    batch_number: b.batch_number,
                    expiry_date: b.expiry_date,
                    expiry_state: state,
                    days_to_expiry: days,
                    available_qty: b.available_qty,
                    purchase_cost_minor: b.purchase_cost_minor,
                    selling_price_minor: b.selling_price_minor,
                    is_fefo_recommended: idx == 0,
                }
            })
            .collect();

        results.push(PosSearchMedicineDto {
            medicine_id,
            sku,
            name,
            brand_name,
            generic_name,
            manufacturer_name,
            strength,
            dosage_form,
            barcode,
            rack_location,
            tax_rate_bps,
            prescription_type,
            pack_size,
            strips_per_box,
            tablets_per_strip,
            default_selling_price_minor,
            total_available_qty,
            eligible_batches,
        });
    }

    Ok(results)
}

pub fn lookup_pos_barcode(
    ctx: &AppContext,
    barcode: &str,
    branch_id: Option<&str>,
) -> CoreResult<PosSearchMedicineDto> {
    let raw = barcode.trim();
    if raw.is_empty() {
        return Err(CoreError::Validation("Barcode cannot be empty".to_string()));
    }
    // Extract 14-digit GTIN if user scanned a full GS1 DataMatrix (e.g. 010896400139934621... or (01)08964001399346...)
    let stripped = raw.trim_start_matches("]d2").trim_start_matches("]C1");
    let clean = if stripped.starts_with("(01)") && stripped.len() >= 18 {
        &stripped[4..18]
    } else if stripped.starts_with("01")
        && stripped.len() >= 16
        && stripped[2..16].chars().all(|c| c.is_ascii_digit())
    {
        &stripped[2..16]
    } else {
        raw
    };

    let clean_trimmed_zero = clean.trim_start_matches('0');
    let query = if clean_trimmed_zero.is_empty() {
        clean
    } else {
        clean_trimmed_zero
    };
    let matches = search_pos_medicines(ctx, query, branch_id)?;
    let exact = matches.into_iter().find(|m| {
        m.barcode
            .as_deref()
            .map(|b| {
                b.eq_ignore_ascii_case(clean)
                    || (!clean_trimmed_zero.is_empty()
                        && b.trim_start_matches('0')
                            .eq_ignore_ascii_case(clean_trimmed_zero))
            })
            .unwrap_or(false)
            || m.sku.eq_ignore_ascii_case(clean)
    });
    exact.ok_or_else(|| CoreError::NotFound(format!("No active medicine found for barcode '{clean}'")))
}

// ---------------------------------------------------------------------------
// POS Customers & Cash Registers / Sessions
// ---------------------------------------------------------------------------

pub fn list_pos_customers(ctx: &AppContext) -> CoreResult<Vec<PosCustomerDto>> {
    ctx.session.require_permission("pos.sale.create")?;
    let conn = ctx.db.lock_conn()?;
    let mut stmt = conn.prepare(
        "SELECT c.id, c.code, c.name, c.phone, c.credit_limit_minor,
                COALESCE((
                    SELECT cl.balance_after_minor FROM customer_ledger cl
                    WHERE cl.customer_id = c.id
                    ORDER BY cl.created_at DESC, cl.rowid DESC LIMIT 1
                ), c.opening_balance_minor) AS bal,
                c.is_walk_in
         FROM customers c
         WHERE c.is_active = 1
         ORDER BY c.is_walk_in DESC, c.name COLLATE NOCASE ASC",
    )?;
    let rows = stmt
        .query_map([], |r| {
            Ok(PosCustomerDto {
                id: r.get(0)?,
                code: r.get(1)?,
                name: r.get(2)?,
                phone: r.get(3)?,
                credit_limit_minor: r.get(4)?,
                current_balance_minor: r.get(5)?,
                is_walk_in: r.get::<_, i64>(6)? == 1,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}

pub fn create_quick_customer(
    ctx: &AppContext,
    name: &str,
    phone: Option<&str>,
    credit_limit_minor: i64,
) -> CoreResult<PosCustomerDto> {
    let session = ctx.session.require_permission("customer.manage")?;
    let clean_name = name.trim();
    if clean_name.len() < 2 {
        return Err(CoreError::Validation(
            "Customer name must be at least 2 characters".to_string(),
        ));
    }
    if credit_limit_minor < 0 {
        return Err(CoreError::Validation(
            "Credit limit cannot be negative".to_string(),
        ));
    }
    let id = Uuid::new_v4().to_string();
    let code = format!("CUST-{}", &id[..6].to_uppercase());
    let now = Utc::now().to_rfc3339();
    ctx.db.with_tx(|tx| {
        tx.execute(
            "INSERT INTO customers (
                id, code, name, phone, credit_limit_minor, opening_balance_minor,
                is_walk_in, is_active, created_at, updated_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, 0, 0, 1, ?6, ?6)",
            rusqlite::params![
                id,
                code,
                clean_name,
                clean_opt(phone),
                credit_limit_minor,
                now
            ],
        )?;
        record_audit(
            tx,
            Some(&session.user_id),
            &session.username,
            "CUSTOMER_CREATE",
            "customers",
            Some("customer"),
            Some(&id),
            &format!("Created customer '{clean_name}' ({code})"),
            None,
        )?;
        Ok(())
    })?;

    list_pos_customers(ctx)?
        .into_iter()
        .find(|c| c.id == id)
        .ok_or_else(|| CoreError::NotFound("Customer not found".to_string()))
}

pub fn list_cash_registers(ctx: &AppContext) -> CoreResult<Vec<CashRegisterDto>> {
    let session = ctx.session.require_permission("pos.cash_session.view")?;
    let conn = ctx.db.lock_conn()?;
    let mut stmt = conn.prepare(
        "SELECT id, branch_id, name FROM cash_registers WHERE branch_id = ?1 AND is_active = 1 ORDER BY name ASC",
    )?;
    let rows = stmt
        .query_map(rusqlite::params![session.branch_id], |r| {
            Ok(CashRegisterDto {
                id: r.get(0)?,
                branch_id: r.get(1)?,
                name: r.get(2)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}

fn compute_cash_session_totals_tx(
    conn: &rusqlite::Connection,
    session_id: &str,
    opening_cash_minor: i64,
) -> CoreResult<(i64, i64, i64)> {
    let cash_tendered: i64 = conn.query_row(
        "SELECT COALESCE(SUM(sp.amount_minor), 0)
         FROM sale_payments sp
         JOIN sales s ON s.id = sp.sale_id
         WHERE s.cash_session_id = ?1
           AND s.status IN ('COMPLETED', 'PARTIAL_RETURN', 'RETURNED')
           AND sp.payment_method = 'CASH'
           AND sp.status = 'POSTED'",
        rusqlite::params![session_id],
        |r| r.get(0),
    )?;
    let change_given: i64 = conn.query_row(
        "SELECT COALESCE(SUM(s.change_minor), 0)
         FROM sales s
         WHERE s.cash_session_id = ?1
           AND s.status IN ('COMPLETED', 'PARTIAL_RETURN', 'RETURNED')",
        rusqlite::params![session_id],
        |r| r.get(0),
    )?;
    let cash_sales_only = cash_tendered - change_given;
    let cash_ar_collections: i64 = conn.query_row(
        "SELECT COALESCE(SUM(amount_minor), 0)
         FROM customer_payments
         WHERE cash_session_id = ?1
           AND payment_method = 'CASH'
           AND status = 'POSTED'",
        rusqlite::params![session_id],
        |r| r.get(0),
    )?;
    let cash_sales_minor = cash_sales_only + cash_ar_collections;
    let cash_returns_minor: i64 = conn.query_row(
        "SELECT COALESCE(SUM(sr.total_refund_minor), 0)
         FROM sales_returns sr
         WHERE sr.cash_session_id = ?1
           AND sr.refund_method = 'CASH'
           AND sr.status = 'POSTED'",
        rusqlite::params![session_id],
        |r| r.get(0),
    )?;
    let cash_expenses_minor: i64 = conn.query_row(
        "SELECT COALESCE(SUM(amount_minor), 0)
         FROM expenses
         WHERE cash_session_id = ?1
           AND payment_method = 'CASH'
           AND status != 'REVERSED'",
        rusqlite::params![session_id],
        |r| r.get(0),
    )?;
    let cash_refunds_minor = cash_returns_minor + cash_expenses_minor;
    let expected = opening_cash_minor + cash_sales_minor - cash_refunds_minor;
    Ok((cash_sales_minor, cash_refunds_minor, expected))
}

pub fn list_cash_sessions(ctx: &AppContext) -> CoreResult<Vec<CashSessionDto>> {
    let session = ctx.session.require_permission("pos.cash_session.view")?;
    let conn = ctx.db.lock_conn()?;
    let mut stmt = conn.prepare(
        "SELECT cs.id, cs.register_id, cr.name, uo.username, uc.username,
                cs.opened_at, cs.closed_at, cs.opening_cash_minor,
                cs.expected_cash_minor, cs.counted_cash_minor, cs.variance_minor,
                cs.status, cs.notes
         FROM cash_sessions cs
         JOIN cash_registers cr ON cr.id = cs.register_id
         JOIN users uo ON uo.id = cs.opened_by
         LEFT JOIN users uc ON uc.id = cs.closed_by
         WHERE cr.branch_id = ?1
         ORDER BY cs.opened_at DESC
         LIMIT 50",
    )?;
    let raw = stmt
        .query_map(rusqlite::params![session.branch_id], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, Option<String>>(4)?,
                r.get::<_, String>(5)?,
                r.get::<_, Option<String>>(6)?,
                r.get::<_, i64>(7)?,
                r.get::<_, i64>(8)?,
                r.get::<_, Option<i64>>(9)?,
                r.get::<_, Option<i64>>(10)?,
                r.get::<_, String>(11)?,
                r.get::<_, Option<String>>(12)?,
            ))
        })?
        .collect::<Result<Vec<_>, _>>()?;

    let mut out = Vec::with_capacity(raw.len());
    for (
        id,
        register_id,
        register_name,
        opened_by_username,
        closed_by_username,
        opened_at,
        closed_at,
        opening_cash_minor,
        _stored_expected,
        counted_cash_minor,
        variance_minor,
        status,
        notes,
    ) in raw
    {
        let (cash_sales_minor, cash_refunds_minor, expected_cash_minor) =
            compute_cash_session_totals_tx(&conn, &id, opening_cash_minor)?;
        out.push(CashSessionDto {
            id,
            register_id,
            register_name,
            opened_by_username,
            closed_by_username,
            opened_at,
            closed_at,
            opening_cash_minor,
            cash_sales_minor,
            cash_refunds_minor,
            expected_cash_minor,
            counted_cash_minor,
            variance_minor,
            status,
            notes,
        });
    }
    Ok(out)
}

pub fn get_active_cash_session(ctx: &AppContext) -> CoreResult<Option<CashSessionDto>> {
    let sessions = list_cash_sessions(ctx)?;
    Ok(sessions.into_iter().find(|s| s.status == "OPEN"))
}

pub fn open_cash_session(
    ctx: &AppContext,
    register_id: Option<&str>,
    opening_cash_minor: i64,
    notes: Option<&str>,
) -> CoreResult<CashSessionDto> {
    let session = ctx.session.require_permission("pos.cash_session.open")?;
    if opening_cash_minor < 0 {
        return Err(CoreError::Validation(
            "Opening cash cannot be negative".to_string(),
        ));
    }
    let now = Utc::now().to_rfc3339();
    let cs_id = Uuid::new_v4().to_string();

    ctx.db.with_tx(|tx| {
        let reg_id = match clean_opt(register_id) {
            Some(id) => id,
            None => tx
                .query_row(
                    "SELECT id FROM cash_registers WHERE branch_id = ?1 AND is_active = 1 LIMIT 1",
                    rusqlite::params![session.branch_id],
                    |r| r.get(0),
                )
                .optional()?
                .ok_or_else(|| CoreError::NotFound("No active cash register found".to_string()))?,
        };

        let existing_open: i64 = tx.query_row(
            "SELECT COUNT(*) FROM cash_sessions WHERE register_id = ?1 AND status = 'OPEN'",
            rusqlite::params![reg_id],
            |r| r.get(0),
        )?;
        if existing_open > 0 {
            return Err(CoreError::Conflict(
                "A cash session is already OPEN for this register".to_string(),
            ));
        }

        tx.execute(
            "INSERT INTO cash_sessions (
                id, register_id, opened_by, opened_at, opening_cash_minor,
                expected_cash_minor, status, notes
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?5, 'OPEN', ?6)",
            rusqlite::params![
                cs_id,
                reg_id,
                session.user_id,
                now,
                opening_cash_minor,
                clean_opt(notes),
            ],
        )?;

        record_audit(
            tx,
            Some(&session.user_id),
            &session.username,
            "CASH_SESSION_OPEN",
            "pos",
            Some("cash_session"),
            Some(&cs_id),
            &format!("Opened cash session with {} minor", opening_cash_minor),
            None,
        )?;
        Ok(())
    })?;

    list_cash_sessions(ctx)?
        .into_iter()
        .find(|s| s.id == cs_id)
        .ok_or_else(|| CoreError::NotFound("Cash session not found".to_string()))
}

pub fn close_cash_session(
    ctx: &AppContext,
    session_id: &str,
    counted_cash_minor: i64,
    notes: Option<&str>,
) -> CoreResult<CashSessionDto> {
    let session = ctx.session.require_permission("pos.cash_session.close")?;
    if counted_cash_minor < 0 {
        return Err(CoreError::Validation(
            "Counted closing cash cannot be negative".to_string(),
        ));
    }
    let now = Utc::now().to_rfc3339();

    ctx.db.with_tx(|tx| {
        let (opening_cash_minor, status): (i64, String) = tx
            .query_row(
                "SELECT opening_cash_minor, status FROM cash_sessions WHERE id = ?1",
                rusqlite::params![session_id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?
            .ok_or_else(|| CoreError::NotFound("Cash session not found".to_string()))?;

        if status != "OPEN" {
            return Err(CoreError::Conflict("Cash session is already closed".to_string()));
        }

        let (_, _, expected) = compute_cash_session_totals_tx(tx, session_id, opening_cash_minor)?;
        let variance = counted_cash_minor - expected;

        tx.execute(
            "UPDATE cash_sessions
             SET closed_by = ?1, closed_at = ?2, expected_cash_minor = ?3,
                 counted_cash_minor = ?4, variance_minor = ?5, status = 'CLOSED',
                 notes = COALESCE(?6, notes)
             WHERE id = ?7",
            rusqlite::params![
                session.user_id,
                now,
                expected,
                counted_cash_minor,
                variance,
                clean_opt(notes),
                session_id,
            ],
        )?;

        record_audit(
            tx,
            Some(&session.user_id),
            &session.username,
            "CASH_SESSION_CLOSE",
            "pos",
            Some("cash_session"),
            Some(session_id),
            &format!(
                "Closed cash session (expected {}, counted {}, variance {})",
                expected, counted_cash_minor, variance
            ),
            Some(&json!({
                "expectedCashMinor": expected,
                "countedCashMinor": counted_cash_minor,
                "varianceMinor": variance,
            })),
        )?;
        Ok(())
    })?;

    list_cash_sessions(ctx)?
        .into_iter()
        .find(|s| s.id == session_id)
        .ok_or_else(|| CoreError::NotFound("Cash session not found".to_string()))
}

// ---------------------------------------------------------------------------
// Held & Resumed Sales
// ---------------------------------------------------------------------------

pub fn hold_sale(ctx: &AppContext, input: HoldSaleInput) -> CoreResult<HeldSaleDto> {
    let session = ctx.session.require_permission("pos.sale.hold")?;
    let hold_ref = input.hold_reference.trim();
    if hold_ref.len() < 2 {
        return Err(CoreError::Validation(
            "Hold reference (at least 2 characters) is required".to_string(),
        ));
    }
    if input.items.is_empty() {
        return Err(CoreError::Validation(
            "Cannot hold an empty cart".to_string(),
        ));
    }
    let items_json = serde_json::to_string(&input.items)
        .map_err(|e| CoreError::Internal(format!("Failed to serialize held items: {e}")))?;
    let now = Utc::now().to_rfc3339();
    let held_id = Uuid::new_v4().to_string();
    let hold_number = format!("HOLD-{}", &held_id[..6].to_uppercase());

    ctx.db.with_tx(|tx| {
        tx.execute(
            "INSERT INTO held_sales (
                id, hold_number, hold_reference, branch_id, customer_id, cashier_id,
                items_json, invoice_discount_minor, notes, status, created_at, updated_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, 'HELD', ?10, ?10)",
            rusqlite::params![
                held_id,
                hold_number,
                hold_ref,
                session.branch_id,
                clean_opt(input.customer_id.as_deref()),
                session.user_id,
                items_json,
                input.invoice_discount_minor.unwrap_or(0).max(0),
                clean_opt(input.notes.as_deref()),
                now,
            ],
        )?;

        record_audit(
            tx,
            Some(&session.user_id),
            &session.username,
            "SALE_HOLD",
            "pos",
            Some("held_sale"),
            Some(&held_id),
            &format!("Held cart {} ({})", hold_number, hold_ref),
            None,
        )?;
        Ok(())
    })?;

    list_held_sales(ctx)?
        .into_iter()
        .find(|h| h.id == held_id)
        .ok_or_else(|| CoreError::NotFound("Held sale not found".to_string()))
}

pub fn list_held_sales(ctx: &AppContext) -> CoreResult<Vec<HeldSaleDto>> {
    let session = ctx.session.require_permission("pos.sale.view")?;
    let conn = ctx.db.lock_conn()?;
    let mut stmt = conn.prepare(
        "SELECT hs.id, hs.hold_number, hs.hold_reference, hs.customer_id,
                COALESCE(c.name, 'Walk-in Customer'), u.username,
                hs.invoice_discount_minor, hs.notes, hs.status, hs.items_json, hs.created_at
         FROM held_sales hs
         LEFT JOIN customers c ON c.id = hs.customer_id
         JOIN users u ON u.id = hs.cashier_id
         WHERE hs.branch_id = ?1 AND hs.status = 'HELD'
         ORDER BY hs.created_at DESC",
    )?;
    let rows = stmt
        .query_map(rusqlite::params![session.branch_id], |r| {
            let json_str: String = r.get(9)?;
            let items: Vec<CheckoutItemInput> =
                serde_json::from_str(&json_str).unwrap_or_default();
            Ok(HeldSaleDto {
                id: r.get(0)?,
                hold_number: r.get(1)?,
                hold_reference: r.get(2)?,
                customer_id: r.get(3)?,
                customer_name: r.get(4)?,
                cashier_username: r.get(5)?,
                invoice_discount_minor: r.get(6)?,
                notes: r.get(7)?,
                status: r.get(8)?,
                items,
                created_at: r.get(10)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}

pub fn resume_held_sale(ctx: &AppContext, held_id: &str) -> CoreResult<ResumedHeldSaleDto> {
    let session = ctx.session.require_permission("pos.sale.hold")?;
    let held = list_held_sales(ctx)?
        .into_iter()
        .find(|h| h.id == held_id)
        .ok_or_else(|| CoreError::Conflict("Held sale is not available (already resumed or cancelled)".to_string()))?;

    let conn = ctx.db.lock_conn()?;
    let (today, _) = business_today_and_warning(&conn);
    let mut validated_items = Vec::with_capacity(held.items.len());

    for item in &held.items {
        let row: Option<(String, String, String, String, i64, i64, i64)> = conn
            .query_row(
                "SELECT m.name, mb.batch_number, mb.expiry_date, mb.status,
                        (bi.quantity_on_hand - bi.reserved_quantity),
                        mb.selling_price_minor, COALESCE(tr.rate_bps, 0)
                 FROM medicine_batches mb
                 JOIN medicines m ON m.id = mb.medicine_id
                 LEFT JOIN tax_rates tr ON tr.id = m.tax_rate_id
                 JOIN batch_inventory bi ON bi.batch_id = mb.id
                 WHERE mb.id = ?1 AND bi.branch_id = ?2",
                rusqlite::params![item.batch_id, session.branch_id],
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
            .optional()?;

        match row {
            Some((med_name, batch_num, exp_str, status, avail, price, tax_bps)) => {
                let expired = NaiveDate::parse_from_str(&exp_str, "%Y-%m-%d")
                    .map(|d| d < today)
                    .unwrap_or(true);
                let mut warning = None;
                let mut stock_ok = true;
                if status != "ACTIVE" || expired {
                    stock_ok = false;
                    warning = Some(format!("Batch {batch_num} is no longer sellable ({status})"));
                } else if avail < item.quantity {
                    stock_ok = false;
                    warning = Some(format!("Only {avail} unit(s) remain in batch {batch_num}"));
                }
                validated_items.push(ResumedCartItemDto {
                    medicine_id: item.medicine_id.clone(),
                    medicine_name: med_name,
                    batch_id: item.batch_id.clone(),
                    batch_number: batch_num,
                    expiry_date: exp_str,
                    requested_qty: item.quantity,
                    available_qty: avail.max(0),
                    current_unit_price_minor: price,
                    tax_rate_bps: tax_bps,
                    discount_minor: item.discount_minor.unwrap_or(0),
                    stock_ok,
                    warning,
                });
            }
            None => {
                validated_items.push(ResumedCartItemDto {
                    medicine_id: item.medicine_id.clone(),
                    medicine_name: "Unknown Medicine".to_string(),
                    batch_id: item.batch_id.clone(),
                    batch_number: "—".to_string(),
                    expiry_date: "—".to_string(),
                    requested_qty: item.quantity,
                    available_qty: 0,
                    current_unit_price_minor: 0,
                    tax_rate_bps: 0,
                    discount_minor: 0,
                    stock_ok: false,
                    warning: Some("Batch no longer exists in branch".to_string()),
                });
            }
        }
    }

    drop(conn);

    ctx.db.with_tx(|tx| {
        record_audit(
            tx,
            Some(&session.user_id),
            &session.username,
            "SALE_RESUME",
            "pos",
            Some("held_sale"),
            Some(&held.id),
            &format!("Resumed held cart {} ({})", held.hold_number, held.hold_reference),
            None,
        )
    })?;

    Ok(ResumedHeldSaleDto {
        held_sale: held,
        validated_items,
    })
}

pub fn cancel_held_sale(ctx: &AppContext, held_id: &str, reason: &str) -> CoreResult<()> {
    let session = ctx.session.require_permission("pos.sale.hold")?;
    let clean_reason = reason.trim();
    if clean_reason.len() < 2 {
        return Err(CoreError::Validation(
            "Reason is required to cancel a held sale".to_string(),
        ));
    }
    let now = Utc::now().to_rfc3339();
    ctx.db.with_tx(|tx| {
        let (hold_no, status): (String, String) = tx
            .query_row(
                "SELECT hold_number, status FROM held_sales WHERE id = ?1",
                rusqlite::params![held_id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?
            .ok_or_else(|| CoreError::NotFound("Held sale not found".to_string()))?;
        if status != "HELD" {
            return Err(CoreError::Conflict(format!(
                "Held sale {hold_no} is already {status}"
            )));
        }
        tx.execute(
            "UPDATE held_sales SET status = 'CANCELLED', cancelled_by = ?1, cancelled_at = ?2, updated_at = ?2 WHERE id = ?3",
            rusqlite::params![session.user_id, now, held_id],
        )?;
        record_audit(
            tx,
            Some(&session.user_id),
            &session.username,
            "SALE_HOLD_CANCEL",
            "pos",
            Some("held_sale"),
            Some(held_id),
            &format!("Cancelled held sale {hold_no}: {clean_reason}"),
            None,
        )?;
        Ok(())
    })
}

// ---------------------------------------------------------------------------
// Atomic POS Checkout
// ---------------------------------------------------------------------------

pub fn checkout_sale(ctx: &AppContext, input: CheckoutSaleInput) -> CoreResult<SaleDto> {
    let session = ctx.session.require_permission("pos.sale.create")?;
    if input.idempotency_key.trim().is_empty() {
        return Err(CoreError::Validation(
            "Idempotency key is required".to_string(),
        ));
    }
    if input.items.is_empty() {
        return Err(CoreError::Validation("Cart cannot be empty".to_string()));
    }
    if input.payments.is_empty() {
        return Err(CoreError::Validation(
            "At least one payment allocation is required".to_string(),
        ));
    }

    let branch_id = input.branch_id.unwrap_or_else(|| session.branch_id.clone());
    let customer_id = clean_opt(input.customer_id.as_deref())
        .unwrap_or_else(|| "cust-walk-in".to_string());
    let has_discount_perm = session.permissions.contains("pos.discount.apply")
        || session.permissions.contains("pos.sale.discount");

    let has_any_line_discount = input
        .items
        .iter()
        .any(|i| i.discount_minor.unwrap_or(0) > 0 || i.discount_bps.unwrap_or(0) > 0);
    let has_inv_discount = input.invoice_discount_minor.unwrap_or(0) > 0
        || input.invoice_discount_bps.unwrap_or(0) > 0;
    if (has_any_line_discount || has_inv_discount) && !has_discount_perm {
        return Err(CoreError::PermissionDenied(
            "pos.discount.apply".to_string(),
        ));
    }

    // Validate payments structure
    let mut cash_tendered = 0_i64;
    let mut card_amt = 0_i64;
    let mut bank_amt = 0_i64;
    let mut other_amt = 0_i64;
    let mut credit_amt = 0_i64;
    let mut normalized_payments = Vec::with_capacity(input.payments.len());

    for p in &input.payments {
        if p.amount_minor <= 0 {
            return Err(CoreError::Validation(
                "Payment line amount must be positive".to_string(),
            ));
        }
        let method = p.payment_method.trim().to_uppercase();
        match method.as_str() {
            "CASH" => cash_tendered += p.amount_minor,
            "CARD" => card_amt += p.amount_minor,
            "BANK" => bank_amt += p.amount_minor,
            "OTHER" => other_amt += p.amount_minor,
            "CREDIT" => credit_amt += p.amount_minor,
            _ => {
                return Err(CoreError::Validation(format!(
                    "Unsupported payment method '{method}'"
                )));
            }
        }
        normalized_payments.push((method, p.amount_minor, clean_opt(p.reference_no.as_deref())));
    }

    let prescription_id = clean_opt(input.prescription_id.as_deref());
    let has_rx_items = input.items.iter().any(|i| i.prescription_item_id.is_some());
    if prescription_id.is_some() || has_rx_items {
        ctx.session
            .require_any_permission(&["prescription.dispense", "prescription.manage"])?;
    }

    if credit_amt > 0 {
        ctx.session.require_permission("pos.credit.authorize")?;
        if customer_id == "cust-walk-in" {
            return Err(CoreError::Validation(
                "Credit sales require a named registered customer (Walk-in cannot buy on credit)".to_string(),
            ));
        }
    }

    let now = Utc::now().to_rfc3339();
    let sale_id = Uuid::new_v4().to_string();

    ctx.db.with_tx(|tx| {
        // 1. Idempotency check
        let dup_sale: i64 = tx.query_row(
            "SELECT COUNT(*) FROM sales WHERE idempotency_key = ?1",
            rusqlite::params![input.idempotency_key.trim()],
            |r| r.get(0),
        )?;
        if dup_sale > 0 {
            return Err(CoreError::Conflict(
                "Duplicate sale checkout blocked".to_string(),
            ));
        }

        let (today, _) = business_today_and_warning(tx);
        let sale_date = today.format("%Y-%m-%d").to_string();

        // 2. Invoice prefix
        let prefix: String = tx
            .query_row(
                "SELECT invoice_prefix FROM pharmacy_settings LIMIT 1",
                [],
                |r| r.get(0),
            )
            .unwrap_or_else(|_| "INV".to_string());
        let invoice_number = format!("{}-{}", prefix, &sale_id[..8].to_uppercase());

        // 3. Validate held_sale_id if resuming
        if let Some(ref held_id) = input.held_sale_id {
            let held_status: Option<String> = tx
                .query_row(
                    "SELECT status FROM held_sales WHERE id = ?1",
                    rusqlite::params![held_id],
                    |r| r.get(0),
                )
                .optional()?;
            match held_status.as_deref() {
                Some("HELD") => {}
                Some(st) => {
                    return Err(CoreError::Conflict(format!(
                        "Held sale cannot be checked out (status: {st})"
                    )));
                }
                None => return Err(CoreError::NotFound("Held sale not found".to_string())),
            }
        }

        // 4. Validate cash session if cash payment is used or session provided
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
                if cash_tendered > 0 && open_id.is_none() {
                    return Err(CoreError::Validation(
                        "Open a cash register session before accepting cash payments".to_string(),
                    ));
                }
                open_id
            }
        };

        // 5. Validate customer & credit limit
        let (customer_name, credit_limit_minor, opening_bal_minor, cust_active): (String, i64, i64, i64) = tx
            .query_row(
                "SELECT name, credit_limit_minor, opening_balance_minor, is_active FROM customers WHERE id = ?1",
                rusqlite::params![customer_id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
            )
            .optional()?
            .ok_or_else(|| CoreError::NotFound("Customer not found".to_string()))?;
        if cust_active != 1 {
            return Err(CoreError::Validation("Customer is inactive".to_string()));
        }
        if credit_amt > 0 {
            let current_bal: i64 = tx
                .query_row(
                    "SELECT balance_after_minor FROM customer_ledger
                     WHERE customer_id = ?1 ORDER BY created_at DESC, rowid DESC LIMIT 1",
                    rusqlite::params![customer_id],
                    |r| r.get(0),
                )
                .optional()?
                .unwrap_or(opening_bal_minor);
            if current_bal + credit_amt > credit_limit_minor {
                return Err(CoreError::Validation(format!(
                    "Credit limit exceeded for '{}': limit {}, current balance {}, requested credit {}",
                    customer_name, credit_limit_minor, current_bal, credit_amt
                )));
            }
        }

        // 5b. Validate prescription if linked
        if let Some(ref rx_id) = prescription_id {
            let (rx_cust, rx_status): (Option<String>, String) = tx
                .query_row(
                    "SELECT customer_id, status FROM prescriptions WHERE id = ?1",
                    rusqlite::params![rx_id],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .optional()?
                .ok_or_else(|| CoreError::NotFound("Linked prescription not found".to_string()))?;
            if rx_status == "CANCELLED" {
                return Err(CoreError::Conflict(
                    "Cancelled prescription cannot be dispensed".to_string(),
                ));
            }
            if let Some(ref expected_cust) = rx_cust {
                if customer_id != "cust-walk-in" && expected_cust != &customer_id {
                    return Err(CoreError::Validation(
                        "Prescription belongs to a different customer".to_string(),
                    ));
                }
            }
        }

        // 6. Validate and process items atomically
        let mut subtotal_minor = 0_i64;
        let mut item_discount_total = 0_i64;
        let mut net_after_item_discounts = 0_i64;
        let mut total_cost_minor = 0_i64;

        struct PreparedLine {
            medicine_id: String,
            medicine_name: String,
            sku: String,
            barcode: Option<String>,
            batch_id: String,
            batch_number: String,
            expiry_date: String,
            quantity: i64,
            unit_price_minor: i64,
            unit_cost_minor: i64,
            discount_minor: i64,
            tax_rate_bps: i64,
            net_line_minor: i64,
            prescription_item_id: Option<String>,
        }
        let mut prepared = Vec::with_capacity(input.items.len());

        for item in &input.items {
            if item.quantity <= 0 {
                return Err(CoreError::Validation(
                    "Item quantity must be greater than zero".to_string(),
                ));
            }
            let (
                med_id,
                med_name,
                sku,
                barcode,
                med_active,
                tax_bps,
                batch_med_id,
                batch_number,
                expiry_date,
                batch_status,
                unit_cost_minor,
                unit_price_minor,
            ): (
                String,
                String,
                String,
                Option<String>,
                i64,
                i64,
                String,
                String,
                String,
                String,
                i64,
                i64,
            ) = tx
                .query_row(
                    "SELECT m.id, m.name, m.sku, m.barcode, m.is_active, COALESCE(tr.rate_bps, 0),
                            mb.medicine_id, mb.batch_number, mb.expiry_date, mb.status,
                            mb.purchase_cost_minor, mb.selling_price_minor
                     FROM medicine_batches mb
                     JOIN medicines m ON m.id = mb.medicine_id
                     LEFT JOIN tax_rates tr ON tr.id = m.tax_rate_id
                     WHERE mb.id = ?1",
                    rusqlite::params![item.batch_id],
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
                            r.get(10)?,
                            r.get(11)?,
                        ))
                    },
                )
                .optional()?
                .ok_or_else(|| CoreError::NotFound("Selected batch not found".to_string()))?;

            if batch_med_id != item.medicine_id || med_id != item.medicine_id {
                return Err(CoreError::Validation(
                    "Batch does not belong to selected medicine".to_string(),
                ));
            }
            if med_active != 1 {
                return Err(CoreError::Validation(format!(
                    "Medicine '{med_name}' is inactive"
                )));
            }
            if batch_status != "ACTIVE" {
                return Err(CoreError::Validation(format!(
                    "Batch '{batch_number}' for '{med_name}' cannot be sold (status: {batch_status})"
                )));
            }
            let exp_date = NaiveDate::parse_from_str(&expiry_date, "%Y-%m-%d")
                .map_err(|_| CoreError::Validation("Invalid batch expiry date".to_string()))?;
            if exp_date < today {
                return Err(CoreError::Validation(format!(
                    "Expired batch '{batch_number}' ({expiry_date}) cannot be sold"
                )));
            }

            let line_gross = multiply_qty_minor(unit_price_minor, item.quantity)?;
            let line_disc = if let Some(fixed) = item.discount_minor {
                if fixed < 0 {
                    return Err(CoreError::Validation(
                        "Line discount cannot be negative".to_string(),
                    ));
                }
                fixed
            } else if let Some(bps) = item.discount_bps {
                apply_bps_half_up(line_gross, bps)?
            } else {
                0
            };
            if line_disc > line_gross {
                return Err(CoreError::Validation(format!(
                    "Discount exceeds line subtotal for '{med_name}'"
                )));
            }
            let net_line = line_gross - line_disc;
            let line_cost = multiply_qty_minor(unit_cost_minor, item.quantity)?;

            // Deduct batch stock atomically (prevents concurrent overselling!)
            let (prev_qty, next_qty) =
                apply_batch_delta_tx(tx, &item.batch_id, &branch_id, -item.quantity, false)?;
            record_stock_movement(
                tx,
                &branch_id,
                &med_id,
                &item.batch_id,
                "SALE",
                -item.quantity,
                prev_qty,
                next_qty,
                unit_cost_minor,
                "sale",
                &sale_id,
                &format!("POS sale {invoice_number} (batch {batch_number})"),
                &session.user_id,
            )?;

            subtotal_minor += line_gross;
            item_discount_total += line_disc;
            net_after_item_discounts += net_line;
            total_cost_minor += line_cost;

            prepared.push(PreparedLine {
                medicine_id: med_id,
                medicine_name: med_name,
                sku,
                barcode,
                batch_id: item.batch_id.clone(),
                batch_number,
                expiry_date,
                quantity: item.quantity,
                unit_price_minor,
                unit_cost_minor,
                discount_minor: line_disc,
                tax_rate_bps: tax_bps,
                net_line_minor: net_line,
                prescription_item_id: clean_opt(item.prescription_item_id.as_deref()),
            });
        }

        // 7. Invoice-level discount & exact proportional tax
        let inv_disc = if let Some(fixed) = input.invoice_discount_minor {
            if fixed < 0 {
                return Err(CoreError::Validation(
                    "Invoice discount cannot be negative".to_string(),
                ));
            }
            fixed
        } else if let Some(bps) = input.invoice_discount_bps {
            apply_bps_half_up(net_after_item_discounts, bps)?
        } else {
            0
        };
        if inv_disc > net_after_item_discounts {
            return Err(CoreError::Validation(
                "Invoice discount cannot exceed net subtotal".to_string(),
            ));
        }

        // Allocate invoice discount proportionally across lines so line_total sums reconcile exactly
        let mut tax_total = 0_i64;
        let mut distributed_inv_disc = 0_i64;
        let line_count = prepared.len();
        let mut final_lines = Vec::with_capacity(line_count);

        for (idx, line) in prepared.into_iter().enumerate() {
            let line_inv_disc = if inv_disc == 0 || net_after_item_discounts == 0 {
                0
            } else if idx + 1 == line_count {
                inv_disc - distributed_inv_disc
            } else {
                let share = ((inv_disc as i128 * line.net_line_minor as i128)
                    + (net_after_item_discounts as i128 / 2))
                    / net_after_item_discounts as i128;
                let s = i64::try_from(share).unwrap_or(0);
                distributed_inv_disc += s;
                s
            };
            let taxable = (line.net_line_minor - line_inv_disc).max(0);
            let tax_minor = apply_bps_half_up(taxable, line.tax_rate_bps)?;
            let line_total_minor = taxable + tax_minor;
            tax_total += tax_minor;
            final_lines.push((line, tax_minor, line_total_minor));
        }

        let total_discount = item_discount_total + inv_disc;
        let total_minor = (subtotal_minor - total_discount) + tax_total;

        // 8. Reconcile payments
        let non_cash_total = card_amt + bank_amt + other_amt + credit_amt;
        if non_cash_total > total_minor {
            return Err(CoreError::Validation(
                "Non-cash/credit payments cannot exceed total invoice amount".to_string(),
            ));
        }
        let total_tendered = cash_tendered + non_cash_total;
        if total_tendered < total_minor {
            return Err(CoreError::Validation(format!(
                "Insufficient payment: total is {}, paid/allocated is {}",
                total_minor, total_tendered
            )));
        }
        let change_minor = total_tendered - total_minor;
        if change_minor > cash_tendered {
            return Err(CoreError::Validation(
                "Change due cannot exceed cash tendered".to_string(),
            ));
        }
        let net_cash_kept = cash_tendered - change_minor;
        let paid_minor = total_minor - credit_amt;
        let balance_due_minor = credit_amt;

        // 9. Insert sale + item snapshots + payments
        tx.execute(
            "INSERT INTO sales (
                id, invoice_number, idempotency_key, branch_id, customer_id, prescription_id,
                cash_session_id, cashier_id, status, sale_date, subtotal_minor,
                discount_minor, invoice_discount_minor, tax_minor, total_minor,
                paid_minor, change_minor, balance_due_minor, total_cost_minor,
                customer_name_snapshot, cashier_name_snapshot, notes, created_at, completed_at
             ) VALUES (
                ?1, ?2, ?3, ?4, ?5, ?6,
                ?7, ?8, 'COMPLETED', ?9, ?10,
                ?11, ?12, ?13, ?14,
                ?15, ?16, ?17, ?18,
                ?19, ?20, ?21, ?22, ?22
             )",
            rusqlite::params![
                sale_id,
                invoice_number,
                input.idempotency_key.trim(),
                branch_id,
                customer_id,
                prescription_id,
                active_cash_session_id,
                session.user_id,
                sale_date,
                subtotal_minor,
                total_discount,
                inv_disc,
                tax_total,
                total_minor,
                paid_minor,
                change_minor,
                balance_due_minor,
                total_cost_minor,
                customer_name,
                session.full_name,
                clean_opt(input.notes.as_deref()),
                now,
            ],
        )?;

        for (line, tax_minor, line_total_minor) in final_lines {
            let sale_item_id = Uuid::new_v4().to_string();
            tx.execute(
                "INSERT INTO sale_items (
                    id, sale_id, medicine_id, batch_id, quantity,
                    unit_price_minor, original_unit_price_minor, unit_cost_minor,
                    discount_minor, tax_rate_bps, tax_minor, line_total_minor, returned_qty,
                    medicine_name_snapshot, sku_snapshot, barcode_snapshot,
                    batch_number_snapshot, expiry_date_snapshot
                 ) VALUES (
                    ?1, ?2, ?3, ?4, ?5,
                    ?6, ?6, ?7,
                    ?8, ?9, ?10, ?11, 0,
                    ?12, ?13, ?14, ?15, ?16
                 )",
                rusqlite::params![
                    sale_item_id,
                    sale_id,
                    line.medicine_id,
                    line.batch_id,
                    line.quantity,
                    line.unit_price_minor,
                    line.unit_cost_minor,
                    line.discount_minor,
                    line.tax_rate_bps,
                    tax_minor,
                    line_total_minor,
                    line.medicine_name,
                    line.sku,
                    line.barcode,
                    line.batch_number,
                    line.expiry_date,
                ],
            )?;

            if let Some(ref rx_item_id) = line.prescription_item_id {
                let rx_id = prescription_id.as_deref().ok_or_else(|| {
                    CoreError::Validation(
                        "prescriptionId is required when dispensing prescription items".to_string(),
                    )
                })?;
                let (pi_rx_id, pi_med_id, prescribed_qty, dispensed_qty): (String, String, i64, i64) = tx
                    .query_row(
                        "SELECT prescription_id, medicine_id, prescribed_qty, dispensed_qty
                         FROM prescription_items WHERE id = ?1",
                        rusqlite::params![rx_item_id],
                        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
                    )
                    .optional()?
                    .ok_or_else(|| CoreError::NotFound("Prescription item not found".to_string()))?;
                if pi_rx_id != rx_id {
                    return Err(CoreError::Validation(
                        "Prescription item does not belong to linked prescription".to_string(),
                    ));
                }
                if pi_med_id != line.medicine_id {
                    return Err(CoreError::Validation(
                        "Dispensed medicine does not match prescription item".to_string(),
                    ));
                }
                if dispensed_qty + line.quantity > prescribed_qty {
                    return Err(CoreError::Validation(format!(
                        "Cannot dispense {} unit(s): prescribed {}, already dispensed {}",
                        line.quantity, prescribed_qty, dispensed_qty
                    )));
                }
                tx.execute(
                    "UPDATE prescription_items SET dispensed_qty = dispensed_qty + ?1 WHERE id = ?2",
                    rusqlite::params![line.quantity, rx_item_id],
                )?;
                tx.execute(
                    "INSERT INTO prescription_dispensings (
                        id, prescription_id, prescription_item_id, sale_id, sale_item_id,
                        batch_id, quantity, dispensed_by, dispensed_at
                     ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                    rusqlite::params![
                        Uuid::new_v4().to_string(),
                        rx_id,
                        rx_item_id,
                        sale_id,
                        sale_item_id,
                        line.batch_id,
                        line.quantity,
                        session.user_id,
                        now,
                    ],
                )?;
            }
        }

        if let Some(ref rx_id) = prescription_id {
            let (total_rx_items, fully_dispensed_items): (i64, i64) = tx.query_row(
                "SELECT COUNT(*),
                        COALESCE(SUM(CASE WHEN dispensed_qty >= prescribed_qty THEN 1 ELSE 0 END), 0)
                 FROM prescription_items WHERE prescription_id = ?1",
                rusqlite::params![rx_id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )?;
            let next_rx_status = if total_rx_items > 0 && total_rx_items == fully_dispensed_items {
                "DISPENSED"
            } else {
                "PARTIAL"
            };
            tx.execute(
                "UPDATE prescriptions SET status = ?1, updated_at = ?2 WHERE id = ?3",
                rusqlite::params![next_rx_status, now, rx_id],
            )?;
        }

        for (method, amt, ref_no) in normalized_payments {
            tx.execute(
                "INSERT INTO sale_payments (
                    id, sale_id, payment_method, amount_minor, reference_no, received_by, status, created_at
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, 'POSTED', ?7)",
                rusqlite::params![
                    Uuid::new_v4().to_string(),
                    sale_id,
                    method,
                    amt,
                    ref_no,
                    session.user_id,
                    now,
                ],
            )?;
        }

        // 10. Customer ledger if credit used
        let prescription_id = clean_opt(input.prescription_id.as_deref());
    let has_rx_items = input.items.iter().any(|i| i.prescription_item_id.is_some());
    if prescription_id.is_some() || has_rx_items {
        ctx.session
            .require_any_permission(&["prescription.dispense", "prescription.manage"])?;
    }

    if credit_amt > 0 {
            append_customer_ledger_tx(
                tx,
                &customer_id,
                &sale_date,
                "SALE_CREDIT",
                credit_amt,
                0,
                "sale",
                &sale_id,
                Some(&format!("Credit sale {invoice_number}")),
                &session.user_id,
            )?;
        }

        // 11. Balanced financial entries
        let net_sales_rev = total_minor - tax_total;
        let bank_group = card_amt + bank_amt + other_amt;
        post_balanced_entries_tx(
            tx,
            &invoice_number,
            &sale_date,
            &[
                ("acct-cash", net_cash_kept),
                ("acct-bank", bank_group),
                ("acct-ar", credit_amt),
            ],
            &[("acct-sales", net_sales_rev), ("acct-tax-pay", tax_total)],
            "sale",
            &sale_id,
            &format!("POS sale {invoice_number}"),
            &session.user_id,
        )?;
        if total_cost_minor > 0 {
            post_balanced_entries_tx(
                tx,
                &format!("COGS-{invoice_number}"),
                &sale_date,
                &[("acct-cogs", total_cost_minor)],
                &[("acct-inv", total_cost_minor)],
                "sale_cogs",
                &sale_id,
                &format!("COGS for {invoice_number}"),
                &session.user_id,
            )?;
        }

        // 12. Mark held sale resumed if applicable
        if let Some(ref held_id) = input.held_sale_id {
            tx.execute(
                "UPDATE held_sales SET status = 'RESUMED', resumed_sale_id = ?1, updated_at = ?2 WHERE id = ?3",
                rusqlite::params![sale_id, now, held_id],
            )?;
        }

        // 13. Update cash session expected total
        if let Some(ref cs_id) = active_cash_session_id {
            let opening: i64 = tx.query_row(
                "SELECT opening_cash_minor FROM cash_sessions WHERE id = ?1",
                rusqlite::params![cs_id],
                |r| r.get(0),
            )?;
            let (_, _, expected) = compute_cash_session_totals_tx(tx, cs_id, opening)?;
            tx.execute(
                "UPDATE cash_sessions SET expected_cash_minor = ?1 WHERE id = ?2",
                rusqlite::params![expected, cs_id],
            )?;
        }

        // 14. Audit logs
        record_audit(
            tx,
            Some(&session.user_id),
            &session.username,
            "SALE_COMPLETE",
            "pos",
            Some("sale"),
            Some(&sale_id),
            &format!(
                "Completed POS sale {invoice_number} (total {total_minor} minor, credit {credit_amt})"
            ),
            Some(&json!({
                "invoiceNumber": invoice_number,
                "totalMinor": total_minor,
                "discountMinor": total_discount,
                "creditMinor": credit_amt,
                "totalCostMinor": total_cost_minor,
            })),
        )?;

        Ok(())
    })?;

    crate::commands::sales_returns::get_sale_detail(ctx, &sale_id)
}

fn clean_opt(value: Option<&str>) -> Option<String> {
    value
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned)
}
