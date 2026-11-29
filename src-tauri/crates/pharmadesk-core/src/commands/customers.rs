use chrono::Utc;
use rusqlite::OptionalExtension;
use serde::{Deserialize, Serialize};
use serde_json::json;
use uuid::Uuid;

use crate::audit::record_audit;
use crate::commands::pos::{append_customer_ledger_tx, business_today_and_warning, post_balanced_entries_tx};
use crate::error::{CoreError, CoreResult};
use crate::AppContext;

fn clean_opt(s: Option<&str>) -> Option<String> {
    s.map(str::trim)
        .filter(|v| !v.is_empty())
        .map(str::to_string)
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomerDto {
    pub id: String,
    pub code: String,
    pub name: String,
    pub phone: Option<String>,
    pub email: Option<String>,
    pub address: Option<String>,
    pub cnic_or_id: Option<String>,
    pub customer_type: String,
    pub credit_limit_minor: i64,
    pub opening_balance_minor: i64,
    pub outstanding_balance_minor: i64,
    pub available_credit_minor: i64,
    pub total_sales_minor: i64,
    pub total_paid_minor: i64,
    pub total_returned_minor: i64,
    pub sale_count: i64,
    pub notes: Option<String>,
    pub is_walk_in: bool,
    pub is_active: bool,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomerFilter {
    pub search: Option<String>,
    pub is_active: Option<bool>,
    pub has_balance: Option<bool>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpsertCustomerInput {
    pub id: Option<String>,
    pub code: Option<String>,
    pub name: String,
    pub phone: Option<String>,
    pub email: Option<String>,
    pub address: Option<String>,
    pub cnic_or_id: Option<String>,
    pub customer_type: Option<String>,
    pub credit_limit_minor: Option<i64>,
    pub opening_balance_minor: Option<i64>,
    pub notes: Option<String>,
    pub is_active: Option<bool>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomerLedgerEntryDto {
    pub id: String,
    pub customer_id: String,
    pub entry_date: String,
    pub entry_type: String,
    pub debit_minor: i64,
    pub credit_minor: i64,
    pub balance_after_minor: i64,
    pub reference_type: String,
    pub reference_id: String,
    pub description: Option<String>,
    pub notes: Option<String>,
    pub reversal_of_id: Option<String>,
    pub created_by_username: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomerLedgerReconciliationDto {
    pub customer_id: String,
    pub ledger_net_balance_minor: i64,
    pub latest_entry_balance_minor: i64,
    pub unpaid_sales_balance_minor: i64,
    pub reconciles: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomerPaymentAllocationDto {
    pub id: String,
    pub sale_id: String,
    pub invoice_number: String,
    pub amount_minor: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomerPaymentDto {
    pub id: String,
    pub payment_no: String,
    pub customer_id: String,
    pub customer_name: String,
    pub payment_date: String,
    pub payment_method: String,
    pub amount_minor: i64,
    pub allocated_minor: i64,
    pub unallocated_minor: i64,
    pub reference_no: Option<String>,
    pub notes: Option<String>,
    pub status: String,
    pub reversal_of_id: Option<String>,
    pub reversal_reason: Option<String>,
    pub created_by_username: String,
    pub created_at: String,
    pub allocations: Vec<CustomerPaymentAllocationDto>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomerSaleSummaryDto {
    pub id: String,
    pub invoice_number: String,
    pub sale_date: String,
    pub status: String,
    pub total_minor: i64,
    pub paid_minor: i64,
    pub balance_due_minor: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomerReturnSummaryDto {
    pub id: String,
    pub return_number: String,
    pub original_invoice_number: String,
    pub return_date: String,
    pub refund_method: String,
    pub total_refund_minor: i64,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomerPrescriptionSummaryDto {
    pub id: String,
    pub prescription_no: String,
    pub prescription_date: String,
    pub expiry_date: Option<String>,
    pub prescriber_name: String,
    pub status: String,
    pub item_count: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomerDetailDto {
    pub customer: CustomerDto,
    pub sales: Vec<CustomerSaleSummaryDto>,
    pub returns: Vec<CustomerReturnSummaryDto>,
    pub payments: Vec<CustomerPaymentDto>,
    pub prescriptions: Vec<CustomerPrescriptionSummaryDto>,
    pub ledger: Vec<CustomerLedgerEntryDto>,
    pub reconciliation: CustomerLedgerReconciliationDto,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomerPaymentAllocationInput {
    pub sale_id: String,
    pub amount_minor: i64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CollectCustomerPaymentInput {
    pub idempotency_key: String,
    pub customer_id: String,
    pub payment_date: Option<String>,
    pub payment_method: String, // CASH | CARD | BANK | CHEQUE | OTHER
    pub amount_minor: i64,
    pub reference_no: Option<String>,
    pub notes: Option<String>,
    pub auto_allocate: Option<bool>,
    pub allocations: Option<Vec<CustomerPaymentAllocationInput>>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomerLedgerAdjustmentInput {
    pub customer_id: String,
    pub adjustment_type: String, // DEBIT_ADJUSTMENT | CREDIT_ADJUSTMENT
    pub amount_minor: i64,
    pub notes: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomerStatementDto {
    pub customer: CustomerDto,
    pub date_from: Option<String>,
    pub date_to: Option<String>,
    pub opening_balance_minor: i64,
    pub closing_balance_minor: i64,
    pub entries: Vec<CustomerLedgerEntryDto>,
    pub reconciles: bool,
    pub ar_account_balance_minor: i64,
}

fn fetch_customer_by_id(conn: &rusqlite::Connection, id: &str) -> CoreResult<CustomerDto> {
    conn.query_row(
        "SELECT
            c.id, c.code, c.name, c.phone, c.email, c.address, c.cnic_or_id,
            c.customer_type, c.credit_limit_minor, c.opening_balance_minor,
            COALESCE((
                SELECT cl.balance_after_minor FROM customer_ledger cl
                WHERE cl.customer_id = c.id
                ORDER BY cl.created_at DESC, cl.rowid DESC LIMIT 1
            ), c.opening_balance_minor),
            COALESCE((SELECT SUM(s.total_minor) FROM sales s WHERE s.customer_id = c.id AND s.status NOT IN ('HELD', 'VOIDED')), 0),
            COALESCE((SELECT SUM(cp.amount_minor) FROM customer_payments cp WHERE cp.customer_id = c.id AND cp.status = 'POSTED'), 0),
            COALESCE((SELECT SUM(sr.total_refund_minor) FROM sales_returns sr WHERE sr.customer_id = c.id), 0),
            (SELECT COUNT(*) FROM sales s WHERE s.customer_id = c.id AND s.status NOT IN ('HELD', 'VOIDED')),
            c.notes, c.is_walk_in, c.is_active, c.created_at, c.updated_at
         FROM customers c
         WHERE c.id = ?1",
        rusqlite::params![id],
        |r| {
            let credit_limit: i64 = r.get(8)?;
            let outstanding: i64 = r.get(10)?;
            Ok(CustomerDto {
                id: r.get(0)?,
                code: r.get(1)?,
                name: r.get(2)?,
                phone: r.get(3)?,
                email: r.get(4)?,
                address: r.get(5)?,
                cnic_or_id: r.get(6)?,
                customer_type: r.get(7)?,
                credit_limit_minor: credit_limit,
                opening_balance_minor: r.get(9)?,
                outstanding_balance_minor: outstanding,
                available_credit_minor: (credit_limit - outstanding).max(0),
                total_sales_minor: r.get(11)?,
                total_paid_minor: r.get(12)?,
                total_returned_minor: r.get(13)?,
                sale_count: r.get(14)?,
                notes: r.get(15)?,
                is_walk_in: r.get::<_, i64>(16)? == 1,
                is_active: r.get::<_, i64>(17)? == 1,
                created_at: r.get(18)?,
                updated_at: r.get(19)?,
            })
        },
    )
    .optional()?
    .ok_or_else(|| CoreError::NotFound(format!("Customer '{id}' not found")))
}

pub fn list_customers(
    ctx: &AppContext,
    filter: Option<CustomerFilter>,
) -> CoreResult<Vec<CustomerDto>> {
    ctx.session.require_any_permission(&[
        "customer.view",
        "customer.manage",
        "pos.access",
        "pos.sale.create",
    ])?;
    let f = filter.unwrap_or_default();
    let conn = ctx.db.lock_conn()?;
    let mut stmt = conn.prepare(
        "SELECT id FROM customers ORDER BY is_walk_in DESC, name ASC",
    )?;
    let ids = stmt
        .query_map([], |r| r.get::<_, String>(0))?
        .collect::<Result<Vec<_>, _>>()?;

    let search = clean_opt(f.search.as_deref()).map(|s| s.to_lowercase());
    let mut result = Vec::with_capacity(ids.len());
    for id in ids {
        let dto = fetch_customer_by_id(&conn, &id)?;
        if let Some(active) = f.is_active {
            if dto.is_active != active {
                continue;
            }
        }
        if let Some(true) = f.has_balance {
            if dto.outstanding_balance_minor <= 0 {
                continue;
            }
        }
        if let Some(ref q) = search {
            let hay = format!(
                "{} {} {} {} {}",
                dto.code,
                dto.name,
                dto.phone.as_deref().unwrap_or(""),
                dto.cnic_or_id.as_deref().unwrap_or(""),
                dto.email.as_deref().unwrap_or("")
            )
            .to_lowercase();
            if !hay.contains(q) {
                continue;
            }
        }
        result.push(dto);
    }
    Ok(result)
}

pub fn upsert_customer(ctx: &AppContext, input: UpsertCustomerInput) -> CoreResult<CustomerDto> {
    let user = if input.id.is_some() {
        ctx.session
            .require_any_permission(&["customer.update", "customer.manage"])?
    } else {
        ctx.session
            .require_any_permission(&["customer.create", "customer.manage"])?
    };

    let name = input.name.trim().to_string();
    if name.len() < 2 {
        return Err(CoreError::Validation(
            "Customer name must be at least 2 characters.".to_string(),
        ));
    }
    let phone = clean_opt(input.phone.as_deref());
    let email = clean_opt(input.email.as_deref());
    let address = clean_opt(input.address.as_deref());
    let cnic = clean_opt(input.cnic_or_id.as_deref());
    let notes = clean_opt(input.notes.as_deref());
    let customer_type = clean_opt(input.customer_type.as_deref())
        .unwrap_or_else(|| "REGULAR".to_string())
        .to_uppercase();
    let credit_limit = input.credit_limit_minor.unwrap_or(0);
    if credit_limit < 0 {
        return Err(CoreError::Validation(
            "Credit limit cannot be negative.".to_string(),
        ));
    }
    let opening_balance = input.opening_balance_minor.unwrap_or(0);
    if opening_balance < 0 {
        return Err(CoreError::Validation(
            "Opening balance cannot be negative.".to_string(),
        ));
    }

    let is_create = input.id.is_none();
    let target_id = input.id.unwrap_or_else(|| Uuid::new_v4().to_string());
    if target_id == "cust-walk-in" && input.is_active == Some(false) {
        return Err(CoreError::Validation(
            "Default Walk-in Customer cannot be deactivated.".to_string(),
        ));
    }

    let can_credit_auth = user.has_permission("customer.credit.authorize");

    let today = { let conn = ctx.db.lock_conn()?; business_today_and_warning(&conn).0.format("%Y-%m-%d").to_string() };
    let now = Utc::now().to_rfc3339();

    ctx.db.with_tx(|tx| {
        if let Some(ref cnic_val) = cnic {
            let dup_cnic: Option<String> = tx
                .query_row(
                    "SELECT id FROM customers WHERE LOWER(cnic_or_id) = LOWER(?1) AND id != ?2",
                    rusqlite::params![cnic_val, target_id],
                    |r| r.get(0),
                )
                .optional()?;
            if dup_cnic.is_some() {
                return Err(CoreError::Conflict(format!(
                    "A customer with ID/CNIC '{cnic_val}' already exists."
                )));
            }
        }

        // Prevent duplicate (name + phone) while allowing different family members to share a phone
        if let Some(ref ph) = phone {
            let dup_np: Option<String> = tx
                .query_row(
                    "SELECT id FROM customers WHERE LOWER(name) = LOWER(?1) AND phone = ?2 AND id != ?3",
                    rusqlite::params![name, ph, target_id],
                    |r| r.get(0),
                )
                .optional()?;
            if dup_np.is_some() {
                return Err(CoreError::Conflict(format!(
                    "Customer '{name}' with phone '{ph}' already exists."
                )));
            }
        }

        if is_create {
            if credit_limit > 0 && !can_credit_auth {
                return Err(CoreError::PermissionDenied(
                    "Permission 'customer.credit.authorize' is required to set a credit limit."
                        .to_string(),
                ));
            }
            let code = clean_opt(input.code.as_deref()).unwrap_or_else(|| {
                format!("CUST-{}", &target_id[..6].to_uppercase())
            });
            let dup_code: Option<String> = tx
                .query_row(
                    "SELECT id FROM customers WHERE LOWER(code) = LOWER(?1)",
                    rusqlite::params![code],
                    |r| r.get(0),
                )
                .optional()?;
            if dup_code.is_some() {
                return Err(CoreError::Conflict(format!(
                    "Customer code '{code}' already exists."
                )));
            }

            tx.execute(
                "INSERT INTO customers (
                    id, code, name, phone, email, address, cnic_or_id, customer_type,
                    credit_limit_minor, opening_balance_minor, notes, is_walk_in, is_active,
                    created_at, updated_at
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, 0, ?12, ?13, ?14)",
                rusqlite::params![
                    target_id,
                    code,
                    name,
                    phone,
                    email,
                    address,
                    cnic,
                    customer_type,
                    credit_limit,
                    opening_balance,
                    notes,
                    if input.is_active.unwrap_or(true) { 1 } else { 0 },
                    now,
                    now,
                ],
            )?;

            if opening_balance > 0 {
                tx.execute(
                    "INSERT INTO customer_ledger (
                        id, customer_id, entry_date, entry_type, debit_minor, credit_minor,
                        balance_after_minor, reference_type, reference_id, description, notes,
                        created_by, created_at
                     ) VALUES (?1, ?2, ?3, 'ADJUSTMENT', ?4, 0, ?4, 'OPENING_BALANCE', ?2, 'Opening receivable balance', ?5, ?6, ?7)",
                    rusqlite::params![
                        Uuid::new_v4().to_string(),
                        target_id,
                        today,
                        opening_balance,
                        notes,
                        user.user_id,
                        now,
                    ],
                )?;

                post_balanced_entries_tx(
                    tx,
                    &format!("CUST-OPEN-{}", &target_id[..6].to_uppercase()),
                    &today,
                    &[("acct-ar", opening_balance)],
                    &[("acct-equity", opening_balance)],
                    "CUSTOMER_OPENING",
                    &target_id,
                    &format!("Customer opening balance: {name}"),
                    &user.user_id,
                )?;
            }

            record_audit(
                tx,
                Some(&user.user_id),
                &user.username,
                "CUSTOMER_CREATED",
                "customers",
                Some("customer"),
                Some(&target_id),
                &format!("Created customer {code}"),
                Some(&json!({ "creditLimitMinor": credit_limit, "openingBalanceMinor": opening_balance })),
            )?;
        } else {
            let (old_limit, old_active): (i64, i64) = tx
                .query_row(
                    "SELECT credit_limit_minor, is_active FROM customers WHERE id = ?1",
                    rusqlite::params![target_id],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .optional()?
                .ok_or_else(|| CoreError::NotFound("Customer not found".to_string()))?;

            let next_limit = input.credit_limit_minor.unwrap_or(old_limit);
            if next_limit != old_limit && !can_credit_auth {
                return Err(CoreError::PermissionDenied(
                    "Permission 'customer.credit.authorize' is required to modify credit limits."
                        .to_string(),
                ));
            }
            let next_active = input.is_active.unwrap_or(old_active == 1);

            tx.execute(
                "UPDATE customers
                 SET name = ?1, phone = ?2, email = ?3, address = ?4, cnic_or_id = ?5,
                     customer_type = ?6, credit_limit_minor = ?7, notes = ?8, is_active = ?9,
                     updated_at = ?10
                 WHERE id = ?11",
                rusqlite::params![
                    name,
                    phone,
                    email,
                    address,
                    cnic,
                    customer_type,
                    next_limit,
                    notes,
                    if next_active { 1 } else { 0 },
                    now,
                    target_id,
                ],
            )?;

            record_audit(
                tx,
                Some(&user.user_id),
                &user.username,
                if next_limit != old_limit {
                    "CUSTOMER_CREDIT_LIMIT_UPDATED"
                } else {
                    "CUSTOMER_UPDATED"
                },
                "customers",
                Some("customer"),
                Some(&target_id),
                &format!("Updated customer {target_id}"),
                Some(&json!({ "oldLimitMinor": old_limit, "newLimitMinor": next_limit, "isActive": next_active })),
            )?;
        }

        fetch_customer_by_id(tx, &target_id)
    })
}

pub fn set_customer_active(
    ctx: &AppContext,
    customer_id: &str,
    is_active: bool,
) -> CoreResult<CustomerDto> {
    let user = ctx
        .session
        .require_any_permission(&["customer.update", "customer.manage"])?;
    if customer_id == "cust-walk-in" && !is_active {
        return Err(CoreError::Validation(
            "Default Walk-in Customer cannot be deactivated.".to_string(),
        ));
    }
    let now = Utc::now().to_rfc3339();
    ctx.db.with_tx(|tx| {
        let changed = tx.execute(
            "UPDATE customers SET is_active = ?1, updated_at = ?2 WHERE id = ?3",
            rusqlite::params![if is_active { 1 } else { 0 }, now, customer_id],
        )?;
        if changed == 0 {
            return Err(CoreError::NotFound("Customer not found".to_string()));
        }
        record_audit(
            tx,
            Some(&user.user_id),
            &user.username,
            if is_active { "CUSTOMER_ACTIVATED" } else { "CUSTOMER_DEACTIVATED" },
            "customers",
            Some("customer"),
            Some(customer_id),
            &format!("Set customer active={is_active}"),
            None,
        )?;
        fetch_customer_by_id(tx, customer_id)
    })
}

pub fn delete_customer(ctx: &AppContext, customer_id: &str) -> CoreResult<()> {
    let user = ctx
        .session
        .require_any_permission(&["customer.update", "customer.manage"])?;
    if customer_id == "cust-walk-in" {
        return Err(CoreError::Validation(
            "Default Walk-in Customer cannot be deleted.".to_string(),
        ));
    }
    ctx.db.with_tx(|tx| {
        let has_refs: i64 = tx.query_row(
            "SELECT
                (SELECT COUNT(*) FROM sales WHERE customer_id = ?1) +
                (SELECT COUNT(*) FROM customer_payments WHERE customer_id = ?1) +
                (SELECT COUNT(*) FROM prescriptions WHERE customer_id = ?1) +
                (SELECT COUNT(*) FROM customer_ledger WHERE customer_id = ?1)",
            rusqlite::params![customer_id],
            |r| r.get(0),
        )?;
        if has_refs > 0 {
            return Err(CoreError::Conflict(
                "Customer has historical sales, payments, prescriptions, or ledger entries and cannot be deleted; deactivate instead."
                    .to_string(),
            ));
        }
        let deleted = tx.execute(
            "DELETE FROM customers WHERE id = ?1",
            rusqlite::params![customer_id],
        )?;
        if deleted == 0 {
            return Err(CoreError::NotFound("Customer not found".to_string()));
        }
        record_audit(
            tx,
            Some(&user.user_id),
            &user.username,
            "CUSTOMER_DELETED",
            "customers",
            Some("customer"),
            Some(customer_id),
            &format!("Deleted unused customer {customer_id}"),
            None,
        )?;
        Ok(())
    })
}

fn fetch_payment_by_id(conn: &rusqlite::Connection, id: &str) -> CoreResult<CustomerPaymentDto> {
    let mut dto = conn
        .query_row(
            "SELECT cp.id, cp.payment_no, cp.customer_id, c.name, cp.payment_date,
                    cp.payment_method, cp.amount_minor, cp.allocated_minor, cp.unallocated_minor,
                    cp.reference_no, cp.notes, cp.status, cp.reversal_of_id, cp.reversal_reason,
                    u.username, cp.created_at
             FROM customer_payments cp
             JOIN customers c ON c.id = cp.customer_id
             JOIN users u ON u.id = cp.created_by
             WHERE cp.id = ?1",
            rusqlite::params![id],
            |r| {
                Ok(CustomerPaymentDto {
                    id: r.get(0)?,
                    payment_no: r.get(1)?,
                    customer_id: r.get(2)?,
                    customer_name: r.get(3)?,
                    payment_date: r.get(4)?,
                    payment_method: r.get(5)?,
                    amount_minor: r.get(6)?,
                    allocated_minor: r.get(7)?,
                    unallocated_minor: r.get(8)?,
                    reference_no: r.get(9)?,
                    notes: r.get(10)?,
                    status: r.get(11)?,
                    reversal_of_id: r.get(12)?,
                    reversal_reason: r.get(13)?,
                    created_by_username: r.get(14)?,
                    created_at: r.get(15)?,
                    allocations: Vec::new(),
                })
            },
        )
        .optional()?
        .ok_or_else(|| CoreError::NotFound("Customer payment not found".to_string()))?;

    let mut stmt = conn.prepare(
        "SELECT a.id, a.sale_id, s.invoice_number, a.amount_minor
         FROM customer_payment_allocations a
         JOIN sales s ON s.id = a.sale_id
         WHERE a.customer_payment_id = ?1",
    )?;
    dto.allocations = stmt
        .query_map(rusqlite::params![id], |r| {
            Ok(CustomerPaymentAllocationDto {
                id: r.get(0)?,
                sale_id: r.get(1)?,
                invoice_number: r.get(2)?,
                amount_minor: r.get(3)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(dto)
}

fn compute_reconciliation(
    conn: &rusqlite::Connection,
    customer_id: &str,
) -> CoreResult<CustomerLedgerReconciliationDto> {
    let (opening, net_delta, unpaid_sales): (i64, i64, i64) = conn.query_row(
        "SELECT
            COALESCE((SELECT opening_balance_minor FROM customers WHERE id = ?1), 0),
            COALESCE((
                SELECT SUM(debit_minor - credit_minor) FROM customer_ledger
                WHERE customer_id = ?1 AND reference_type != 'OPENING_BALANCE'
            ), 0),
            COALESCE((
                SELECT SUM(balance_due_minor) FROM sales
                WHERE customer_id = ?1 AND status NOT IN ('HELD', 'VOIDED')
            ), 0)",
        rusqlite::params![customer_id],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )?;
    let ledger_net = opening + net_delta;
    let latest: i64 = conn
        .query_row(
            "SELECT balance_after_minor FROM customer_ledger
             WHERE customer_id = ?1 ORDER BY created_at DESC, rowid DESC LIMIT 1",
            rusqlite::params![customer_id],
            |r| r.get(0),
        )
        .optional()?
        .unwrap_or(opening);

    Ok(CustomerLedgerReconciliationDto {
        customer_id: customer_id.to_string(),
        ledger_net_balance_minor: ledger_net,
        latest_entry_balance_minor: latest,
        unpaid_sales_balance_minor: unpaid_sales,
        reconciles: ledger_net == latest,
    })
}

fn fetch_ledger_entries(
    conn: &rusqlite::Connection,
    customer_id: &str,
    date_from: Option<&str>,
    date_to: Option<&str>,
) -> CoreResult<Vec<CustomerLedgerEntryDto>> {
    let mut stmt = conn.prepare(
        "SELECT cl.id, cl.customer_id, cl.entry_date, cl.entry_type, cl.debit_minor,
                cl.credit_minor, cl.balance_after_minor, cl.reference_type, cl.reference_id,
                cl.description, cl.notes, cl.reversal_of_id, u.username, cl.created_at
         FROM customer_ledger cl
         JOIN users u ON u.id = cl.created_by
         WHERE cl.customer_id = ?1
           AND (?2 IS NULL OR cl.entry_date >= ?2)
           AND (?3 IS NULL OR cl.entry_date <= ?3)
         ORDER BY cl.created_at ASC, cl.rowid ASC",
    )?;
    let rows = stmt
        .query_map(rusqlite::params![customer_id, date_from, date_to], |r| {
            Ok(CustomerLedgerEntryDto {
                id: r.get(0)?,
                customer_id: r.get(1)?,
                entry_date: r.get(2)?,
                entry_type: r.get(3)?,
                debit_minor: r.get(4)?,
                credit_minor: r.get(5)?,
                balance_after_minor: r.get(6)?,
                reference_type: r.get(7)?,
                reference_id: r.get(8)?,
                description: r.get(9)?,
                notes: r.get(10)?,
                reversal_of_id: r.get(11)?,
                created_by_username: r.get(12)?,
                created_at: r.get(13)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}

pub fn get_customer_detail(ctx: &AppContext, customer_id: &str) -> CoreResult<CustomerDetailDto> {
    ctx.session
        .require_any_permission(&["customer.view", "customer.manage", "customer.ledger.view"])?;
    let conn = ctx.db.lock_conn()?;
    let customer = fetch_customer_by_id(&conn, customer_id)?;

    let mut s_stmt = conn.prepare(
        "SELECT id, invoice_number, sale_date, status, total_minor, paid_minor, balance_due_minor
         FROM sales
         WHERE customer_id = ?1 AND status != 'HELD'
         ORDER BY created_at DESC LIMIT 200",
    )?;
    let sales = s_stmt
        .query_map(rusqlite::params![customer_id], |r| {
            Ok(CustomerSaleSummaryDto {
                id: r.get(0)?,
                invoice_number: r.get(1)?,
                sale_date: r.get(2)?,
                status: r.get(3)?,
                total_minor: r.get(4)?,
                paid_minor: r.get(5)?,
                balance_due_minor: r.get(6)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;

    let mut r_stmt = conn.prepare(
        "SELECT sr.id, sr.return_number, s.invoice_number, sr.return_date,
                sr.refund_method, sr.total_refund_minor, sr.reason
         FROM sales_returns sr
         JOIN sales s ON s.id = sr.original_sale_id
         WHERE sr.customer_id = ?1
         ORDER BY sr.created_at DESC LIMIT 200",
    )?;
    let returns = r_stmt
        .query_map(rusqlite::params![customer_id], |r| {
            Ok(CustomerReturnSummaryDto {
                id: r.get(0)?,
                return_number: r.get(1)?,
                original_invoice_number: r.get(2)?,
                return_date: r.get(3)?,
                refund_method: r.get(4)?,
                total_refund_minor: r.get(5)?,
                reason: r.get(6)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;

    let mut p_stmt = conn.prepare(
        "SELECT id FROM customer_payments WHERE customer_id = ?1 ORDER BY created_at DESC LIMIT 200",
    )?;
    let pay_ids = p_stmt
        .query_map(rusqlite::params![customer_id], |r| r.get::<_, String>(0))?
        .collect::<Result<Vec<_>, _>>()?;
    let mut payments = Vec::with_capacity(pay_ids.len());
    for pid in pay_ids {
        payments.push(fetch_payment_by_id(&conn, &pid)?);
    }

    let mut rx_stmt = conn.prepare(
        "SELECT p.id, p.prescription_no, p.prescription_date, p.expiry_date,
                p.prescriber_name, p.status,
                (SELECT COUNT(*) FROM prescription_items pi WHERE pi.prescription_id = p.id)
         FROM prescriptions p
         WHERE p.customer_id = ?1
         ORDER BY p.prescription_date DESC, p.created_at DESC LIMIT 200",
    )?;
    let prescriptions = rx_stmt
        .query_map(rusqlite::params![customer_id], |r| {
            Ok(CustomerPrescriptionSummaryDto {
                id: r.get(0)?,
                prescription_no: r.get(1)?,
                prescription_date: r.get(2)?,
                expiry_date: r.get(3)?,
                prescriber_name: r.get(4)?,
                status: r.get(5)?,
                item_count: r.get(6)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;

    let ledger = fetch_ledger_entries(&conn, customer_id, None, None)?;
    let reconciliation = compute_reconciliation(&conn, customer_id)?;

    Ok(CustomerDetailDto {
        customer,
        sales,
        returns,
        payments,
        prescriptions,
        ledger,
        reconciliation,
    })
}

pub fn collect_customer_payment(
    ctx: &AppContext,
    input: CollectCustomerPaymentInput,
) -> CoreResult<CustomerPaymentDto> {
    let user = ctx
        .session
        .require_any_permission(&["customer.payment.create", "customer.manage"])?;

    let idemp = input.idempotency_key.trim().to_string();
    if idemp.is_empty() {
        return Err(CoreError::Validation(
            "idempotencyKey is required for customer payments.".to_string(),
        ));
    }
    if input.amount_minor <= 0 {
        return Err(CoreError::Validation(
            "Payment amount must be greater than zero.".to_string(),
        ));
    }
    let method = input.payment_method.trim().to_uppercase();
    if !matches!(method.as_str(), "CASH" | "CARD" | "BANK" | "CHEQUE" | "OTHER") {
        return Err(CoreError::Validation(format!(
            "Unsupported payment method '{method}'."
        )));
    }
    if input.customer_id == "cust-walk-in" {
        return Err(CoreError::Validation(
            "Cannot collect credit payments for Walk-in Customer.".to_string(),
        ));
    }

    let today = { let conn = ctx.db.lock_conn()?; business_today_and_warning(&conn).0.format("%Y-%m-%d").to_string() };
    let pay_date = clean_opt(input.payment_date.as_deref()).unwrap_or(today);
    let now = Utc::now().to_rfc3339();
    let payment_id = Uuid::new_v4().to_string();
    let payment_no = format!("CPAY-{}", &payment_id[..8].to_uppercase());
    let branch_id = user.branch_id.clone();

    ctx.db.with_tx(|tx| {
        if let Some(existing_id) = tx
            .query_row(
                "SELECT id FROM customer_payments WHERE idempotency_key = ?1",
                rusqlite::params![idemp],
                |r| r.get::<_, String>(0),
            )
            .optional()?
        {
            return fetch_payment_by_id(tx, &existing_id);
        }

        let customer_name: String = tx
            .query_row(
                "SELECT name FROM customers WHERE id = ?1",
                rusqlite::params![input.customer_id],
                |r| r.get(0),
            )
            .optional()?
            .ok_or_else(|| CoreError::NotFound("Customer not found".to_string()))?;

        let open_cash_session_id: Option<String> = if method == "CASH" {
            tx.query_row(
                "SELECT cs.id FROM cash_sessions cs
                 JOIN cash_registers cr ON cr.id = cs.register_id
                 WHERE cr.branch_id = ?1 AND cs.status = 'OPEN'
                 ORDER BY cs.opened_at DESC LIMIT 1",
                rusqlite::params![branch_id],
                |r| r.get(0),
            )
            .optional()?
        } else {
            None
        };

        // Determine allocations
        let mut alloc_targets: Vec<(String, i64)> = Vec::new();
        if let Some(explicit) = input.allocations {
            for al in explicit {
                if al.amount_minor <= 0 {
                    return Err(CoreError::Validation(
                        "Allocation amount must be positive.".to_string(),
                    ));
                }
                alloc_targets.push((al.sale_id, al.amount_minor));
            }
        } else if input.auto_allocate.unwrap_or(true) {
            let mut rem = input.amount_minor;
            let mut stmt = tx.prepare(
                "SELECT id, balance_due_minor FROM sales
                 WHERE customer_id = ?1 AND balance_due_minor > 0 AND status NOT IN ('HELD', 'VOIDED')
                 ORDER BY sale_date ASC, created_at ASC",
            )?;
            let open_sales = stmt
                .query_map(rusqlite::params![input.customer_id], |r| {
                    Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?))
                })?
                .collect::<Result<Vec<_>, _>>()?;
            for (sid, due) in open_sales {
                if rem <= 0 {
                    break;
                }
                let take = rem.min(due);
                alloc_targets.push((sid, take));
                rem -= take;
            }
        }

        let allocated_minor: i64 = alloc_targets.iter().map(|(_, a)| *a).sum();
        if allocated_minor > input.amount_minor {
            return Err(CoreError::Validation(
                "Total invoice allocations exceed payment amount.".to_string(),
            ));
        }
        let unallocated_minor = input.amount_minor - allocated_minor;

        tx.execute(
            "INSERT INTO customer_payments (
                id, payment_no, idempotency_key, customer_id, branch_id, cash_session_id,
                payment_date, payment_method, amount_minor, allocated_minor, unallocated_minor,
                reference_no, notes, status, created_by, created_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, 'POSTED', ?14, ?15)",
            rusqlite::params![
                payment_id,
                payment_no,
                idemp,
                input.customer_id,
                branch_id,
                open_cash_session_id,
                pay_date,
                method,
                input.amount_minor,
                allocated_minor,
                unallocated_minor,
                clean_opt(input.reference_no.as_deref()),
                clean_opt(input.notes.as_deref()),
                user.user_id,
                now,
            ],
        )?;

        for (sale_id, alloc_amt) in alloc_targets {
            let (s_cust, due): (Option<String>, i64) = tx
                .query_row(
                    "SELECT customer_id, balance_due_minor FROM sales WHERE id = ?1",
                    rusqlite::params![sale_id],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .optional()?
                .ok_or_else(|| CoreError::NotFound("Allocated sale not found".to_string()))?;
            if s_cust.as_deref() != Some(&input.customer_id) {
                return Err(CoreError::Validation(
                    "Allocated sale does not belong to selected customer.".to_string(),
                ));
            }
            if alloc_amt > due {
                return Err(CoreError::Validation(format!(
                    "Allocation ({alloc_amt}) exceeds sale balance due ({due})."
                )));
            }
            tx.execute(
                "INSERT INTO customer_payment_allocations (id, customer_payment_id, sale_id, amount_minor, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                rusqlite::params![Uuid::new_v4().to_string(), payment_id, sale_id, alloc_amt, now],
            )?;
            tx.execute(
                "UPDATE sales
                 SET paid_minor = paid_minor + ?1,
                     balance_due_minor = balance_due_minor - ?1
                 WHERE id = ?2",
                rusqlite::params![alloc_amt, sale_id],
            )?;
        }

        append_customer_ledger_tx(
            tx,
            &input.customer_id,
            &pay_date,
            "PAYMENT",
            0,
            input.amount_minor,
            "CUSTOMER_PAYMENT",
            &payment_id,
            clean_opt(input.notes.as_deref()).as_deref(),
            &user.user_id,
        )?;

        let debit_acct = if method == "CASH" { "acct-cash" } else { "acct-bank" };
        post_balanced_entries_tx(
            tx,
            &payment_no,
            &pay_date,
            &[(debit_acct, input.amount_minor)],
            &[("acct-ar", input.amount_minor)],
            "CUSTOMER_PAYMENT",
            &payment_id,
            &format!("Customer payment {payment_no} from {customer_name}"),
            &user.user_id,
        )?;

        record_audit(
            tx,
            Some(&user.user_id),
            &user.username,
            "CUSTOMER_PAYMENT_POSTED",
            "customers",
            Some("customer_payment"),
            Some(&payment_id),
            &format!("Collected customer payment {payment_no}"),
            Some(&json!({ "amountMinor": input.amount_minor, "method": method })),
        )?;

        fetch_payment_by_id(tx, &payment_id)
    })
}

pub fn reverse_customer_payment(
    ctx: &AppContext,
    payment_id: &str,
    reason: &str,
) -> CoreResult<CustomerPaymentDto> {
    let user = ctx
        .session
        .require_any_permission(&["customer.payment.reverse", "customer.manage"])?;
    let clean_reason = reason.trim();
    if clean_reason.len() < 3 {
        return Err(CoreError::Validation(
            "Reversal reason (at least 3 characters) is required.".to_string(),
        ));
    }

    let today = { let conn = ctx.db.lock_conn()?; business_today_and_warning(&conn).0.format("%Y-%m-%d").to_string() };
    let now = Utc::now().to_rfc3339();

    ctx.db.with_tx(|tx| {
        let orig = fetch_payment_by_id(tx, payment_id)?;
        if orig.status == "REVERSED" {
            return Err(CoreError::Conflict(
                "Customer payment has already been reversed.".to_string(),
            ));
        }

        // Restore allocated sale balances
        for al in &orig.allocations {
            tx.execute(
                "UPDATE sales
                 SET paid_minor = MAX(0, paid_minor - ?1),
                     balance_due_minor = balance_due_minor + ?1
                 WHERE id = ?2",
                rusqlite::params![al.amount_minor, al.sale_id],
            )?;
        }

        tx.execute(
            "UPDATE customer_payments
             SET status = 'REVERSED', reversed_by = ?1, reversed_at = ?2, reversal_reason = ?3
             WHERE id = ?4",
            rusqlite::params![user.user_id, now, clean_reason, payment_id],
        )?;

        // Append reversal debit to customer_ledger
        append_customer_ledger_tx(
            tx,
            &orig.customer_id,
            &today,
            "ADJUSTMENT",
            orig.amount_minor,
            0,
            "CUSTOMER_PAYMENT_REVERSAL",
            payment_id,
            Some(&format!("Reversal of {}: {}", orig.payment_no, clean_reason)),
            &user.user_id,
        )?;

        let credit_acct = if orig.payment_method == "CASH" {
            "acct-cash"
        } else {
            "acct-bank"
        };
        post_balanced_entries_tx(
            tx,
            &format!("REV-{}", orig.payment_no),
            &today,
            &[("acct-ar", orig.amount_minor)],
            &[(credit_acct, orig.amount_minor)],
            "CUSTOMER_PAYMENT_REVERSAL",
            payment_id,
            &format!("Reversal of customer payment {}: {}", orig.payment_no, clean_reason),
            &user.user_id,
        )?;

        record_audit(
            tx,
            Some(&user.user_id),
            &user.username,
            "CUSTOMER_PAYMENT_REVERSED",
            "customers",
            Some("customer_payment"),
            Some(payment_id),
            &format!("Reversed customer payment {}", orig.payment_no),
            Some(&json!({ "reason": clean_reason, "amountMinor": orig.amount_minor })),
        )?;

        fetch_payment_by_id(tx, payment_id)
    })
}

pub fn adjust_customer_ledger(
    ctx: &AppContext,
    input: CustomerLedgerAdjustmentInput,
) -> CoreResult<CustomerLedgerEntryDto> {
    let user = ctx
        .session
        .require_any_permission(&["customer.credit.authorize", "customer.manage"])?;
    if input.amount_minor <= 0 {
        return Err(CoreError::Validation(
            "Adjustment amount must be positive.".to_string(),
        ));
    }
    let notes = input.notes.trim().to_string();
    if notes.len() < 3 {
        return Err(CoreError::Validation(
            "Adjustment reason (at least 3 characters) is required.".to_string(),
        ));
    }
    let adj_type = input.adjustment_type.trim().to_uppercase();
    if !matches!(adj_type.as_str(), "DEBIT_ADJUSTMENT" | "CREDIT_ADJUSTMENT") {
        return Err(CoreError::Validation(
            "adjustmentType must be DEBIT_ADJUSTMENT or CREDIT_ADJUSTMENT.".to_string(),
        ));
    }

    let today = { let conn = ctx.db.lock_conn()?; business_today_and_warning(&conn).0.format("%Y-%m-%d").to_string() };
    let adj_id = Uuid::new_v4().to_string();

    ctx.db.with_tx(|tx| {
        let cust_name: String = tx
            .query_row(
                "SELECT name FROM customers WHERE id = ?1",
                rusqlite::params![input.customer_id],
                |r| r.get(0),
            )
            .optional()?
            .ok_or_else(|| CoreError::NotFound("Customer not found".to_string()))?;

        let (debit, credit) = if adj_type == "DEBIT_ADJUSTMENT" {
            (input.amount_minor, 0)
        } else {
            (0, input.amount_minor)
        };

        append_customer_ledger_tx(
            tx,
            &input.customer_id,
            &today,
            "ADJUSTMENT",
            debit,
            credit,
            &adj_type,
            &adj_id,
            Some(&notes),
            &user.user_id,
        )?;

        let txn_no = format!("CADJ-{}", &adj_id[..8].to_uppercase());
        if adj_type == "DEBIT_ADJUSTMENT" {
            post_balanced_entries_tx(
                tx,
                &txn_no,
                &today,
                &[("acct-ar", input.amount_minor)],
                &[("acct-other-inc", input.amount_minor)],
                &adj_type,
                &adj_id,
                &format!("Customer debit adjustment ({cust_name}): {notes}"),
                &user.user_id,
            )?;
        } else {
            post_balanced_entries_tx(
                tx,
                &txn_no,
                &today,
                &[("acct-sales-ret", input.amount_minor)],
                &[("acct-ar", input.amount_minor)],
                &adj_type,
                &adj_id,
                &format!("Customer credit adjustment ({cust_name}): {notes}"),
                &user.user_id,
            )?;
        }

        record_audit(
            tx,
            Some(&user.user_id),
            &user.username,
            "CUSTOMER_LEDGER_ADJUSTED",
            "customers",
            Some("customer"),
            Some(&input.customer_id),
            &format!("{adj_type} for customer {}", input.customer_id),
            Some(&json!({ "amountMinor": input.amount_minor, "notes": notes })),
        )?;

        let mut entries = fetch_ledger_entries(tx, &input.customer_id, None, None)?;
        entries
            .pop()
            .ok_or_else(|| CoreError::Internal("Inserted ledger entry missing".to_string()))
    })
}

pub fn get_customer_statement(
    ctx: &AppContext,
    customer_id: &str,
    date_from: Option<&str>,
    date_to: Option<&str>,
) -> CoreResult<CustomerStatementDto> {
    ctx.session
        .require_any_permission(&["customer.ledger.view", "customer.view", "customer.manage"])?;
    let df = clean_opt(date_from);
    let dt = clean_opt(date_to);
    let conn = ctx.db.lock_conn()?;
    let customer = fetch_customer_by_id(&conn, customer_id)?;
    let entries = fetch_ledger_entries(&conn, customer_id, df.as_deref(), dt.as_deref())?;
    let opening_balance_minor = if let Some(ref d_from) = df {
        conn.query_row(
            "SELECT balance_after_minor FROM customer_ledger
             WHERE customer_id = ?1 AND entry_date < ?2
             ORDER BY created_at DESC, rowid DESC LIMIT 1",
            rusqlite::params![customer_id, d_from],
            |r| r.get(0),
        )
        .optional()?
        .unwrap_or(customer.opening_balance_minor)
    } else {
        customer.opening_balance_minor
    };
    let closing_balance_minor = entries
        .last()
        .map(|e| e.balance_after_minor)
        .unwrap_or(opening_balance_minor);
    let recon = compute_reconciliation(&conn, customer_id)?;
    let ar_account_balance_minor: i64 = conn.query_row(
        "SELECT COALESCE(SUM(CASE WHEN entry_type='DEBIT' THEN amount_minor ELSE -amount_minor END), 0)
         FROM financial_transactions WHERE account_id = 'acct-ar'",
        [],
        |r| r.get(0),
    )?;

    Ok(CustomerStatementDto {
        customer,
        date_from: df,
        date_to: dt,
        opening_balance_minor,
        closing_balance_minor,
        entries,
        reconciles: recon.reconciles,
        ar_account_balance_minor,
    })
}

pub fn reconcile_customer_ledger(
    ctx: &AppContext,
    customer_id: &str,
) -> CoreResult<CustomerLedgerReconciliationDto> {
    ctx.session
        .require_any_permission(&["customer.ledger.view", "customer.manage"])?;
    let conn = ctx.db.lock_conn()?;
    compute_reconciliation(&conn, customer_id)
}
