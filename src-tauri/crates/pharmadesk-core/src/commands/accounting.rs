use chrono::{NaiveDate, Utc};
use rusqlite::OptionalExtension;
use serde::{Deserialize, Serialize};
use serde_json::json;
use uuid::Uuid;

use crate::audit::record_audit;
use crate::commands::pos::{business_today_and_warning, post_balanced_entries_tx};
use crate::error::{CoreError, CoreResult};
use crate::AppContext;

fn clean_opt(s: Option<&str>) -> Option<String> {
    s.map(str::trim)
        .filter(|v| !v.is_empty())
        .map(str::to_string)
}

pub fn ensure_period_open_tx(tx: &rusqlite::Connection, txn_date: &str) -> CoreResult<()> {
    let closed_name: Option<String> = tx
        .query_row(
            "SELECT name FROM accounting_periods
             WHERE status = 'CLOSED' AND ?1 >= start_date AND ?1 <= end_date
             LIMIT 1",
            rusqlite::params![txn_date],
            |r| r.get(0),
        )
        .optional()?;
    if let Some(name) = closed_name {
        return Err(CoreError::Conflict(format!(
            "Accounting period '{name}' is CLOSED for date {txn_date}; posting is blocked."
        )));
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Chart of Accounts
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountDto {
    pub id: String,
    pub code: String,
    pub name: String,
    pub account_type: String,
    pub is_system: bool,
    pub is_active: bool,
    pub debit_total_minor: i64,
    pub credit_total_minor: i64,
    pub net_balance_minor: i64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateAccountInput {
    pub code: String,
    pub name: String,
    pub account_type: String, // ASSET | LIABILITY | EQUITY | REVENUE | EXPENSE
}

pub fn list_accounts(ctx: &AppContext) -> CoreResult<Vec<AccountDto>> {
    ctx.session.require_any_permission(&[
        "accounting.view",
        "accounting.reports.view",
        "accounting.manage",
        "accounting.journal.create",
    ])?;
    let conn = ctx.db.lock_conn()?;
    let mut stmt = conn.prepare(
        "SELECT a.id, a.code, a.name, a.account_type, a.is_system, a.is_active,
                COALESCE(SUM(CASE WHEN ft.entry_type = 'DEBIT' THEN ft.amount_minor ELSE 0 END), 0),
                COALESCE(SUM(CASE WHEN ft.entry_type = 'CREDIT' THEN ft.amount_minor ELSE 0 END), 0)
         FROM accounts a
         LEFT JOIN financial_transactions ft ON ft.account_id = a.id
         GROUP BY a.id
         ORDER BY a.code ASC",
    )?;
    let rows = stmt
        .query_map([], |r| {
            let acct_type: String = r.get(3)?;
            let dr: i64 = r.get(6)?;
            let cr: i64 = r.get(7)?;
            let net = if matches!(acct_type.as_str(), "ASSET" | "EXPENSE") {
                dr - cr
            } else {
                cr - dr
            };
            Ok(AccountDto {
                id: r.get(0)?,
                code: r.get(1)?,
                name: r.get(2)?,
                account_type: acct_type,
                is_system: r.get::<_, i64>(4)? == 1,
                is_active: r.get::<_, i64>(5)? == 1,
                debit_total_minor: dr,
                credit_total_minor: cr,
                net_balance_minor: net,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}

pub fn create_account(ctx: &AppContext, input: CreateAccountInput) -> CoreResult<AccountDto> {
    let user = ctx
        .session
        .require_any_permission(&["accounting.manage", "accounting.journal.post"])?;
    let code = input.code.trim().to_string();
    let name = input.name.trim().to_string();
    let acct_type = input.account_type.trim().to_uppercase();
    if code.is_empty() || name.len() < 2 {
        return Err(CoreError::Validation(
            "Account code and name are required.".to_string(),
        ));
    }
    if !matches!(
        acct_type.as_str(),
        "ASSET" | "LIABILITY" | "EQUITY" | "REVENUE" | "EXPENSE"
    ) {
        return Err(CoreError::Validation(
            "Invalid account type.".to_string(),
        ));
    }
    let id = Uuid::new_v4().to_string();
    ctx.db.with_tx(|tx| {
        let dup: Option<String> = tx
            .query_row(
                "SELECT id FROM accounts WHERE code = ?1",
                rusqlite::params![code],
                |r| r.get(0),
            )
            .optional()?;
        if dup.is_some() {
            return Err(CoreError::Conflict(format!(
                "Account code '{code}' already exists."
            )));
        }
        tx.execute(
            "INSERT INTO accounts (id, code, name, account_type, is_system, is_active)
             VALUES (?1, ?2, ?3, ?4, 0, 1)",
            rusqlite::params![id, code, name, acct_type],
        )?;
        record_audit(
            tx,
            Some(&user.user_id),
            &user.username,
            "ACCOUNT_CREATED",
            "accounting",
            Some("account"),
            Some(&id),
            &format!("Created account {code} - {name}"),
            None,
        )?;
        Ok(AccountDto {
            id,
            code,
            name,
            account_type: acct_type,
            is_system: false,
            is_active: true,
            debit_total_minor: 0,
            credit_total_minor: 0,
            net_balance_minor: 0,
        })
    })
}

// ---------------------------------------------------------------------------
// Accounting Periods
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountingPeriodDto {
    pub id: String,
    pub name: String,
    pub fiscal_year: String,
    pub start_date: String,
    pub end_date: String,
    pub status: String,
    pub closed_by_username: Option<String>,
    pub closed_at: Option<String>,
    pub reopened_by_username: Option<String>,
    pub reopened_at: Option<String>,
    pub notes: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateAccountingPeriodInput {
    pub name: String,
    pub fiscal_year: String,
    pub start_date: String,
    pub end_date: String,
    pub notes: Option<String>,
}

fn fetch_period_by_id(conn: &rusqlite::Connection, id: &str) -> CoreResult<AccountingPeriodDto> {
    conn.query_row(
        "SELECT ap.id, ap.name, ap.fiscal_year, ap.start_date, ap.end_date, ap.status,
                uc.username, ap.closed_at, ur.username, ap.reopened_at, ap.notes
         FROM accounting_periods ap
         LEFT JOIN users uc ON uc.id = ap.closed_by
         LEFT JOIN users ur ON ur.id = ap.reopened_by
         WHERE ap.id = ?1",
        rusqlite::params![id],
        |r| {
            Ok(AccountingPeriodDto {
                id: r.get(0)?,
                name: r.get(1)?,
                fiscal_year: r.get(2)?,
                start_date: r.get(3)?,
                end_date: r.get(4)?,
                status: r.get(5)?,
                closed_by_username: r.get(6)?,
                closed_at: r.get(7)?,
                reopened_by_username: r.get(8)?,
                reopened_at: r.get(9)?,
                notes: r.get(10)?,
            })
        },
    )
    .optional()?
    .ok_or_else(|| CoreError::NotFound("Accounting period not found".to_string()))
}

pub fn list_accounting_periods(ctx: &AppContext) -> CoreResult<Vec<AccountingPeriodDto>> {
    ctx.session.require_any_permission(&[
        "accounting.view",
        "accounting.reports.view",
        "accounting.manage",
    ])?;
    let conn = ctx.db.lock_conn()?;
    let mut stmt = conn.prepare(
        "SELECT id FROM accounting_periods ORDER BY start_date DESC",
    )?;
    let ids = stmt
        .query_map([], |r| r.get::<_, String>(0))?
        .collect::<Result<Vec<_>, _>>()?;
    ids.into_iter()
        .map(|id| fetch_period_by_id(&conn, &id))
        .collect()
}

pub fn create_accounting_period(
    ctx: &AppContext,
    input: CreateAccountingPeriodInput,
) -> CoreResult<AccountingPeriodDto> {
    let user = ctx
        .session
        .require_any_permission(&["accounting.period.close", "accounting.manage"])?;
    let name = input.name.trim().to_string();
    let fy = input.fiscal_year.trim().to_string();
    if name.len() < 2 || fy.is_empty() {
        return Err(CoreError::Validation(
            "Period name and fiscal year are required.".to_string(),
        ));
    }
    let s_date = NaiveDate::parse_from_str(input.start_date.trim(), "%Y-%m-%d")
        .map_err(|_| CoreError::Validation("Invalid startDate (YYYY-MM-DD)".to_string()))?;
    let e_date = NaiveDate::parse_from_str(input.end_date.trim(), "%Y-%m-%d")
        .map_err(|_| CoreError::Validation("Invalid endDate (YYYY-MM-DD)".to_string()))?;
    if e_date < s_date {
        return Err(CoreError::Validation(
            "endDate cannot be before startDate.".to_string(),
        ));
    }
    let id = Uuid::new_v4().to_string();
    let now = Utc::now().to_rfc3339();
    ctx.db.with_tx(|tx| {
        let overlap: Option<String> = tx
            .query_row(
                "SELECT name FROM accounting_periods WHERE start_date <= ?2 AND end_date >= ?1 LIMIT 1",
                rusqlite::params![input.start_date.trim(), input.end_date.trim()],
                |r| r.get(0),
            )
            .optional()?;
        if let Some(ex) = overlap {
            return Err(CoreError::Conflict(format!(
                "Period dates overlap with existing period '{ex}'."
            )));
        }
        tx.execute(
            "INSERT INTO accounting_periods (
                id, name, fiscal_year, start_date, end_date, status, notes, created_by, created_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, 'OPEN', ?6, ?7, ?8)",
            rusqlite::params![
                id,
                name,
                fy,
                input.start_date.trim(),
                input.end_date.trim(),
                clean_opt(input.notes.as_deref()),
                user.user_id,
                now,
            ],
        )?;
        record_audit(
            tx,
            Some(&user.user_id),
            &user.username,
            "ACCOUNTING_PERIOD_CREATED",
            "accounting",
            Some("accounting_period"),
            Some(&id),
            &format!("Created accounting period {name}"),
            None,
        )?;
        fetch_period_by_id(tx, &id)
    })
}

pub fn close_accounting_period(
    ctx: &AppContext,
    period_id: &str,
    notes: Option<&str>,
) -> CoreResult<AccountingPeriodDto> {
    let user = ctx
        .session
        .require_any_permission(&["accounting.period.close", "accounting.manage"])?;
    let now = Utc::now().to_rfc3339();
    ctx.db.with_tx(|tx| {
        let p = fetch_period_by_id(tx, period_id)?;
        if p.status == "CLOSED" {
            return Err(CoreError::Conflict("Period is already CLOSED.".to_string()));
        }
        tx.execute(
            "UPDATE accounting_periods
             SET status = 'CLOSED', closed_by = ?1, closed_at = ?2, notes = COALESCE(?3, notes)
             WHERE id = ?4",
            rusqlite::params![user.user_id, now, clean_opt(notes), period_id],
        )?;
        record_audit(
            tx,
            Some(&user.user_id),
            &user.username,
            "ACCOUNTING_PERIOD_CLOSED",
            "accounting",
            Some("accounting_period"),
            Some(period_id),
            &format!("Closed accounting period {}", p.name),
            None,
        )?;
        fetch_period_by_id(tx, period_id)
    })
}

pub fn reopen_accounting_period(
    ctx: &AppContext,
    period_id: &str,
    reason: &str,
) -> CoreResult<AccountingPeriodDto> {
    let user = ctx.session.require_permission("accounting.period.reopen")?;
    let clean_reason = reason.trim();
    if clean_reason.len() < 3 {
        return Err(CoreError::Validation(
            "Reason (at least 3 characters) is required to reopen a closed period.".to_string(),
        ));
    }
    let now = Utc::now().to_rfc3339();
    ctx.db.with_tx(|tx| {
        let p = fetch_period_by_id(tx, period_id)?;
        if p.status != "CLOSED" {
            return Err(CoreError::Conflict("Period is already OPEN.".to_string()));
        }
        tx.execute(
            "UPDATE accounting_periods
             SET status = 'OPEN', reopened_by = ?1, reopened_at = ?2, notes = ?3
             WHERE id = ?4",
            rusqlite::params![user.user_id, now, clean_reason, period_id],
        )?;
        record_audit(
            tx,
            Some(&user.user_id),
            &user.username,
            "ACCOUNTING_PERIOD_REOPENED",
            "accounting",
            Some("accounting_period"),
            Some(period_id),
            &format!("Reopened accounting period {}", p.name),
            Some(&json!({ "reason": clean_reason })),
        )?;
        fetch_period_by_id(tx, period_id)
    })
}

// ---------------------------------------------------------------------------
// Journal Entries
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JournalLineInput {
    pub account_id: String,
    pub debit_minor: i64,
    pub credit_minor: i64,
    pub description: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateJournalEntryInput {
    pub idempotency_key: Option<String>,
    pub entry_date: Option<String>,
    pub source_type: Option<String>,
    pub source_id: Option<String>,
    pub description: String,
    pub post_immediately: Option<bool>,
    pub lines: Vec<JournalLineInput>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct JournalLineDto {
    pub id: String,
    pub line_no: i64,
    pub account_id: String,
    pub account_code: String,
    pub account_name: String,
    pub debit_minor: i64,
    pub credit_minor: i64,
    pub description: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct JournalEntryDto {
    pub id: String,
    pub journal_number: String,
    pub branch_id: String,
    pub entry_date: String,
    pub source_type: String,
    pub source_id: Option<String>,
    pub description: String,
    pub status: String,
    pub total_debit_minor: i64,
    pub total_credit_minor: i64,
    pub reversal_of_id: Option<String>,
    pub reversed_by_id: Option<String>,
    pub created_by_username: String,
    pub posted_by_username: Option<String>,
    pub posted_at: Option<String>,
    pub created_at: String,
    pub lines: Vec<JournalLineDto>,
}

fn fetch_journal_by_id(conn: &rusqlite::Connection, id: &str) -> CoreResult<JournalEntryDto> {
    let mut dto = conn
        .query_row(
            "SELECT je.id, je.journal_number, je.branch_id, je.entry_date, je.source_type,
                    je.source_id, je.description, je.status, je.total_debit_minor, je.total_credit_minor,
                    je.reversal_of_id, je.reversed_by_id, uc.username, up.username, je.posted_at, je.created_at
             FROM journal_entries je
             JOIN users uc ON uc.id = je.created_by
             LEFT JOIN users up ON up.id = je.posted_by
             WHERE je.id = ?1",
            rusqlite::params![id],
            |r| {
                Ok(JournalEntryDto {
                    id: r.get(0)?,
                    journal_number: r.get(1)?,
                    branch_id: r.get(2)?,
                    entry_date: r.get(3)?,
                    source_type: r.get(4)?,
                    source_id: r.get(5)?,
                    description: r.get(6)?,
                    status: r.get(7)?,
                    total_debit_minor: r.get(8)?,
                    total_credit_minor: r.get(9)?,
                    reversal_of_id: r.get(10)?,
                    reversed_by_id: r.get(11)?,
                    created_by_username: r.get(12)?,
                    posted_by_username: r.get(13)?,
                    posted_at: r.get(14)?,
                    created_at: r.get(15)?,
                    lines: Vec::new(),
                })
            },
        )
        .optional()?
        .ok_or_else(|| CoreError::NotFound("Journal entry not found".to_string()))?;

    let mut stmt = conn.prepare(
        "SELECT jl.id, jl.line_no, jl.account_id, a.code, a.name,
                jl.debit_minor, jl.credit_minor, jl.description
         FROM journal_entry_lines jl
         JOIN accounts a ON a.id = jl.account_id
         WHERE jl.journal_entry_id = ?1
         ORDER BY jl.line_no ASC",
    )?;
    dto.lines = stmt
        .query_map(rusqlite::params![id], |r| {
            Ok(JournalLineDto {
                id: r.get(0)?,
                line_no: r.get(1)?,
                account_id: r.get(2)?,
                account_code: r.get(3)?,
                account_name: r.get(4)?,
                debit_minor: r.get(5)?,
                credit_minor: r.get(6)?,
                description: r.get(7)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(dto)
}

pub fn list_journal_entries(ctx: &AppContext) -> CoreResult<Vec<JournalEntryDto>> {
    ctx.session.require_any_permission(&[
        "accounting.view",
        "accounting.reports.view",
        "accounting.manage",
    ])?;
    let conn = ctx.db.lock_conn()?;
    let mut stmt = conn.prepare(
        "SELECT id FROM journal_entries ORDER BY entry_date DESC, created_at DESC LIMIT 300",
    )?;
    let ids = stmt
        .query_map([], |r| r.get::<_, String>(0))?
        .collect::<Result<Vec<_>, _>>()?;
    ids.into_iter()
        .map(|id| fetch_journal_by_id(&conn, &id))
        .collect()
}

pub fn create_journal_entry(
    ctx: &AppContext,
    input: CreateJournalEntryInput,
) -> CoreResult<JournalEntryDto> {
    let post_now = input.post_immediately.unwrap_or(false);
    let user = if post_now {
        ctx.session
            .require_permission("accounting.journal.post")?
    } else {
        ctx.session
            .require_any_permission(&["accounting.journal.create", "accounting.journal.post"])?
    };

    let desc = input.description.trim().to_string();
    if desc.len() < 3 {
        return Err(CoreError::Validation(
            "Journal description (at least 3 characters) is required.".to_string(),
        ));
    }
    if input.lines.len() < 2 {
        return Err(CoreError::Validation(
            "A journal entry requires at least 2 lines.".to_string(),
        ));
    }

    let mut total_dr = 0_i64;
    let mut total_cr = 0_i64;
    for l in &input.lines {
        if l.debit_minor < 0 || l.credit_minor < 0 {
            return Err(CoreError::Validation(
                "Debit and credit amounts cannot be negative.".to_string(),
            ));
        }
        if (l.debit_minor == 0 && l.credit_minor == 0) || (l.debit_minor > 0 && l.credit_minor > 0) {
            return Err(CoreError::Validation(
                "Each journal line must have either a positive debit or a positive credit (not both)."
                    .to_string(),
            ));
        }
        total_dr += l.debit_minor;
        total_cr += l.credit_minor;
    }
    if total_dr != total_cr || total_dr <= 0 {
        return Err(CoreError::Validation(format!(
            "Journal entry must balance: debits ({total_dr}) != credits ({total_cr})."
        )));
    }

    let (today, _) = { let conn = ctx.db.lock_conn()?; business_today_and_warning(&conn) };
    let entry_date = clean_opt(input.entry_date.as_deref())
        .unwrap_or_else(|| today.format("%Y-%m-%d").to_string());
    let source_type = clean_opt(input.source_type.as_deref())
        .unwrap_or_else(|| "MANUAL".to_string())
        .to_uppercase();
    let source_id = clean_opt(input.source_id.as_deref());
    let idemp = clean_opt(input.idempotency_key.as_deref());
    let journal_id = Uuid::new_v4().to_string();
    let journal_no = format!("JRN-{}", &journal_id[..8].to_uppercase());
    let now = Utc::now().to_rfc3339();

    ctx.db.with_tx(|tx| {
        if let Some(ref key) = idemp {
            if let Some(existing_id) = tx
                .query_row(
                    "SELECT id FROM journal_entries WHERE idempotency_key = ?1",
                    rusqlite::params![key],
                    |r| r.get::<_, String>(0),
                )
                .optional()?
            {
                return fetch_journal_by_id(tx, &existing_id);
            }
        }
        if let Some(ref sid) = source_id {
            let dup_src: Option<String> = tx
                .query_row(
                    "SELECT id FROM journal_entries WHERE source_type = ?1 AND source_id = ?2 AND status != 'REVERSED'",
                    rusqlite::params![source_type, sid],
                    |r| r.get(0),
                )
                .optional()?;
            if dup_src.is_some() {
                return Err(CoreError::Conflict(format!(
                    "Duplicate journal posting blocked for {source_type}:{sid}."
                )));
            }
        }

        if post_now {
            ensure_period_open_tx(tx, &entry_date)?;
        }

        let status = if post_now { "POSTED" } else { "DRAFT" };
        let posted_by = if post_now { Some(user.user_id.as_str()) } else { None };
        let posted_at = if post_now { Some(now.as_str()) } else { None };

        tx.execute(
            "INSERT INTO journal_entries (
                id, journal_number, idempotency_key, branch_id, entry_date,
                source_type, source_id, description, status, total_debit_minor, total_credit_minor,
                created_by, posted_by, posted_at, created_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)",
            rusqlite::params![
                journal_id,
                journal_no,
                idemp,
                user.branch_id,
                entry_date,
                source_type,
                source_id,
                desc,
                status,
                total_dr,
                total_cr,
                user.user_id,
                posted_by,
                posted_at,
                now,
            ],
        )?;

        let mut debits: Vec<(&str, i64)> = Vec::new();
        let mut credits: Vec<(&str, i64)> = Vec::new();
        for (idx, line) in input.lines.iter().enumerate() {
            let acct_active: Option<i64> = tx
                .query_row(
                    "SELECT is_active FROM accounts WHERE id = ?1",
                    rusqlite::params![line.account_id],
                    |r| r.get(0),
                )
                .optional()?;
            if acct_active != Some(1) {
                return Err(CoreError::Validation(format!(
                    "Account '{}' not found or inactive.",
                    line.account_id
                )));
            }
            tx.execute(
                "INSERT INTO journal_entry_lines (
                    id, journal_entry_id, line_no, account_id, debit_minor, credit_minor, description
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                rusqlite::params![
                    Uuid::new_v4().to_string(),
                    journal_id,
                    (idx + 1) as i64,
                    line.account_id,
                    line.debit_minor,
                    line.credit_minor,
                    clean_opt(line.description.as_deref()),
                ],
            )?;
            if line.debit_minor > 0 {
                debits.push((line.account_id.as_str(), line.debit_minor));
            }
            if line.credit_minor > 0 {
                credits.push((line.account_id.as_str(), line.credit_minor));
            }
        }

        if post_now {
            post_balanced_entries_tx(
                tx,
                &journal_no,
                &entry_date,
                &debits,
                &credits,
                "journal_entry",
                &journal_id,
                &desc,
                &user.user_id,
            )?;
        }

        record_audit(
            tx,
            Some(&user.user_id),
            &user.username,
            if post_now { "JOURNAL_POSTED" } else { "JOURNAL_DRAFT_CREATED" },
            "accounting",
            Some("journal_entry"),
            Some(&journal_id),
            &format!("{} journal entry {journal_no}", if post_now { "Posted" } else { "Created draft" }),
            Some(&json!({ "totalMinor": total_dr, "entryDate": entry_date })),
        )?;

        fetch_journal_by_id(tx, &journal_id)
    })
}

pub fn post_journal_entry(ctx: &AppContext, journal_id: &str) -> CoreResult<JournalEntryDto> {
    let user = ctx
        .session
        .require_any_permission(&["accounting.journal.post", "accounting.manage"])?;
    let now = Utc::now().to_rfc3339();
    ctx.db.with_tx(|tx| {
        let j = fetch_journal_by_id(tx, journal_id)?;
        if j.status != "DRAFT" {
            return Err(CoreError::Conflict(format!(
                "Only DRAFT journals can be posted (status: {}).",
                j.status
            )));
        }
        ensure_period_open_tx(tx, &j.entry_date)?;
        if j.total_debit_minor != j.total_credit_minor || j.total_debit_minor <= 0 {
            return Err(CoreError::Validation("Journal entry is unbalanced.".to_string()));
        }

        tx.execute(
            "UPDATE journal_entries SET status = 'POSTED', posted_by = ?1, posted_at = ?2 WHERE id = ?3",
            rusqlite::params![user.user_id, now, journal_id],
        )?;

        let debits: Vec<(&str, i64)> = j
            .lines
            .iter()
            .filter(|l| l.debit_minor > 0)
            .map(|l| (l.account_id.as_str(), l.debit_minor))
            .collect();
        let credits: Vec<(&str, i64)> = j
            .lines
            .iter()
            .filter(|l| l.credit_minor > 0)
            .map(|l| (l.account_id.as_str(), l.credit_minor))
            .collect();

        post_balanced_entries_tx(
            tx,
            &j.journal_number,
            &j.entry_date,
            &debits,
            &credits,
            "journal_entry",
            journal_id,
            &j.description,
            &user.user_id,
        )?;

        record_audit(
            tx,
            Some(&user.user_id),
            &user.username,
            "JOURNAL_POSTED",
            "accounting",
            Some("journal_entry"),
            Some(journal_id),
            &format!("Posted journal entry {}", j.journal_number),
            None,
        )?;

        fetch_journal_by_id(tx, journal_id)
    })
}

pub fn reverse_journal_entry(
    ctx: &AppContext,
    journal_id: &str,
    reason: &str,
) -> CoreResult<JournalEntryDto> {
    let user = ctx
        .session
        .require_any_permission(&["accounting.journal.reverse", "accounting.manage"])?;
    let clean_reason = reason.trim();
    if clean_reason.len() < 3 {
        return Err(CoreError::Validation(
            "Reversal reason (at least 3 characters) is required.".to_string(),
        ));
    }
    let (today, _) = { let conn = ctx.db.lock_conn()?; business_today_and_warning(&conn) };
    let rev_date = today.format("%Y-%m-%d").to_string();
    let rev_id = Uuid::new_v4().to_string();
    let rev_no = format!("JREV-{}", &rev_id[..8].to_uppercase());
    let now = Utc::now().to_rfc3339();

    ctx.db.with_tx(|tx| {
        let orig = fetch_journal_by_id(tx, journal_id)?;
        if orig.status != "POSTED" {
            return Err(CoreError::Conflict(format!(
                "Only POSTED journal entries can be reversed (status: {}).",
                orig.status
            )));
        }
        ensure_period_open_tx(tx, &rev_date)?;

        let rev_desc = format!("Reversal of {}: {}", orig.journal_number, clean_reason);
        tx.execute(
            "INSERT INTO journal_entries (
                id, journal_number, branch_id, entry_date, source_type, source_id,
                description, status, total_debit_minor, total_credit_minor, reversal_of_id,
                created_by, posted_by, posted_at, created_at
             ) VALUES (?1, ?2, ?3, ?4, 'REVERSAL', ?5, ?6, 'POSTED', ?7, ?8, ?5, ?9, ?9, ?10, ?10)",
            rusqlite::params![
                rev_id,
                rev_no,
                orig.branch_id,
                rev_date,
                journal_id,
                rev_desc,
                orig.total_credit_minor,
                orig.total_debit_minor,
                user.user_id,
                now,
            ],
        )?;

        let mut debits: Vec<(&str, i64)> = Vec::new();
        let mut credits: Vec<(&str, i64)> = Vec::new();
        for l in &orig.lines {
            tx.execute(
                "INSERT INTO journal_entry_lines (
                    id, journal_entry_id, line_no, account_id, debit_minor, credit_minor, description
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                rusqlite::params![
                    Uuid::new_v4().to_string(),
                    rev_id,
                    l.line_no,
                    l.account_id,
                    l.credit_minor,
                    l.debit_minor,
                    l.description,
                ],
            )?;
            if l.credit_minor > 0 {
                debits.push((l.account_id.as_str(), l.credit_minor));
            }
            if l.debit_minor > 0 {
                credits.push((l.account_id.as_str(), l.debit_minor));
            }
        }

        tx.execute(
            "UPDATE journal_entries SET status = 'REVERSED', reversed_by_id = ?1 WHERE id = ?2",
            rusqlite::params![rev_id, journal_id],
        )?;

        post_balanced_entries_tx(
            tx,
            &rev_no,
            &rev_date,
            &debits,
            &credits,
            "journal_reversal",
            &rev_id,
            &rev_desc,
            &user.user_id,
        )?;

        record_audit(
            tx,
            Some(&user.user_id),
            &user.username,
            "JOURNAL_REVERSED",
            "accounting",
            Some("journal_entry"),
            Some(journal_id),
            &format!("Reversed journal {} via {}", orig.journal_number, rev_no),
            Some(&json!({ "reason": clean_reason })),
        )?;

        fetch_journal_by_id(tx, &rev_id)
    })
}

// ---------------------------------------------------------------------------
// Expenses
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExpenseCategoryDto {
    pub id: String,
    pub name: String,
    pub description: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExpenseDto {
    pub id: String,
    pub expense_no: String,
    pub branch_id: String,
    pub category_id: String,
    pub category_name: String,
    pub account_id: String,
    pub account_name: String,
    pub cash_session_id: Option<String>,
    pub payment_method: String,
    pub amount_minor: i64,
    pub expense_date: String,
    pub vendor_name: Option<String>,
    pub reference_no: Option<String>,
    pub notes: Option<String>,
    pub status: String,
    pub approved_by_username: Option<String>,
    pub approved_at: Option<String>,
    pub reversal_reason: Option<String>,
    pub created_by_username: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateExpenseInput {
    pub category_id: String,
    pub account_id: Option<String>,
    pub payment_method: String, // CASH | BANK | CARD | OTHER
    pub amount_minor: i64,
    pub expense_date: Option<String>,
    pub vendor_name: Option<String>,
    pub reference_no: Option<String>,
    pub notes: Option<String>,
}

pub fn list_expense_categories(ctx: &AppContext) -> CoreResult<Vec<ExpenseCategoryDto>> {
    ctx.session.require_any_permission(&[
        "accounting.view",
        "accounting.expense.create",
        "accounting.manage",
    ])?;
    let conn = ctx.db.lock_conn()?;
    let mut stmt = conn.prepare(
        "SELECT id, name, description FROM expense_categories WHERE is_active = 1 ORDER BY name ASC",
    )?;
    let rows = stmt
        .query_map([], |r| {
            Ok(ExpenseCategoryDto {
                id: r.get(0)?,
                name: r.get(1)?,
                description: r.get(2)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}

fn fetch_expense_by_id(conn: &rusqlite::Connection, id: &str) -> CoreResult<ExpenseDto> {
    conn.query_row(
        "SELECT e.id, e.expense_no, e.branch_id, e.category_id, ec.name,
                e.account_id, a.name, e.cash_session_id, e.payment_method, e.amount_minor,
                e.expense_date, e.vendor_name, e.reference_no, e.notes, e.status,
                ua.username, e.approved_at, e.reversal_reason, uc.username, e.created_at
         FROM expenses e
         JOIN expense_categories ec ON ec.id = e.category_id
         JOIN accounts a ON a.id = e.account_id
         JOIN users uc ON uc.id = e.created_by
         LEFT JOIN users ua ON ua.id = e.approved_by
         WHERE e.id = ?1",
        rusqlite::params![id],
        |r| {
            Ok(ExpenseDto {
                id: r.get(0)?,
                expense_no: r.get(1)?,
                branch_id: r.get(2)?,
                category_id: r.get(3)?,
                category_name: r.get(4)?,
                account_id: r.get(5)?,
                account_name: r.get(6)?,
                cash_session_id: r.get(7)?,
                payment_method: r.get(8)?,
                amount_minor: r.get(9)?,
                expense_date: r.get(10)?,
                vendor_name: r.get(11)?,
                reference_no: r.get(12)?,
                notes: r.get(13)?,
                status: r.get(14)?,
                approved_by_username: r.get(15)?,
                approved_at: r.get(16)?,
                reversal_reason: r.get(17)?,
                created_by_username: r.get(18)?,
                created_at: r.get(19)?,
            })
        },
    )
    .optional()?
    .ok_or_else(|| CoreError::NotFound("Expense not found".to_string()))
}

pub fn list_expenses(ctx: &AppContext) -> CoreResult<Vec<ExpenseDto>> {
    ctx.session.require_any_permission(&[
        "accounting.view",
        "accounting.reports.view",
        "accounting.manage",
    ])?;
    let conn = ctx.db.lock_conn()?;
    let mut stmt = conn.prepare(
        "SELECT id FROM expenses ORDER BY expense_date DESC, created_at DESC LIMIT 300",
    )?;
    let ids = stmt
        .query_map([], |r| r.get::<_, String>(0))?
        .collect::<Result<Vec<_>, _>>()?;
    ids.into_iter()
        .map(|id| fetch_expense_by_id(&conn, &id))
        .collect()
}

pub fn create_expense(ctx: &AppContext, input: CreateExpenseInput) -> CoreResult<ExpenseDto> {
    let user = ctx
        .session
        .require_any_permission(&["accounting.expense.create", "accounting.manage"])?;
    if input.amount_minor <= 0 {
        return Err(CoreError::Validation(
            "Expense amount must be positive.".to_string(),
        ));
    }
    let method = input.payment_method.trim().to_uppercase();
    if !matches!(method.as_str(), "CASH" | "BANK" | "CARD" | "OTHER") {
        return Err(CoreError::Validation(format!(
            "Unsupported payment method '{method}'."
        )));
    }
    let account_id = clean_opt(input.account_id.as_deref()).unwrap_or_else(|| "acct-opex".to_string());
    let (today, _) = { let conn = ctx.db.lock_conn()?; business_today_and_warning(&conn) };
    let exp_date = clean_opt(input.expense_date.as_deref())
        .unwrap_or_else(|| today.format("%Y-%m-%d").to_string());
    let exp_id = Uuid::new_v4().to_string();
    let exp_no = format!("EXP-{}", &exp_id[..8].to_uppercase());
    let now = Utc::now().to_rfc3339();

    ctx.db.with_tx(|tx| {
        ensure_period_open_tx(tx, &exp_date)?;
        let cat_name: String = tx
            .query_row(
                "SELECT name FROM expense_categories WHERE id = ?1 AND is_active = 1",
                rusqlite::params![input.category_id],
                |r| r.get(0),
            )
            .optional()?
            .ok_or_else(|| CoreError::NotFound("Expense category not found".to_string()))?;

        let open_cash_session_id: Option<String> = if method == "CASH" {
            tx.query_row(
                "SELECT cs.id FROM cash_sessions cs
                 JOIN cash_registers cr ON cr.id = cs.register_id
                 WHERE cr.branch_id = ?1 AND cs.status = 'OPEN'
                 ORDER BY cs.opened_at DESC LIMIT 1",
                rusqlite::params![user.branch_id],
                |r| r.get(0),
            )
            .optional()?
        } else {
            None
        };

        tx.execute(
            "INSERT INTO expenses (
                id, expense_no, branch_id, category_id, account_id, cash_session_id,
                payment_method, amount_minor, expense_date, vendor_name, reference_no,
                notes, status, created_by, created_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, 'POSTED', ?13, ?14)",
            rusqlite::params![
                exp_id,
                exp_no,
                user.branch_id,
                input.category_id,
                account_id,
                open_cash_session_id,
                method,
                input.amount_minor,
                exp_date,
                clean_opt(input.vendor_name.as_deref()),
                clean_opt(input.reference_no.as_deref()),
                clean_opt(input.notes.as_deref()),
                user.user_id,
                now,
            ],
        )?;

        let credit_acct = if method == "CASH" { "acct-cash" } else { "acct-bank" };
        post_balanced_entries_tx(
            tx,
            &exp_no,
            &exp_date,
            &[(&account_id, input.amount_minor)],
            &[(credit_acct, input.amount_minor)],
            "expense",
            &exp_id,
            &format!("Expense {exp_no} ({cat_name})"),
            &user.user_id,
        )?;

        record_audit(
            tx,
            Some(&user.user_id),
            &user.username,
            "EXPENSE_CREATED",
            "accounting",
            Some("expense"),
            Some(&exp_id),
            &format!("Recorded expense {exp_no} ({cat_name})"),
            Some(&json!({ "amountMinor": input.amount_minor, "method": method })),
        )?;

        fetch_expense_by_id(tx, &exp_id)
    })
}

pub fn approve_expense(ctx: &AppContext, expense_id: &str) -> CoreResult<ExpenseDto> {
    let user = ctx
        .session
        .require_any_permission(&["accounting.expense.approve", "accounting.manage"])?;
    let now = Utc::now().to_rfc3339();
    ctx.db.with_tx(|tx| {
        let exp = fetch_expense_by_id(tx, expense_id)?;
        if exp.status == "REVERSED" {
            return Err(CoreError::Conflict("Reversed expense cannot be approved.".to_string()));
        }
        tx.execute(
            "UPDATE expenses SET status = 'APPROVED', approved_by = ?1, approved_at = ?2 WHERE id = ?3",
            rusqlite::params![user.user_id, now, expense_id],
        )?;
        record_audit(
            tx,
            Some(&user.user_id),
            &user.username,
            "EXPENSE_APPROVED",
            "accounting",
            Some("expense"),
            Some(expense_id),
            &format!("Approved expense {}", exp.expense_no),
            None,
        )?;
        fetch_expense_by_id(tx, expense_id)
    })
}

pub fn reverse_expense(
    ctx: &AppContext,
    expense_id: &str,
    reason: &str,
) -> CoreResult<ExpenseDto> {
    let user = ctx.session.require_any_permission(&[
        "accounting.expense.approve",
        "accounting.journal.reverse",
        "accounting.manage",
    ])?;
    let clean_reason = reason.trim();
    if clean_reason.len() < 3 {
        return Err(CoreError::Validation(
            "Reversal reason (at least 3 characters) is required.".to_string(),
        ));
    }
    let (today, _) = { let conn = ctx.db.lock_conn()?; business_today_and_warning(&conn) };
    let rev_date = today.format("%Y-%m-%d").to_string();
    let now = Utc::now().to_rfc3339();

    ctx.db.with_tx(|tx| {
        let exp = fetch_expense_by_id(tx, expense_id)?;
        if exp.status == "REVERSED" {
            return Err(CoreError::Conflict("Expense is already reversed.".to_string()));
        }
        ensure_period_open_tx(tx, &rev_date)?;

        tx.execute(
            "UPDATE expenses
             SET status = 'REVERSED', reversed_by = ?1, reversed_at = ?2, reversal_reason = ?3
             WHERE id = ?4",
            rusqlite::params![user.user_id, now, clean_reason, expense_id],
        )?;

        let debit_acct = if exp.payment_method == "CASH" {
            "acct-cash"
        } else {
            "acct-bank"
        };
        post_balanced_entries_tx(
            tx,
            &format!("REV-{}", exp.expense_no),
            &rev_date,
            &[(debit_acct, exp.amount_minor)],
            &[(&exp.account_id, exp.amount_minor)],
            "expense_reversal",
            expense_id,
            &format!("Reversal of expense {}: {}", exp.expense_no, clean_reason),
            &user.user_id,
        )?;

        record_audit(
            tx,
            Some(&user.user_id),
            &user.username,
            "EXPENSE_REVERSED",
            "accounting",
            Some("expense"),
            Some(expense_id),
            &format!("Reversed expense {}", exp.expense_no),
            Some(&json!({ "reason": clean_reason, "amountMinor": exp.amount_minor })),
        )?;

        fetch_expense_by_id(tx, expense_id)
    })
}

// ---------------------------------------------------------------------------
// Financial Reports
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TrialBalanceRowDto {
    pub account_id: String,
    pub account_code: String,
    pub account_name: String,
    pub account_type: String,
    pub opening_debit_minor: i64,
    pub opening_credit_minor: i64,
    pub period_debit_minor: i64,
    pub period_credit_minor: i64,
    pub closing_debit_minor: i64,
    pub closing_credit_minor: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TrialBalanceDto {
    pub date_from: Option<String>,
    pub date_to: Option<String>,
    pub rows: Vec<TrialBalanceRowDto>,
    pub total_period_debit_minor: i64,
    pub total_period_credit_minor: i64,
    pub total_closing_debit_minor: i64,
    pub total_closing_credit_minor: i64,
    pub reconciles: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfitAndLossDto {
    pub date_from: Option<String>,
    pub date_to: Option<String>,
    pub sales_revenue_minor: i64,
    pub sales_returns_minor: i64,
    pub net_revenue_minor: i64,
    pub cogs_minor: i64,
    pub gross_profit_minor: i64,
    pub operating_expenses_minor: i64,
    pub other_income_minor: i64,
    pub net_profit_minor: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BalanceSheetLineDto {
    pub account_code: String,
    pub account_name: String,
    pub balance_minor: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BalanceSheetDto {
    pub as_of_date: Option<String>,
    pub assets: Vec<BalanceSheetLineDto>,
    pub liabilities: Vec<BalanceSheetLineDto>,
    pub equity: Vec<BalanceSheetLineDto>,
    pub retained_earnings_minor: i64,
    pub total_assets_minor: i64,
    pub total_liabilities_minor: i64,
    pub total_equity_minor: i64,
    pub equation_balances: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GeneralLedgerRowDto {
    pub id: String,
    pub txn_number: String,
    pub txn_date: String,
    pub reference_type: String,
    pub reference_id: String,
    pub description: String,
    pub debit_minor: i64,
    pub credit_minor: i64,
    pub running_balance_minor: i64,
    pub created_by_username: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ArAgingRowDto {
    pub customer_id: String,
    pub customer_code: String,
    pub customer_name: String,
    pub outstanding_minor: i64,
    pub current_minor: i64,
    pub days_1_30_minor: i64,
    pub days_31_60_minor: i64,
    pub days_61_90_minor: i64,
    pub over_90_minor: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ArAgingReportDto {
    pub as_of_date: String,
    pub rows: Vec<ArAgingRowDto>,
    pub total_outstanding_minor: i64,
    pub gl_ar_balance_minor: i64,
    pub reconciles_with_gl: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ApSummaryRowDto {
    pub supplier_id: String,
    pub supplier_code: String,
    pub supplier_name: String,
    pub outstanding_minor: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ApSummaryReportDto {
    pub rows: Vec<ApSummaryRowDto>,
    pub total_payable_minor: i64,
    pub gl_ap_balance_minor: i64,
    pub reconciles_with_gl: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CashBankSummaryDto {
    pub cash_inflow_minor: i64,
    pub cash_outflow_minor: i64,
    pub cash_balance_minor: i64,
    pub bank_inflow_minor: i64,
    pub bank_outflow_minor: i64,
    pub bank_balance_minor: i64,
    pub total_liquid_minor: i64,
}

fn require_report_perm(ctx: &AppContext) -> CoreResult<()> {
    ctx.session.require_any_permission(&[
        "accounting.reports.view",
        "accounting.view",
        "reports.view",
    ])?;
    Ok(())
}

pub fn get_trial_balance(
    ctx: &AppContext,
    date_from: Option<&str>,
    date_to: Option<&str>,
) -> CoreResult<TrialBalanceDto> {
    require_report_perm(ctx)?;
    let df = clean_opt(date_from);
    let dt = clean_opt(date_to);
    let conn = ctx.db.lock_conn()?;
    let mut stmt = conn.prepare(
        "SELECT a.id, a.code, a.name, a.account_type,
                COALESCE(SUM(CASE WHEN (?1 IS NOT NULL AND ft.txn_date < ?1) AND ft.entry_type='DEBIT' THEN ft.amount_minor ELSE 0 END), 0),
                COALESCE(SUM(CASE WHEN (?1 IS NOT NULL AND ft.txn_date < ?1) AND ft.entry_type='CREDIT' THEN ft.amount_minor ELSE 0 END), 0),
                COALESCE(SUM(CASE WHEN (?1 IS NULL OR ft.txn_date >= ?1) AND (?2 IS NULL OR ft.txn_date <= ?2) AND ft.entry_type='DEBIT' THEN ft.amount_minor ELSE 0 END), 0),
                COALESCE(SUM(CASE WHEN (?1 IS NULL OR ft.txn_date >= ?1) AND (?2 IS NULL OR ft.txn_date <= ?2) AND ft.entry_type='CREDIT' THEN ft.amount_minor ELSE 0 END), 0)
         FROM accounts a
         LEFT JOIN financial_transactions ft ON ft.account_id = a.id
         GROUP BY a.id
         ORDER BY a.code ASC",
    )?;
    let raw_rows = stmt
        .query_map(rusqlite::params![df, dt], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, i64>(4)?,
                r.get::<_, i64>(5)?,
                r.get::<_, i64>(6)?,
                r.get::<_, i64>(7)?,
            ))
        })?
        .collect::<Result<Vec<_>, _>>()?;

    let mut rows = Vec::new();
    let mut tot_p_dr = 0_i64;
    let mut tot_p_cr = 0_i64;
    let mut tot_c_dr = 0_i64;
    let mut tot_c_cr = 0_i64;

    for (id, code, name, acct_type, op_dr_raw, op_cr_raw, p_dr, p_cr) in raw_rows {
        let op_net = op_dr_raw - op_cr_raw;
        let (op_dr, op_cr) = if op_net >= 0 { (op_net, 0) } else { (0, -op_net) };
        let cl_net = (op_dr - op_cr) + (p_dr - p_cr);
        let (cl_dr, cl_cr) = if cl_net >= 0 { (cl_net, 0) } else { (0, -cl_net) };
        tot_p_dr += p_dr;
        tot_p_cr += p_cr;
        tot_c_dr += cl_dr;
        tot_c_cr += cl_cr;
        rows.push(TrialBalanceRowDto {
            account_id: id,
            account_code: code,
            account_name: name,
            account_type: acct_type,
            opening_debit_minor: op_dr,
            opening_credit_minor: op_cr,
            period_debit_minor: p_dr,
            period_credit_minor: p_cr,
            closing_debit_minor: cl_dr,
            closing_credit_minor: cl_cr,
        });
    }

    Ok(TrialBalanceDto {
        date_from: df,
        date_to: dt,
        rows,
        total_period_debit_minor: tot_p_dr,
        total_period_credit_minor: tot_p_cr,
        total_closing_debit_minor: tot_c_dr,
        total_closing_credit_minor: tot_c_cr,
        reconciles: tot_p_dr == tot_p_cr && tot_c_dr == tot_c_cr,
    })
}

pub fn get_profit_and_loss(
    ctx: &AppContext,
    date_from: Option<&str>,
    date_to: Option<&str>,
) -> CoreResult<ProfitAndLossDto> {
    require_report_perm(ctx)?;
    let df = clean_opt(date_from);
    let dt = clean_opt(date_to);
    let conn = ctx.db.lock_conn()?;
    let acct_net = |code: &str, credit_normal: bool| -> CoreResult<i64> {
        conn.query_row(
            "SELECT COALESCE(SUM(
                CASE WHEN ft.entry_type='CREDIT' THEN ft.amount_minor ELSE -ft.amount_minor END
             ), 0)
             FROM financial_transactions ft
             JOIN accounts a ON a.id = ft.account_id
             WHERE a.code = ?1
               AND (?2 IS NULL OR ft.txn_date >= ?2)
               AND (?3 IS NULL OR ft.txn_date <= ?3)",
            rusqlite::params![code, df, dt],
            |r| {
                let cr_minus_dr: i64 = r.get(0)?;
                Ok(if credit_normal { cr_minus_dr } else { -cr_minus_dr })
            },
        )
        .map_err(Into::into)
    };

    let sales_revenue_minor = acct_net("4010", true)?;
    // Sales returns are debited to 4020 (contra-revenue)
    let sales_returns_minor = acct_net("4020", false)?;
    let net_revenue_minor = sales_revenue_minor - sales_returns_minor;
    let cogs_minor = acct_net("5010", false)?;
    let gross_profit_minor = net_revenue_minor - cogs_minor;

    // Sum all EXPENSE accounts except 5010 (COGS)
    let operating_expenses_minor: i64 = conn.query_row(
        "SELECT COALESCE(SUM(
            CASE WHEN ft.entry_type='DEBIT' THEN ft.amount_minor ELSE -ft.amount_minor END
         ), 0)
         FROM financial_transactions ft
         JOIN accounts a ON a.id = ft.account_id
         WHERE a.account_type = 'EXPENSE' AND a.code != '5010'
           AND (?1 IS NULL OR ft.txn_date >= ?1)
           AND (?2 IS NULL OR ft.txn_date <= ?2)",
        rusqlite::params![df, dt],
        |r| r.get(0),
    )?;

    // Other revenue accounts (excluding 4010 and 4020)
    let other_income_minor: i64 = conn.query_row(
        "SELECT COALESCE(SUM(
            CASE WHEN ft.entry_type='CREDIT' THEN ft.amount_minor ELSE -ft.amount_minor END
         ), 0)
         FROM financial_transactions ft
         JOIN accounts a ON a.id = ft.account_id
         WHERE a.account_type = 'REVENUE' AND a.code NOT IN ('4010', '4020')
           AND (?1 IS NULL OR ft.txn_date >= ?1)
           AND (?2 IS NULL OR ft.txn_date <= ?2)",
        rusqlite::params![df, dt],
        |r| r.get(0),
    )?;

    let net_profit_minor = gross_profit_minor - operating_expenses_minor + other_income_minor;

    Ok(ProfitAndLossDto {
        date_from: df,
        date_to: dt,
        sales_revenue_minor,
        sales_returns_minor,
        net_revenue_minor,
        cogs_minor,
        gross_profit_minor,
        operating_expenses_minor,
        other_income_minor,
        net_profit_minor,
    })
}

pub fn get_balance_sheet(
    ctx: &AppContext,
    as_of_date: Option<&str>,
) -> CoreResult<BalanceSheetDto> {
    require_report_perm(ctx)?;
    let as_of = clean_opt(as_of_date);
    let conn = ctx.db.lock_conn()?;
    let mut stmt = conn.prepare(
        "SELECT a.code, a.name, a.account_type,
                COALESCE(SUM(CASE WHEN ft.entry_type='DEBIT' THEN ft.amount_minor ELSE -ft.amount_minor END), 0)
         FROM accounts a
         LEFT JOIN financial_transactions ft ON ft.account_id = a.id
           AND (?1 IS NULL OR ft.txn_date <= ?1)
         GROUP BY a.id
         ORDER BY a.code ASC",
    )?;
    let raw = stmt
        .query_map(rusqlite::params![as_of], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, i64>(3)?,
            ))
        })?
        .collect::<Result<Vec<_>, _>>()?;

    let mut assets = Vec::new();
    let mut liabilities = Vec::new();
    let mut equity = Vec::new();
    let mut total_assets = 0_i64;
    let mut total_liabilities = 0_i64;
    let mut total_equity_accounts = 0_i64;
    let mut retained_earnings = 0_i64;

    for (code, name, acct_type, dr_minus_cr) in raw {
        match acct_type.as_str() {
            "ASSET" => {
                total_assets += dr_minus_cr;
                assets.push(BalanceSheetLineDto {
                    account_code: code,
                    account_name: name,
                    balance_minor: dr_minus_cr,
                });
            }
            "LIABILITY" => {
                let bal = -dr_minus_cr;
                total_liabilities += bal;
                liabilities.push(BalanceSheetLineDto {
                    account_code: code,
                    account_name: name,
                    balance_minor: bal,
                });
            }
            "EQUITY" => {
                let bal = -dr_minus_cr;
                total_equity_accounts += bal;
                equity.push(BalanceSheetLineDto {
                    account_code: code,
                    account_name: name,
                    balance_minor: bal,
                });
            }
            "REVENUE" | "EXPENSE" => {
                // Revenue has credit-normal (-dr_minus_cr > 0), Expense has debit-normal (-dr_minus_cr < 0)
                retained_earnings += -dr_minus_cr;
            }
            _ => {}
        }
    }

    let total_equity = total_equity_accounts + retained_earnings;
    Ok(BalanceSheetDto {
        as_of_date: as_of,
        assets,
        liabilities,
        equity,
        retained_earnings_minor: retained_earnings,
        total_assets_minor: total_assets,
        total_liabilities_minor: total_liabilities,
        total_equity_minor: total_equity,
        equation_balances: total_assets == (total_liabilities + total_equity),
    })
}

pub fn get_general_ledger(
    ctx: &AppContext,
    account_id: &str,
    date_from: Option<&str>,
    date_to: Option<&str>,
) -> CoreResult<Vec<GeneralLedgerRowDto>> {
    require_report_perm(ctx)?;
    let df = clean_opt(date_from);
    let dt = clean_opt(date_to);
    let conn = ctx.db.lock_conn()?;
    let acct_type: String = conn
        .query_row(
            "SELECT account_type FROM accounts WHERE id = ?1",
            rusqlite::params![account_id],
            |r| r.get(0),
        )
        .optional()?
        .ok_or_else(|| CoreError::NotFound("Account not found".to_string()))?;
    let debit_normal = matches!(acct_type.as_str(), "ASSET" | "EXPENSE");

    let mut stmt = conn.prepare(
        "SELECT ft.id, ft.txn_number, ft.txn_date, ft.reference_type, ft.reference_id,
                ft.description, ft.entry_type, ft.amount_minor, u.username
         FROM financial_transactions ft
         JOIN users u ON u.id = ft.created_by
         WHERE ft.account_id = ?1
           AND (?2 IS NULL OR ft.txn_date >= ?2)
           AND (?3 IS NULL OR ft.txn_date <= ?3)
         ORDER BY ft.txn_date ASC, ft.created_at ASC, ft.rowid ASC",
    )?;
    let raw = stmt
        .query_map(rusqlite::params![account_id, df, dt], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, String>(4)?,
                r.get::<_, String>(5)?,
                r.get::<_, String>(6)?,
                r.get::<_, i64>(7)?,
                r.get::<_, String>(8)?,
            ))
        })?
        .collect::<Result<Vec<_>, _>>()?;

    let mut running = 0_i64;
    let mut out = Vec::with_capacity(raw.len());
    for (id, txn_number, txn_date, reference_type, reference_id, description, entry_type, amt, username) in raw {
        let (dr, cr) = if entry_type == "DEBIT" { (amt, 0) } else { (0, amt) };
        running += if debit_normal { dr - cr } else { cr - dr };
        out.push(GeneralLedgerRowDto {
            id,
            txn_number,
            txn_date,
            reference_type,
            reference_id,
            description,
            debit_minor: dr,
            credit_minor: cr,
            running_balance_minor: running,
            created_by_username: username,
        });
    }
    Ok(out)
}

pub fn get_ar_aging(
    ctx: &AppContext,
    as_of_date: Option<&str>,
) -> CoreResult<ArAgingReportDto> {
    require_report_perm(ctx)?;
    let conn = ctx.db.lock_conn()?;
    let (today, _) = business_today_and_warning(&conn);
    let as_of = clean_opt(as_of_date)
        .and_then(|s| NaiveDate::parse_from_str(&s, "%Y-%m-%d").ok())
        .unwrap_or(today);
    let as_of_str = as_of.format("%Y-%m-%d").to_string();

    let mut c_stmt = conn.prepare(
        "SELECT c.id, c.code, c.name,
                COALESCE((
                    SELECT cl.balance_after_minor FROM customer_ledger cl
                    WHERE cl.customer_id = c.id ORDER BY cl.created_at DESC, cl.rowid DESC LIMIT 1
                ), c.opening_balance_minor) AS bal
         FROM customers c
         WHERE c.is_walk_in = 0
         ORDER BY c.name ASC",
    )?;
    let customers = c_stmt
        .query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, i64>(3)?,
            ))
        })?
        .collect::<Result<Vec<_>, _>>()?;

    let mut rows = Vec::new();
    let mut total_out = 0_i64;

    for (cid, code, name, ledger_bal) in customers {
        if ledger_bal <= 0 {
            continue;
        }
        total_out += ledger_bal;

        let mut s_stmt = conn.prepare(
            "SELECT sale_date, balance_due_minor FROM sales
             WHERE customer_id = ?1 AND balance_due_minor > 0 AND status NOT IN ('HELD', 'VOIDED')",
        )?;
        let unpaid = s_stmt
            .query_map(rusqlite::params![cid], |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?))
            })?
            .collect::<Result<Vec<_>, _>>()?;

        let mut current = 0_i64;
        let mut d1_30 = 0_i64;
        let mut d31_60 = 0_i64;
        let mut d61_90 = 0_i64;
        let mut over_90 = 0_i64;
        let mut allocated = 0_i64;

        for (sdate, due) in unpaid {
            let age_days = NaiveDate::parse_from_str(&sdate, "%Y-%m-%d")
                .map(|d| (as_of - d).num_days())
                .unwrap_or(0);
            allocated += due;
            if age_days <= 0 {
                current += due;
            } else if age_days <= 30 {
                d1_30 += due;
            } else if age_days <= 60 {
                d31_60 += due;
            } else if age_days <= 90 {
                d61_90 += due;
            } else {
                over_90 += due;
            }
        }
        if ledger_bal > allocated {
            current += ledger_bal - allocated;
        }

        rows.push(ArAgingRowDto {
            customer_id: cid,
            customer_code: code,
            customer_name: name,
            outstanding_minor: ledger_bal,
            current_minor: current,
            days_1_30_minor: d1_30,
            days_31_60_minor: d31_60,
            days_61_90_minor: d61_90,
            over_90_minor: over_90,
        });
    }

    let gl_ar: i64 = conn.query_row(
        "SELECT COALESCE(SUM(CASE WHEN entry_type='DEBIT' THEN amount_minor ELSE -amount_minor END), 0)
         FROM financial_transactions WHERE account_id = 'acct-ar'",
        [],
        |r| r.get(0),
    )?;

    Ok(ArAgingReportDto {
        as_of_date: as_of_str,
        rows,
        total_outstanding_minor: total_out,
        gl_ar_balance_minor: gl_ar,
        reconciles_with_gl: total_out == gl_ar,
    })
}

pub fn get_ap_summary(ctx: &AppContext) -> CoreResult<ApSummaryReportDto> {
    require_report_perm(ctx)?;
    let conn = ctx.db.lock_conn()?;
    // Reads existing Phase 4 supplier_ledger directly (single AP source of truth)
    let mut stmt = conn.prepare(
        "SELECT s.id, s.code, s.name,
                COALESCE((
                    SELECT sl.balance_after_minor FROM supplier_ledger sl
                    WHERE sl.supplier_id = s.id ORDER BY sl.created_at DESC, sl.rowid DESC LIMIT 1
                ), s.opening_balance_minor) AS bal
         FROM suppliers s
         ORDER BY s.name ASC",
    )?;
    let raw = stmt
        .query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, i64>(3)?,
            ))
        })?
        .collect::<Result<Vec<_>, _>>()?;

    let mut rows = Vec::new();
    let mut total = 0_i64;
    for (id, code, name, bal) in raw {
        if bal != 0 {
            total += bal;
            rows.push(ApSummaryRowDto {
                supplier_id: id,
                supplier_code: code,
                supplier_name: name,
                outstanding_minor: bal,
            });
        }
    }

    let gl_ap: i64 = conn.query_row(
        "SELECT COALESCE(SUM(CASE WHEN entry_type='CREDIT' THEN amount_minor ELSE -amount_minor END), 0)
         FROM financial_transactions WHERE account_id = 'acct-ap'",
        [],
        |r| r.get(0),
    )?;

    Ok(ApSummaryReportDto {
        rows,
        total_payable_minor: total,
        gl_ap_balance_minor: gl_ap,
        reconciles_with_gl: total == gl_ap,
    })
}

pub fn get_cash_and_bank_summary(
    ctx: &AppContext,
    date_from: Option<&str>,
    date_to: Option<&str>,
) -> CoreResult<CashBankSummaryDto> {
    require_report_perm(ctx)?;
    let df = clean_opt(date_from);
    let dt = clean_opt(date_to);
    let conn = ctx.db.lock_conn()?;
    let flow = |acct_id: &str| -> CoreResult<(i64, i64)> {
        conn.query_row(
            "SELECT
                COALESCE(SUM(CASE WHEN entry_type='DEBIT' THEN amount_minor ELSE 0 END), 0),
                COALESCE(SUM(CASE WHEN entry_type='CREDIT' THEN amount_minor ELSE 0 END), 0)
             FROM financial_transactions
             WHERE account_id = ?1
               AND (?2 IS NULL OR txn_date >= ?2)
               AND (?3 IS NULL OR txn_date <= ?3)",
            rusqlite::params![acct_id, df, dt],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .map_err(Into::into)
    };
    let (cash_in, cash_out) = flow("acct-cash")?;
    let (bank_in, bank_out) = flow("acct-bank")?;
    let cash_bal = cash_in - cash_out;
    let bank_bal = bank_in - bank_out;
    Ok(CashBankSummaryDto {
        cash_inflow_minor: cash_in,
        cash_outflow_minor: cash_out,
        cash_balance_minor: cash_bal,
        bank_inflow_minor: bank_in,
        bank_outflow_minor: bank_out,
        bank_balance_minor: bank_bal,
        total_liquid_minor: cash_bal + bank_bal,
    })
}
