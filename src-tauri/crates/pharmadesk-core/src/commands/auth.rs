use std::collections::HashSet;

use chrono::{DateTime, Duration, Utc};
use rusqlite::OptionalExtension;
use serde::{Deserialize, Serialize};
use serde_json::json;
use uuid::Uuid;

use crate::audit::record_audit;
use crate::error::{CoreError, CoreResult};
use crate::security::{hash_password, verify_password, ActiveSession, SessionUser};
use crate::AppContext;

const MAX_FAILED_ATTEMPTS: i64 = 5;
const LOCKOUT_MINUTES: i64 = 5;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PharmacyProfileDto {
    pub id: String,
    pub name: String,
    pub owner_name: Option<String>,
    pub phone: Option<String>,
    pub address: Option<String>,
    pub license_no: Option<String>,
    pub currency_code: String,
    pub currency_symbol: String,
    pub timezone: String,
    pub inactivity_lock_minutes: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemHealthDto {
    pub integrity_ok: bool,
    pub integrity_message: String,
    pub schema_version: i64,
    pub db_size_bytes: u64,
    pub db_path: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BootstrapStateDto {
    pub needs_setup: bool,
    pub pharmacy: Option<PharmacyProfileDto>,
    pub session: Option<SessionUser>,
    pub health: SystemHealthDto,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InitializeSetupInput {
    pub pharmacy_name: String,
    pub owner_name: String,
    pub pharmacy_phone: Option<String>,
    pub pharmacy_address: Option<String>,
    pub license_no: Option<String>,
    pub currency_code: Option<String>,
    pub currency_symbol: Option<String>,
    pub timezone: Option<String>,
    pub admin_full_name: String,
    pub admin_username: String,
    pub admin_password: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LoginInput {
    pub username: String,
    pub password: String,
}

fn read_pharmacy_profile(conn: &rusqlite::Connection) -> CoreResult<Option<PharmacyProfileDto>> {
    conn.query_row(
        "SELECT p.id, p.name, p.owner_name, p.phone, p.address, p.license_no,
                s.currency_code, s.currency_symbol, s.timezone, s.inactivity_lock_minutes
         FROM pharmacies p
         JOIN pharmacy_settings s ON s.pharmacy_id = p.id
         WHERE p.is_active = 1
         ORDER BY p.created_at ASC
         LIMIT 1",
        [],
        |row| {
            Ok(PharmacyProfileDto {
                id: row.get(0)?,
                name: row.get(1)?,
                owner_name: row.get(2)?,
                phone: row.get(3)?,
                address: row.get(4)?,
                license_no: row.get(5)?,
                currency_code: row.get(6)?,
                currency_symbol: row.get(7)?,
                timezone: row.get(8)?,
                inactivity_lock_minutes: row.get(9)?,
            })
        },
    )
    .optional()
    .map_err(CoreError::from)
}

pub fn get_system_health(ctx: &AppContext) -> CoreResult<SystemHealthDto> {
    let (integrity_ok, integrity_message) = ctx.db.integrity_check()?;
    let schema_version = ctx.db.schema_version()?;
    let (db_size_bytes, db_path) = match ctx.db.db_path() {
        Some(path) => {
            let size = std::fs::metadata(path).map(|m| m.len()).unwrap_or(0);
            (size, path.display().to_string())
        }
        None => (0, ":memory:".to_string()),
    };

    Ok(SystemHealthDto {
        integrity_ok,
        integrity_message,
        schema_version,
        db_size_bytes,
        db_path,
    })
}

pub fn get_bootstrap_state(ctx: &AppContext) -> CoreResult<BootstrapStateDto> {
    let (needs_setup, pharmacy) = {
        let conn = ctx.db.lock_conn()?;
        let user_count: i64 =
            conn.query_row("SELECT COUNT(*) FROM users", [], |row| row.get(0))?;
        let pharmacy = read_pharmacy_profile(&conn)?;
        (user_count == 0, pharmacy)
    };
    let session = ctx.session.current()?;
    let health = get_system_health(ctx)?;

    Ok(BootstrapStateDto {
        needs_setup,
        pharmacy,
        session,
        health,
    })
}

pub fn initialize_pharmacy_and_admin(
    ctx: &AppContext,
    input: InitializeSetupInput,
) -> CoreResult<BootstrapStateDto> {
    let pharmacy_name = input.pharmacy_name.trim();
    let owner_name = input.owner_name.trim();
    let admin_full_name = input.admin_full_name.trim();
    let admin_username = input.admin_username.trim().to_lowercase();

    if pharmacy_name.len() < 2 {
        return Err(CoreError::Validation(
            "Pharmacy name must be at least 2 characters".to_string(),
        ));
    }
    if owner_name.len() < 2 {
        return Err(CoreError::Validation(
            "Owner name must be at least 2 characters".to_string(),
        ));
    }
    if admin_full_name.len() < 2 {
        return Err(CoreError::Validation(
            "Administrator full name is required".to_string(),
        ));
    }
    if admin_username.len() < 3 || admin_username.contains(' ') {
        return Err(CoreError::Validation(
            "Username must be at least 3 characters without spaces".to_string(),
        ));
    }

    let password_hash = hash_password(&input.admin_password)?;
    let now = Utc::now().to_rfc3339();
    let pharmacy_id = Uuid::new_v4().to_string();
    let branch_id = Uuid::new_v4().to_string();
    let user_id = Uuid::new_v4().to_string();
    let settings_id = Uuid::new_v4().to_string();
    let register_id = Uuid::new_v4().to_string();

    let currency_code = input
        .currency_code
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("PKR")
        .to_uppercase();
    let currency_symbol = input
        .currency_symbol
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("Rs.")
        .to_string();
    let timezone = input
        .timezone
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("Asia/Karachi")
        .to_string();

    ctx.db.with_tx(|tx| {
        let existing_users: i64 =
            tx.query_row("SELECT COUNT(*) FROM users", [], |row| row.get(0))?;
        if existing_users > 0 {
            return Err(CoreError::Conflict(
                "System is already initialized".to_string(),
            ));
        }

        tx.execute(
            "INSERT INTO pharmacies (id, name, owner_name, license_no, phone, address, is_active, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, 1, ?7, ?7)",
            rusqlite::params![
                pharmacy_id,
                pharmacy_name,
                owner_name,
                clean_opt(input.license_no.as_deref()),
                clean_opt(input.pharmacy_phone.as_deref()),
                clean_opt(input.pharmacy_address.as_deref()),
                now,
            ],
        )?;

        tx.execute(
            "INSERT INTO branches (id, pharmacy_id, code, name, address, phone, is_default, is_active, created_at)
             VALUES (?1, ?2, 'MAIN', 'Main Branch', ?3, ?4, 1, 1, ?5)",
            rusqlite::params![
                branch_id,
                pharmacy_id,
                clean_opt(input.pharmacy_address.as_deref()),
                clean_opt(input.pharmacy_phone.as_deref()),
                now,
            ],
        )?;

        tx.execute(
            "INSERT INTO cash_registers (id, branch_id, name, is_active) VALUES (?1, ?2, 'Counter 1', 1)",
            rusqlite::params![register_id, branch_id],
        )?;

        tx.execute(
            "INSERT INTO pharmacy_settings (
                id, pharmacy_id, currency_code, currency_symbol, currency_minor_unit,
                timezone, expiry_warning_days, allow_negative_stock, allow_restock_on_return,
                receipt_format, receipt_footer, auto_print_receipt, inactivity_lock_minutes,
                invoice_prefix, updated_at
             ) VALUES (?1, ?2, ?3, ?4, 100, ?5, 90, 0, 1, '80mm', 'Thank you for choosing our pharmacy.', 0, 15, 'INV', ?6)",
            rusqlite::params![
                settings_id,
                pharmacy_id,
                currency_code,
                currency_symbol,
                timezone,
                now,
            ],
        )?;

        tx.execute(
            "INSERT INTO users (id, branch_id, username, full_name, password_hash, is_active, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, 1, ?6, ?6)",
            rusqlite::params![user_id, branch_id, admin_username, admin_full_name, password_hash, now],
        )?;

        tx.execute(
            "INSERT INTO user_roles (user_id, role_id) VALUES (?1, 'role-owner')",
            rusqlite::params![user_id],
        )?;

        record_audit(
            tx,
            Some(&user_id),
            &admin_username,
            "SYSTEM_INITIALIZE",
            "system",
            Some("pharmacy"),
            Some(&pharmacy_id),
            &format!("Initialized pharmacy '{}' and owner account '{}'", pharmacy_name, admin_username),
            Some(&json!({ "pharmacyName": pharmacy_name, "timezone": timezone, "currency": currency_code })),
        )?;

        Ok(())
    })?;

    login(
        ctx,
        LoginInput {
            username: admin_username,
            password: input.admin_password,
        },
    )?;

    get_bootstrap_state(ctx)
}

pub fn login(ctx: &AppContext, input: LoginInput) -> CoreResult<SessionUser> {
    let username = input.username.trim().to_lowercase();
    if username.is_empty() || input.password.is_empty() {
        return Err(CoreError::Validation(
            "Username and password are required".to_string(),
        ));
    }

    enum LoginOutcome {
        Success(ActiveSession),
        Failure(CoreError),
    }

    let now = Utc::now();
    let outcome = ctx.db.with_tx(|tx| {
        let row: Option<(String, String, String, String, String, i64, i64, Option<String>)> = tx
            .query_row(
                "SELECT id, branch_id, username, full_name, password_hash, is_active, failed_login_count, locked_until
                 FROM users
                 WHERE lower(username) = ?1",
                rusqlite::params![username],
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
                    ))
                },
            )
            .optional()?;

        let Some((user_id, branch_id, db_username, full_name, password_hash, is_active, failed_count, locked_until)) = row else {
            insert_login_history(tx, None, &username, false, Some("Unknown username"), "LOGIN")?;
            return Ok(LoginOutcome::Failure(CoreError::InvalidCredentials));
        };

        if is_active == 0 {
            insert_login_history(tx, Some(&user_id), &db_username, false, Some("Account deactivated"), "LOGIN")?;
            return Ok(LoginOutcome::Failure(CoreError::InvalidCredentials));
        }

        if let Some(lock_str) = locked_until {
            if let Ok(until_dt) = DateTime::parse_from_rfc3339(&lock_str) {
                if until_dt.with_timezone(&Utc) > now {
                    insert_login_history(tx, Some(&user_id), &db_username, false, Some("Account temporarily locked"), "LOGIN")?;
                    return Ok(LoginOutcome::Failure(CoreError::AccountLocked(lock_str)));
                }
            }
        }

        if !verify_password(&input.password, &password_hash) {
            let next_failed = failed_count + 1;
            let new_lock = if next_failed >= MAX_FAILED_ATTEMPTS {
                Some((now + Duration::minutes(LOCKOUT_MINUTES)).to_rfc3339())
            } else {
                None
            };
            tx.execute(
                "UPDATE users SET failed_login_count = ?1, locked_until = ?2, updated_at = ?3 WHERE id = ?4",
                rusqlite::params![next_failed, new_lock, now.to_rfc3339(), user_id],
            )?;
            insert_login_history(tx, Some(&user_id), &db_username, false, Some("Invalid password"), "LOGIN")?;
            tracing::warn!(username = %db_username, failed_attempts = next_failed, "Failed login attempt");
            if let Some(until) = new_lock {
                return Ok(LoginOutcome::Failure(CoreError::AccountLocked(until)));
            }
            return Ok(LoginOutcome::Failure(CoreError::InvalidCredentials));
        }

        tx.execute(
            "UPDATE users SET failed_login_count = 0, locked_until = NULL, last_login_at = ?1, updated_at = ?1 WHERE id = ?2",
            rusqlite::params![now.to_rfc3339(), user_id],
        )?;

        let mut role_stmt = tx.prepare(
            "SELECT r.code
             FROM roles r
             JOIN user_roles ur ON ur.role_id = r.id
             WHERE ur.user_id = ?1
             ORDER BY r.code",
        )?;
        let roles = role_stmt
            .query_map(rusqlite::params![user_id], |r| r.get::<_, String>(0))?
            .collect::<Result<Vec<_>, _>>()?;

        let mut perm_stmt = tx.prepare(
            "SELECT DISTINCT p.code
             FROM permissions p
             JOIN role_permissions rp ON rp.permission_id = p.id
             JOIN user_roles ur ON ur.role_id = rp.role_id
             WHERE ur.user_id = ?1",
        )?;
        let permissions = perm_stmt
            .query_map(rusqlite::params![user_id], |r| r.get::<_, String>(0))?
            .collect::<Result<HashSet<_>, _>>()?;

        insert_login_history(tx, Some(&user_id), &db_username, true, None, "LOGIN")?;
        record_audit(
            tx,
            Some(&user_id),
            &db_username,
            "USER_LOGIN",
            "auth",
            Some("user"),
            Some(&user_id),
            &format!("User '{}' logged in", db_username),
            None,
        )?;
        tracing::info!(username = %db_username, "User logged in");

        Ok(LoginOutcome::Success(ActiveSession {
            user_id,
            branch_id,
            username: db_username,
            full_name,
            roles,
            permissions,
            is_locked: false,
            logged_in_at: now,
            last_activity_at: now,
        }))
    })?;

    let session = match outcome {
        LoginOutcome::Success(s) => s,
        LoginOutcome::Failure(err) => return Err(err),
    };

    let dto = session.to_dto();
    ctx.session.set(session)?;
    Ok(dto)
}

pub fn logout(ctx: &AppContext) -> CoreResult<()> {
    if let Some(prev) = ctx.session.clear()? {
        ctx.db.with_tx(|tx| {
            insert_login_history(tx, Some(&prev.user_id), &prev.username, true, None, "LOGOUT")?;
            record_audit(
                tx,
                Some(&prev.user_id),
                &prev.username,
                "USER_LOGOUT",
                "auth",
                Some("user"),
                Some(&prev.user_id),
                &format!("User '{}' logged out", prev.username),
                None,
            )?;
            Ok(())
        })?;
    }
    Ok(())
}

pub fn lock_session(ctx: &AppContext) -> CoreResult<SessionUser> {
    let dto = ctx.session.lock_session()?;
    ctx.db.with_tx(|tx| {
        insert_login_history(tx, Some(&dto.user_id), &dto.username, true, None, "LOCK")?;
        Ok(())
    })?;
    Ok(dto)
}

pub fn unlock_session(ctx: &AppContext, password: &str) -> CoreResult<SessionUser> {
    let current = ctx
        .session
        .current()?
        .ok_or(CoreError::Unauthenticated)?;

    let ok = {
        let conn = ctx.db.lock_conn()?;
        let hash: String = conn.query_row(
            "SELECT password_hash FROM users WHERE id = ?1 AND is_active = 1",
            rusqlite::params![current.user_id],
            |r| r.get(0),
        )?;
        verify_password(password, &hash)
    };

    if !ok {
        ctx.db.with_tx(|tx| {
            insert_login_history(
                tx,
                Some(&current.user_id),
                &current.username,
                false,
                Some("Invalid unlock password"),
                "UNLOCK",
            )
        })?;
        return Err(CoreError::InvalidCredentials);
    }

    let dto = ctx.session.unlock_session()?;
    ctx.db.with_tx(|tx| {
        insert_login_history(tx, Some(&dto.user_id), &dto.username, true, None, "UNLOCK")
    })?;
    Ok(dto)
}

fn insert_login_history(
    tx: &rusqlite::Connection,
    user_id: Option<&str>,
    username: &str,
    success: bool,
    failure_reason: Option<&str>,
    event_type: &str,
) -> CoreResult<()> {
    tx.execute(
        "INSERT INTO login_history (id, user_id, username_attempted, success, failure_reason, event_type, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        rusqlite::params![
            Uuid::new_v4().to_string(),
            user_id,
            username,
            if success { 1 } else { 0 },
            failure_reason,
            event_type,
            Utc::now().to_rfc3339(),
        ],
    )?;
    Ok(())
}

fn clean_opt(value: Option<&str>) -> Option<String> {
    value
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned)
}
