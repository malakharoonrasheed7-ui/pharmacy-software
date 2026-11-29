use chrono::Utc;
use rusqlite::OptionalExtension;
use serde::{Deserialize, Serialize};
use serde_json::json;
use uuid::Uuid;

use crate::audit::record_audit;
use crate::error::{CoreError, CoreResult};
use crate::AppContext;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SupplierDto {
    pub id: String,
    pub code: String,
    pub name: String,
    pub company_name: Option<String>,
    pub contact_person: Option<String>,
    pub phone: Option<String>,
    pub email: Option<String>,
    pub address: Option<String>,
    pub city: Option<String>,
    pub tax_no: Option<String>,
    pub opening_balance_minor: i64,
    pub outstanding_balance_minor: i64,
    pub total_invoiced_minor: i64,
    pub total_paid_minor: i64,
    pub total_returned_minor: i64,
    pub invoice_count: i64,
    pub notes: Option<String>,
    pub is_active: bool,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SupplierFilter {
    pub search: Option<String>,
    pub is_active: Option<bool>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpsertSupplierInput {
    pub id: Option<String>,
    pub code: Option<String>,
    pub name: String,
    pub company_name: Option<String>,
    pub contact_person: Option<String>,
    pub phone: Option<String>,
    pub email: Option<String>,
    pub address: Option<String>,
    pub city: Option<String>,
    pub tax_no: Option<String>,
    pub opening_balance_minor: Option<i64>,
    pub notes: Option<String>,
    pub is_active: Option<bool>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SupplierLedgerEntryDto {
    pub id: String,
    pub supplier_id: String,
    pub entry_date: String,
    pub entry_type: String,
    pub debit_minor: i64,
    pub credit_minor: i64,
    pub balance_after_minor: i64,
    pub reference_type: String,
    pub reference_id: String,
    pub notes: Option<String>,
    pub created_by_username: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SupplierLedgerReconciliationDto {
    pub ledger_net_balance_minor: i64,
    pub latest_entry_balance_minor: i64,
    pub reconciles: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SupplierLedgerAdjustmentInput {
    pub supplier_id: String,
    pub adjustment_type: String, // "DEBIT_ADJUSTMENT" | "CREDIT_ADJUSTMENT"
    pub amount_minor: i64,
    pub entry_date: Option<String>,
    pub notes: String,
}

/// Appends an immutable supplier ledger entry inside an active transaction.
/// Convention (Accounts Payable perspective):
/// - `credit_minor` INCREASES payable owed to the supplier (invoices, opening credit, payment reversals).
/// - `debit_minor` DECREASES payable owed to the supplier (payments, purchase returns, debit adjustments).
/// - `balance_after_minor = previous_balance + credit_minor - debit_minor`.
pub fn append_supplier_ledger_tx(
    tx: &rusqlite::Connection,
    supplier_id: &str,
    entry_date: &str,
    entry_type: &str,
    debit_minor: i64,
    credit_minor: i64,
    reference_type: &str,
    reference_id: &str,
    notes: Option<&str>,
    user_id: &str,
) -> CoreResult<i64> {
    if debit_minor < 0 || credit_minor < 0 {
        return Err(CoreError::Validation(
            "Ledger debit and credit amounts cannot be negative".to_string(),
        ));
    }
    if debit_minor == 0 && credit_minor == 0 {
        return Err(CoreError::Validation(
            "Ledger entry must have a non-zero debit or credit amount".to_string(),
        ));
    }

    let current_balance: i64 = tx
        .query_row(
            "SELECT balance_after_minor FROM supplier_ledger
             WHERE supplier_id = ?1
             ORDER BY created_at DESC, rowid DESC
             LIMIT 1",
            rusqlite::params![supplier_id],
            |r| r.get(0),
        )
        .optional()?
        .unwrap_or(0);

    let next_balance = current_balance
        .checked_add(credit_minor)
        .and_then(|v| v.checked_sub(debit_minor))
        .ok_or_else(|| CoreError::Validation("Supplier ledger balance overflow".to_string()))?;

    tx.execute(
        "INSERT INTO supplier_ledger (
            id, supplier_id, entry_date, entry_type, debit_minor, credit_minor,
            balance_after_minor, reference_type, reference_id, notes, created_by, created_at
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
        rusqlite::params![
            Uuid::new_v4().to_string(),
            supplier_id,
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

pub fn list_suppliers(ctx: &AppContext, filter: SupplierFilter) -> CoreResult<Vec<SupplierDto>> {
    ctx.session.require_permission("supplier.view")?;
    let conn = ctx.db.lock_conn()?;
    let search = filter
        .search
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| format!("%{}%", s.to_lowercase()));
    let active_int = filter.is_active.map(|b| if b { 1_i64 } else { 0_i64 });

    let mut stmt = conn.prepare(
        "SELECT
            s.id, s.code, s.name, s.company_name, s.contact_person,
            s.phone, s.email, s.address, s.city, s.tax_no,
            s.opening_balance_minor,
            COALESCE((
                SELECT sl.balance_after_minor FROM supplier_ledger sl
                WHERE sl.supplier_id = s.id
                ORDER BY sl.created_at DESC, sl.rowid DESC
                LIMIT 1
            ), s.opening_balance_minor) AS outstanding_balance_minor,
            COALESCE((
                SELECT SUM(pi.total_minor) FROM purchase_invoices pi
                WHERE pi.supplier_id = s.id AND pi.status != 'CANCELLED'
            ), 0) AS total_invoiced_minor,
            COALESCE((
                SELECT SUM(sp.amount_minor) FROM supplier_payments sp
                WHERE sp.supplier_id = s.id AND sp.status = 'POSTED'
            ), 0) AS total_paid_minor,
            COALESCE((
                SELECT SUM(pr.total_minor) FROM purchase_returns pr
                WHERE pr.supplier_id = s.id AND pr.status = 'POSTED'
            ), 0) AS total_returned_minor,
            (
                SELECT COUNT(*) FROM purchase_invoices pi
                WHERE pi.supplier_id = s.id AND pi.status != 'CANCELLED'
            ) AS invoice_count,
            s.notes, s.is_active, s.created_at, s.updated_at
         FROM suppliers s
         WHERE (?1 IS NULL OR (
                lower(s.name) LIKE ?1
                OR lower(COALESCE(s.company_name, '')) LIKE ?1
                OR lower(COALESCE(s.contact_person, '')) LIKE ?1
                OR lower(COALESCE(s.phone, '')) LIKE ?1
                OR lower(COALESCE(s.city, '')) LIKE ?1
                OR lower(s.code) LIKE ?1
         ))
         AND (?2 IS NULL OR s.is_active = ?2)
         ORDER BY s.name COLLATE NOCASE ASC",
    )?;

    let rows = stmt
        .query_map(rusqlite::params![search, active_int], |r| {
            Ok(SupplierDto {
                id: r.get(0)?,
                code: r.get(1)?,
                name: r.get(2)?,
                company_name: r.get(3)?,
                contact_person: r.get(4)?,
                phone: r.get(5)?,
                email: r.get(6)?,
                address: r.get(7)?,
                city: r.get(8)?,
                tax_no: r.get(9)?,
                opening_balance_minor: r.get(10)?,
                outstanding_balance_minor: r.get(11)?,
                total_invoiced_minor: r.get(12)?,
                total_paid_minor: r.get(13)?,
                total_returned_minor: r.get(14)?,
                invoice_count: r.get(15)?,
                notes: r.get(16)?,
                is_active: r.get::<_, i64>(17)? == 1,
                created_at: r.get(18)?,
                updated_at: r.get(19)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;

    Ok(rows)
}

pub fn get_supplier(ctx: &AppContext, supplier_id: &str) -> CoreResult<SupplierDto> {
    let mut rows = list_suppliers(ctx, SupplierFilter::default())?;
    rows.retain(|s| s.id == supplier_id);
    rows.into_iter()
        .next()
        .ok_or_else(|| CoreError::NotFound("Supplier not found".to_string()))
}

pub fn upsert_supplier(ctx: &AppContext, input: UpsertSupplierInput) -> CoreResult<SupplierDto> {
    let session = ctx.session.require_permission("supplier.manage")?;
    let name = input.name.trim();
    if name.len() < 2 {
        return Err(CoreError::Validation(
            "Supplier name must be at least 2 characters".to_string(),
        ));
    }

    let company_name = clean_opt(input.company_name.as_deref());
    let contact_person = clean_opt(input.contact_person.as_deref());
    let phone = clean_opt(input.phone.as_deref());
    let email = clean_opt(input.email.as_deref());
    let address = clean_opt(input.address.as_deref());
    let city = clean_opt(input.city.as_deref());
    let tax_no = clean_opt(input.tax_no.as_deref());
    let notes = clean_opt(input.notes.as_deref());
    let is_active = input.is_active.unwrap_or(true);
    let now = Utc::now().to_rfc3339();
    let today = Utc::now().format("%Y-%m-%d").to_string();

    let id = ctx.db.with_tx(|tx| {
        let dup_name: i64 = tx.query_row(
            "SELECT COUNT(*) FROM suppliers WHERE lower(name) = lower(?1) AND id != COALESCE(?2, '')",
            rusqlite::params![name, input.id],
            |r| r.get(0),
        )?;
        if dup_name > 0 {
            return Err(CoreError::Conflict(format!(
                "Supplier '{name}' already exists"
            )));
        }

        let id = match input.id {
            Some(existing_id) => {
                let updated = tx.execute(
                    "UPDATE suppliers SET
                        name = ?1, company_name = ?2, contact_person = ?3,
                        phone = ?4, email = ?5, address = ?6, city = ?7,
                        tax_no = ?8, notes = ?9, is_active = ?10, updated_at = ?11
                     WHERE id = ?12",
                    rusqlite::params![
                        name,
                        company_name,
                        contact_person,
                        phone,
                        email,
                        address,
                        city,
                        tax_no,
                        notes,
                        if is_active { 1 } else { 0 },
                        now,
                        existing_id,
                    ],
                )?;
                if updated == 0 {
                    return Err(CoreError::NotFound("Supplier not found".to_string()));
                }
                record_audit(
                    tx,
                    Some(&session.user_id),
                    &session.username,
                    "SUPPLIER_UPDATE",
                    "suppliers",
                    Some("supplier"),
                    Some(&existing_id),
                    &format!("Updated supplier '{name}'"),
                    None,
                )?;
                existing_id
            }
            None => {
                let new_id = Uuid::new_v4().to_string();
                let code = clean_opt(input.code.as_deref())
                    .unwrap_or_else(|| format!("SUP-{}", &new_id[..6].to_uppercase()));
                let opening_balance = input.opening_balance_minor.unwrap_or(0);

                tx.execute(
                    "INSERT INTO suppliers (
                        id, code, name, company_name, contact_person, phone, email,
                        address, city, tax_no, opening_balance_minor, notes,
                        is_active, created_at, updated_at
                     ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?14)",
                    rusqlite::params![
                        new_id,
                        code,
                        name,
                        company_name,
                        contact_person,
                        phone,
                        email,
                        address,
                        city,
                        tax_no,
                        opening_balance,
                        notes,
                        if is_active { 1 } else { 0 },
                        now,
                    ],
                )?;

                if opening_balance != 0 {
                    let (debit, credit) = if opening_balance > 0 {
                        (0, opening_balance)
                    } else {
                        (-opening_balance, 0)
                    };
                    append_supplier_ledger_tx(
                        tx,
                        &new_id,
                        &today,
                        "OPENING_BALANCE",
                        debit,
                        credit,
                        "supplier",
                        &new_id,
                        Some("Supplier opening balance"),
                        &session.user_id,
                    )?;
                }

                record_audit(
                    tx,
                    Some(&session.user_id),
                    &session.username,
                    "SUPPLIER_CREATE",
                    "suppliers",
                    Some("supplier"),
                    Some(&new_id),
                    &format!("Created supplier '{name}' ({code})"),
                    Some(&json!({ "code": code, "openingBalanceMinor": opening_balance })),
                )?;
                new_id
            }
        };

        Ok(id)
    })?;

    get_supplier(ctx, &id)
}

pub fn set_supplier_active(
    ctx: &AppContext,
    supplier_id: &str,
    is_active: bool,
) -> CoreResult<SupplierDto> {
    let session = ctx.session.require_permission("supplier.manage")?;
    let now = Utc::now().to_rfc3339();
    ctx.db.with_tx(|tx| {
        let name: String = tx
            .query_row(
                "SELECT name FROM suppliers WHERE id = ?1",
                rusqlite::params![supplier_id],
                |r| r.get(0),
            )
            .optional()?
            .ok_or_else(|| CoreError::NotFound("Supplier not found".to_string()))?;

        tx.execute(
            "UPDATE suppliers SET is_active = ?1, updated_at = ?2 WHERE id = ?3",
            rusqlite::params![if is_active { 1 } else { 0 }, now, supplier_id],
        )?;

        record_audit(
            tx,
            Some(&session.user_id),
            &session.username,
            if is_active {
                "SUPPLIER_ACTIVATE"
            } else {
                "SUPPLIER_DEACTIVATE"
            },
            "suppliers",
            Some("supplier"),
            Some(supplier_id),
            &format!(
                "{} supplier '{}'",
                if is_active { "Activated" } else { "Deactivated" },
                name
            ),
            None,
        )?;
        Ok(())
    })?;
    get_supplier(ctx, supplier_id)
}

pub fn delete_supplier(ctx: &AppContext, supplier_id: &str) -> CoreResult<()> {
    let session = ctx.session.require_permission("supplier.manage")?;
    ctx.db.with_tx(|tx| {
        let name: String = tx
            .query_row(
                "SELECT name FROM suppliers WHERE id = ?1",
                rusqlite::params![supplier_id],
                |r| r.get(0),
            )
            .optional()?
            .ok_or_else(|| CoreError::NotFound("Supplier not found".to_string()))?;

        let ref_count: i64 = tx.query_row(
            "SELECT
                (SELECT COUNT(*) FROM purchase_orders WHERE supplier_id = ?1)
                + (SELECT COUNT(*) FROM goods_receipts WHERE supplier_id = ?1)
                + (SELECT COUNT(*) FROM purchase_invoices WHERE supplier_id = ?1)
                + (SELECT COUNT(*) FROM supplier_payments WHERE supplier_id = ?1)
                + (SELECT COUNT(*) FROM purchase_returns WHERE supplier_id = ?1)
                + (SELECT COUNT(*) FROM supplier_ledger WHERE supplier_id = ?1)
                + (SELECT COUNT(*) FROM medicine_batches WHERE supplier_id = ?1)",
            rusqlite::params![supplier_id],
            |r| r.get(0),
        )?;
        if ref_count > 0 {
            return Err(CoreError::Conflict(format!(
                "Supplier '{name}' has {ref_count} linked record(s) and cannot be deleted. Deactivate instead."
            )));
        }

        tx.execute(
            "DELETE FROM suppliers WHERE id = ?1",
            rusqlite::params![supplier_id],
        )?;
        record_audit(
            tx,
            Some(&session.user_id),
            &session.username,
            "SUPPLIER_DELETE",
            "suppliers",
            Some("supplier"),
            Some(supplier_id),
            &format!("Deleted unreferenced supplier '{name}'"),
            None,
        )?;
        Ok(())
    })
}

pub fn list_supplier_ledger(
    ctx: &AppContext,
    supplier_id: &str,
) -> CoreResult<Vec<SupplierLedgerEntryDto>> {
    ctx.session.require_permission("supplier.ledger.view")?;
    let conn = ctx.db.lock_conn()?;
    let mut stmt = conn.prepare(
        "SELECT sl.id, sl.supplier_id, sl.entry_date, sl.entry_type,
                sl.debit_minor, sl.credit_minor, sl.balance_after_minor,
                sl.reference_type, sl.reference_id, sl.notes, u.username, sl.created_at
         FROM supplier_ledger sl
         JOIN users u ON u.id = sl.created_by
         WHERE sl.supplier_id = ?1
         ORDER BY sl.created_at ASC, sl.rowid ASC",
    )?;
    let rows = stmt
        .query_map(rusqlite::params![supplier_id], |r| {
            Ok(SupplierLedgerEntryDto {
                id: r.get(0)?,
                supplier_id: r.get(1)?,
                entry_date: r.get(2)?,
                entry_type: r.get(3)?,
                debit_minor: r.get(4)?,
                credit_minor: r.get(5)?,
                balance_after_minor: r.get(6)?,
                reference_type: r.get(7)?,
                reference_id: r.get(8)?,
                notes: r.get(9)?,
                created_by_username: r.get(10)?,
                created_at: r.get(11)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}

pub fn reconcile_supplier_ledger(
    ctx: &AppContext,
    supplier_id: &str,
) -> CoreResult<SupplierLedgerReconciliationDto> {
    ctx.session.require_permission("supplier.ledger.view")?;
    let conn = ctx.db.lock_conn()?;
    let (sum_credit, sum_debit): (i64, i64) = conn.query_row(
        "SELECT COALESCE(SUM(credit_minor), 0), COALESCE(SUM(debit_minor), 0)
         FROM supplier_ledger WHERE supplier_id = ?1",
        rusqlite::params![supplier_id],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    let latest_balance: i64 = conn
        .query_row(
            "SELECT balance_after_minor FROM supplier_ledger
             WHERE supplier_id = ?1
             ORDER BY created_at DESC, rowid DESC
             LIMIT 1",
            rusqlite::params![supplier_id],
            |r| r.get(0),
        )
        .optional()?
        .unwrap_or(0);
    let net = sum_credit - sum_debit;
    Ok(SupplierLedgerReconciliationDto {
        ledger_net_balance_minor: net,
        latest_entry_balance_minor: latest_balance,
        reconciles: net == latest_balance,
    })
}

pub fn create_supplier_ledger_adjustment(
    ctx: &AppContext,
    input: SupplierLedgerAdjustmentInput,
) -> CoreResult<SupplierLedgerEntryDto> {
    let session = ctx.session.require_permission("supplier.manage")?;
    if input.amount_minor <= 0 {
        return Err(CoreError::Validation(
            "Adjustment amount must be positive".to_string(),
        ));
    }
    let notes = input.notes.trim();
    if notes.len() < 3 {
        return Err(CoreError::Validation(
            "Adjustment notes (at least 3 characters) are required".to_string(),
        ));
    }
    let adj_type = input.adjustment_type.trim().to_uppercase();
    let (debit, credit) = match adj_type.as_str() {
        "DEBIT_ADJUSTMENT" => (input.amount_minor, 0),
        "CREDIT_ADJUSTMENT" => (0, input.amount_minor),
        _ => {
            return Err(CoreError::Validation(
                "adjustment_type must be DEBIT_ADJUSTMENT or CREDIT_ADJUSTMENT".to_string(),
            ))
        }
    };
    let entry_date = clean_opt(input.entry_date.as_deref())
        .unwrap_or_else(|| Utc::now().format("%Y-%m-%d").to_string());

    ctx.db.with_tx(|tx| {
        let supplier_name: String = tx
            .query_row(
                "SELECT name FROM suppliers WHERE id = ?1",
                rusqlite::params![input.supplier_id],
                |r| r.get(0),
            )
            .optional()?
            .ok_or_else(|| CoreError::NotFound("Supplier not found".to_string()))?;

        let ref_id = Uuid::new_v4().to_string();
        let next_bal = append_supplier_ledger_tx(
            tx,
            &input.supplier_id,
            &entry_date,
            &adj_type,
            debit,
            credit,
            "supplier_adjustment",
            &ref_id,
            Some(notes),
            &session.user_id,
        )?;

        record_audit(
            tx,
            Some(&session.user_id),
            &session.username,
            "SUPPLIER_LEDGER_ADJUSTMENT",
            "suppliers",
            Some("supplier_ledger"),
            Some(&ref_id),
            &format!(
                "Posted {} of {} minor for supplier '{}': {}",
                adj_type, input.amount_minor, supplier_name, notes
            ),
            Some(&json!({ "balanceAfterMinor": next_bal })),
        )?;
        Ok(())
    })?;

    list_supplier_ledger(ctx, &input.supplier_id)?
        .into_iter()
        .last()
        .ok_or_else(|| CoreError::NotFound("Ledger entry not found".to_string()))
}

fn clean_opt(value: Option<&str>) -> Option<String> {
    value
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned)
}
