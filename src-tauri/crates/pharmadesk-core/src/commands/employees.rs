use chrono::Utc;
use serde::{Deserialize, Serialize};
use serde_json::json;
use uuid::Uuid;

use crate::audit::record_audit;
use crate::error::{CoreError, CoreResult};
use crate::security::hash_password;
use crate::AppContext;

fn clean_opt(s: Option<&str>) -> Option<String> {
    s.map(str::trim)
        .filter(|v| !v.is_empty())
        .map(str::to_string)
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RoleOptionDto {
    pub id: String,
    pub code: String,
    pub name: String,
    pub description: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BranchOptionDto {
    pub id: String,
    pub code: String,
    pub name: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EmployeeDto {
    pub id: String,
    pub username: String,
    pub full_name: String,
    pub phone: Option<String>,
    pub branch_id: String,
    pub branch_name: String,
    pub role_id: String,
    pub role_code: String,
    pub role_name: String,
    pub is_active: bool,
    pub failed_login_count: i64,
    pub locked_until: Option<String>,
    pub last_login_at: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EmployeesDirectoryDto {
    pub employees: Vec<EmployeeDto>,
    pub roles: Vec<RoleOptionDto>,
    pub branches: Vec<BranchOptionDto>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpsertEmployeeInput {
    pub id: Option<String>,
    pub username: String,
    pub full_name: String,
    pub phone: Option<String>,
    pub branch_id: Option<String>,
    pub role_id: String,
    pub password: Option<String>,
    pub is_active: Option<bool>,
}

fn load_employee_by_id(conn: &rusqlite::Connection, user_id: &str) -> CoreResult<EmployeeDto> {
    conn.query_row(
        "SELECT u.id, u.username, u.full_name, u.phone, u.branch_id, b.name,
                COALESCE(r.id, ''), COALESCE(r.code, ''), COALESCE(r.name, ''),
                u.is_active, u.failed_login_count, u.locked_until, u.last_login_at, u.created_at
         FROM users u
         JOIN branches b ON b.id = u.branch_id
         LEFT JOIN user_roles ur ON ur.user_id = u.id
         LEFT JOIN roles r ON r.id = ur.role_id
         WHERE u.id = ?1
         LIMIT 1",
        rusqlite::params![user_id],
        |r| {
            Ok(EmployeeDto {
                id: r.get(0)?,
                username: r.get(1)?,
                full_name: r.get(2)?,
                phone: r.get(3)?,
                branch_id: r.get(4)?,
                branch_name: r.get(5)?,
                role_id: r.get(6)?,
                role_code: r.get(7)?,
                role_name: r.get(8)?,
                is_active: r.get::<_, i64>(9)? == 1,
                failed_login_count: r.get(10)?,
                locked_until: r.get(11)?,
                last_login_at: r.get(12)?,
                created_at: r.get(13)?,
            })
        },
    )
    .map_err(|_| CoreError::NotFound("Employee account not found.".to_string()))
}

pub fn list_employees(ctx: &AppContext) -> CoreResult<EmployeesDirectoryDto> {
    ctx.session.require_permission("users.manage")?;
    let conn = ctx.db.lock_conn()?;

    let mut emp_stmt = conn.prepare(
        "SELECT u.id, u.username, u.full_name, u.phone, u.branch_id, b.name,
                COALESCE(r.id, ''), COALESCE(r.code, ''), COALESCE(r.name, ''),
                u.is_active, u.failed_login_count, u.locked_until, u.last_login_at, u.created_at
         FROM users u
         JOIN branches b ON b.id = u.branch_id
         LEFT JOIN user_roles ur ON ur.user_id = u.id
         LEFT JOIN roles r ON r.id = ur.role_id
         ORDER BY u.is_active DESC, u.full_name ASC",
    )?;
    let employees = emp_stmt
        .query_map([], |r| {
            Ok(EmployeeDto {
                id: r.get(0)?,
                username: r.get(1)?,
                full_name: r.get(2)?,
                phone: r.get(3)?,
                branch_id: r.get(4)?,
                branch_name: r.get(5)?,
                role_id: r.get(6)?,
                role_code: r.get(7)?,
                role_name: r.get(8)?,
                is_active: r.get::<_, i64>(9)? == 1,
                failed_login_count: r.get(10)?,
                locked_until: r.get(11)?,
                last_login_at: r.get(12)?,
                created_at: r.get(13)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;

    let mut role_stmt =
        conn.prepare("SELECT id, code, name, description FROM roles ORDER BY name ASC")?;
    let roles = role_stmt
        .query_map([], |r| {
            Ok(RoleOptionDto {
                id: r.get(0)?,
                code: r.get(1)?,
                name: r.get(2)?,
                description: r.get(3)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;

    let mut branch_stmt = conn.prepare(
        "SELECT id, code, name FROM branches WHERE is_active = 1 ORDER BY is_default DESC, name ASC",
    )?;
    let branches = branch_stmt
        .query_map([], |r| {
            Ok(BranchOptionDto {
                id: r.get(0)?,
                code: r.get(1)?,
                name: r.get(2)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;

    Ok(EmployeesDirectoryDto {
        employees,
        roles,
        branches,
    })
}

pub fn upsert_employee(ctx: &AppContext, input: UpsertEmployeeInput) -> CoreResult<EmployeeDto> {
    let actor = ctx.session.require_permission("users.manage")?;
    let full_name = input.full_name.trim().to_string();
    if full_name.len() < 2 {
        return Err(CoreError::Validation(
            "Employee full name must be at least 2 characters.".to_string(),
        ));
    }
    let username = input.username.trim().to_lowercase();
    if username.len() < 3 || username.contains(char::is_whitespace) {
        return Err(CoreError::Validation(
            "Username must be at least 3 characters without spaces.".to_string(),
        ));
    }
    let phone = clean_opt(input.phone.as_deref());
    let is_active = input.is_active.unwrap_or(true);
    let now = Utc::now().to_rfc3339();

    let target_id = ctx.db.with_tx(|tx| {
        let role_exists: i64 = tx.query_row(
            "SELECT COUNT(*) FROM roles WHERE id = ?1",
            rusqlite::params![input.role_id],
            |r| r.get(0),
        )?;
        if role_exists == 0 {
            return Err(CoreError::Validation("Selected role does not exist.".to_string()));
        }

        let branch_id = match clean_opt(input.branch_id.as_deref()) {
            Some(bid) => bid,
            None => tx.query_row(
                "SELECT id FROM branches WHERE is_active = 1 ORDER BY is_default DESC LIMIT 1",
                [],
                |r| r.get(0),
            )?,
        };

        if let Some(existing_id) = clean_opt(input.id.as_deref()) {
            if existing_id == actor.user_id && !is_active {
                return Err(CoreError::Validation(
                    "You cannot deactivate your own currently signed-in account.".to_string(),
                ));
            }

            let dup_count: i64 = tx.query_row(
                "SELECT COUNT(*) FROM users WHERE LOWER(username) = ?1 AND id <> ?2",
                rusqlite::params![username, existing_id],
                |r| r.get(0),
            )?;
            if dup_count > 0 {
                return Err(CoreError::Conflict(format!(
                    "Username '{username}' is already taken."
                )));
            }

            let updated = tx.execute(
                "UPDATE users
                 SET branch_id = ?1, username = ?2, full_name = ?3, phone = ?4, is_active = ?5, updated_at = ?6
                 WHERE id = ?7",
                rusqlite::params![
                    branch_id,
                    username,
                    full_name,
                    phone,
                    if is_active { 1 } else { 0 },
                    now,
                    existing_id
                ],
            )?;
            if updated == 0 {
                return Err(CoreError::NotFound("Employee not found.".to_string()));
            }

            tx.execute(
                "DELETE FROM user_roles WHERE user_id = ?1",
                rusqlite::params![existing_id],
            )?;
            tx.execute(
                "INSERT INTO user_roles (user_id, role_id) VALUES (?1, ?2)",
                rusqlite::params![existing_id, input.role_id],
            )?;

            record_audit(
                tx,
                Some(&actor.user_id),
                &actor.username,
                "EMPLOYEE_UPDATED",
                "employees",
                Some("user"),
                Some(&existing_id),
                &format!("Updated employee {full_name} (@{username})"),
                Some(&json!({
                    "roleId": input.role_id,
                    "branchId": branch_id,
                    "isActive": is_active
                })),
            )?;
            Ok(existing_id)
        } else {
            let dup_count: i64 = tx.query_row(
                "SELECT COUNT(*) FROM users WHERE LOWER(username) = ?1",
                rusqlite::params![username],
                |r| r.get(0),
            )?;
            if dup_count > 0 {
                return Err(CoreError::Conflict(format!(
                    "Username '{username}' already exists."
                )));
            }

            let raw_pw = input.password.as_deref().unwrap_or("");
            if raw_pw.len() < 8 {
                return Err(CoreError::Validation(
                    "Initial password must be at least 8 characters.".to_string(),
                ));
            }
            let pw_hash = hash_password(raw_pw)?;
            let new_id = Uuid::new_v4().to_string();

            tx.execute(
                "INSERT INTO users (id, branch_id, username, full_name, password_hash, phone, is_active, created_at, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?8)",
                rusqlite::params![
                    new_id,
                    branch_id,
                    username,
                    full_name,
                    pw_hash,
                    phone,
                    if is_active { 1 } else { 0 },
                    now
                ],
            )?;
            tx.execute(
                "INSERT INTO user_roles (user_id, role_id) VALUES (?1, ?2)",
                rusqlite::params![new_id, input.role_id],
            )?;

            record_audit(
                tx,
                Some(&actor.user_id),
                &actor.username,
                "EMPLOYEE_CREATED",
                "employees",
                Some("user"),
                Some(&new_id),
                &format!("Created employee {full_name} (@{username})"),
                Some(&json!({
                    "roleId": input.role_id,
                    "branchId": branch_id,
                    "isActive": is_active
                })),
            )?;
            Ok(new_id)
        }
    })?;

    let conn = ctx.db.lock_conn()?;
    load_employee_by_id(&conn, &target_id)
}

pub fn reset_employee_password(
    ctx: &AppContext,
    user_id: &str,
    new_password: &str,
) -> CoreResult<()> {
    let actor = ctx.session.require_permission("users.manage")?;
    if new_password.len() < 8 {
        return Err(CoreError::Validation(
            "New password must be at least 8 characters.".to_string(),
        ));
    }
    let pw_hash = hash_password(new_password)?;
    let now = Utc::now().to_rfc3339();

    ctx.db.with_tx(|tx| {
        let updated = tx.execute(
            "UPDATE users SET password_hash = ?1, failed_login_count = 0, locked_until = NULL, updated_at = ?2 WHERE id = ?3",
            rusqlite::params![pw_hash, now, user_id],
        )?;
        if updated == 0 {
            return Err(CoreError::NotFound("Employee not found.".to_string()));
        }
        record_audit(
            tx,
            Some(&actor.user_id),
            &actor.username,
            "EMPLOYEE_PASSWORD_RESET",
            "employees",
            Some("user"),
            Some(user_id),
            "Reset employee password and cleared lockout",
            None,
        )?;
        Ok(())
    })
}

pub fn unlock_employee(ctx: &AppContext, user_id: &str) -> CoreResult<EmployeeDto> {
    let actor = ctx.session.require_permission("users.manage")?;
    let now = Utc::now().to_rfc3339();

    ctx.db.with_tx(|tx| {
        let updated = tx.execute(
            "UPDATE users SET failed_login_count = 0, locked_until = NULL, updated_at = ?1 WHERE id = ?2",
            rusqlite::params![now, user_id],
        )?;
        if updated == 0 {
            return Err(CoreError::NotFound("Employee not found.".to_string()));
        }
        record_audit(
            tx,
            Some(&actor.user_id),
            &actor.username,
            "EMPLOYEE_UNLOCKED",
            "employees",
            Some("user"),
            Some(user_id),
            "Cleared failed login lockout for employee",
            None,
        )?;
        Ok(())
    })?;

    let conn = ctx.db.lock_conn()?;
    load_employee_by_id(&conn, user_id)
}
