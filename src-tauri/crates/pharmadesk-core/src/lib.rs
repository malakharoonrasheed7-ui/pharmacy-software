pub mod audit;
pub mod commands;
pub mod db;
pub mod domain;
pub mod error;
pub mod export;
pub mod security;

use std::path::PathBuf;

use db::Database;
use error::CoreResult;
use security::SessionManager;

pub struct AppContext {
    pub db: Database,
    pub session: SessionManager,
    pub data_dir: PathBuf,
}

impl AppContext {
    pub fn open(data_dir: PathBuf) -> CoreResult<Self> {
        let db_path = data_dir.join("data").join("pharmadesk.db");
        let db = Database::open_file(&db_path)?;
        Ok(Self {
            db,
            session: SessionManager::default(),
            data_dir,
        })
    }

    pub fn open_in_memory() -> CoreResult<Self> {
        let db = Database::open_in_memory()?;
        Ok(Self {
            db,
            session: SessionManager::default(),
            data_dir: PathBuf::from("."),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::auth::{
        get_bootstrap_state, initialize_pharmacy_and_admin, lock_session, login, logout,
        unlock_session, InitializeSetupInput, LoginInput,
    };
    use crate::error::CoreError;
    use crate::security::{hash_password, verify_password};
    use chrono::Utc;
    use tempfile::TempDir;

    fn sample_setup() -> InitializeSetupInput {
        InitializeSetupInput {
            pharmacy_name: "Al-Shifa Pharmacy".to_string(),
            owner_name: "Dr. Haroon Rasheed".to_string(),
            pharmacy_phone: Some("0300-1234567".to_string()),
            pharmacy_address: Some("Main Boulevard, Lahore".to_string()),
            license_no: Some("PH-LHR-9021".to_string()),
            currency_code: Some("PKR".to_string()),
            currency_symbol: Some("Rs.".to_string()),
            timezone: Some("Asia/Karachi".to_string()),
            admin_full_name: "Dr. Haroon Rasheed".to_string(),
            admin_username: "admin".to_string(),
            admin_password: "StrongPassword123!".to_string(),
        }
    }

    #[test]
    fn sqlite_init_pragmas_migrations_fk_and_seed_data() {
        let tmp = TempDir::new().unwrap();
        let ctx = AppContext::open(tmp.path().to_path_buf()).unwrap();

        // Idempotent migration re-run
        ctx.db.run_migrations().unwrap();
        assert_eq!(ctx.db.schema_version().unwrap(), 9);
        assert!(ctx.db.integrity_check().unwrap().0);

        let conn = ctx.db.lock_conn().unwrap();
        let journal_mode: String = conn
            .query_row("PRAGMA journal_mode", [], |r| r.get(0))
            .unwrap();
        assert_eq!(journal_mode.to_lowercase(), "wal");

        let foreign_keys: i64 = conn
            .query_row("PRAGMA foreign_keys", [], |r| r.get(0))
            .unwrap();
        assert_eq!(foreign_keys, 1);

        // synchronous = FULL (2)
        let synchronous: i64 = conn
            .query_row("PRAGMA synchronous", [], |r| r.get(0))
            .unwrap();
        assert_eq!(synchronous, 2);

        // Foreign key enforcement blocks orphan user insert
        let fk_err = conn.execute(
            "INSERT INTO users (id, branch_id, username, full_name, password_hash, created_at, updated_at)
             VALUES ('u-orphan', 'nonexistent-branch', 'orphan', 'Orphan', 'hash', '2026-01-01T00:00:00Z', '2026-01-01T00:00:00Z')",
            [],
        );
        assert!(fk_err.is_err());

        // Seed data verification
        let role_count: i64 = conn
            .query_row("SELECT COUNT(*) FROM roles", [], |r| r.get(0))
            .unwrap();
        assert_eq!(role_count, 5);

        let perm_count: i64 = conn
            .query_row("SELECT COUNT(*) FROM permissions", [], |r| r.get(0))
            .unwrap();
        assert!(perm_count >= 21);

        let acct_count: i64 = conn
            .query_row("SELECT COUNT(*) FROM accounts", [], |r| r.get(0))
            .unwrap();
        assert_eq!(acct_count, 12);

        let walk_in_count: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM customers WHERE id = 'cust-walk-in' AND is_walk_in = 1",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(walk_in_count, 1);
    }

    #[test]
    fn argon2id_password_hashing_and_validation() {
        assert!(matches!(
            hash_password("short"),
            Err(CoreError::Validation(_))
        ));

        let hash1 = hash_password("PharmacyPass#2026").unwrap();
        let hash2 = hash_password("PharmacyPass#2026").unwrap();
        assert!(hash1.starts_with("$argon2id$"));
        assert_ne!(hash1, hash2); // unique random salts
        assert!(verify_password("PharmacyPass#2026", &hash1));
        assert!(!verify_password("WrongPass#2026", &hash1));
    }

    #[test]
    fn transaction_rollback_leaves_zero_partial_records() {
        let ctx = AppContext::open_in_memory().unwrap();

        let res: CoreResult<()> = ctx.db.with_tx(|tx| {
            tx.execute(
                "INSERT INTO medicine_categories (id, name, description, is_active)
                 VALUES ('cat-test-rb', 'Rollback Test Cat', 'Should roll back', 1)",
                [],
            )?;
            Err(CoreError::Validation("Simulated mid-tx failure".to_string()))
        });

        assert!(res.is_err());

        let conn = ctx.db.lock_conn().unwrap();
        let count: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM medicine_categories WHERE id = 'cat-test-rb'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(count, 0);
    }

    #[test]
    fn bootstrap_setup_login_lock_and_audit_immutability() {
        let tmp = TempDir::new().unwrap();
        let ctx = AppContext::open(tmp.path().to_path_buf()).unwrap();

        let boot = get_bootstrap_state(&ctx).unwrap();
        assert!(boot.needs_setup);
        assert!(boot.health.integrity_ok);
        assert_eq!(boot.health.schema_version, 9);

        // Unauthorized before setup/login
        assert!(matches!(
            ctx.session.require_permission("pos.sale.create"),
            Err(CoreError::Unauthenticated)
        ));

        let after_setup = initialize_pharmacy_and_admin(&ctx, sample_setup()).unwrap();
        assert!(!after_setup.needs_setup);
        let pharmacy = after_setup.pharmacy.as_ref().unwrap();
        assert_eq!(pharmacy.owner_name.as_deref(), Some("Dr. Haroon Rasheed"));
        assert_eq!(pharmacy.currency_code, "PKR");
        assert_eq!(pharmacy.timezone, "Asia/Karachi");
        assert_eq!(after_setup.session.as_ref().unwrap().username, "admin");

        // Re-initializing must fail with Conflict
        assert!(matches!(
            initialize_pharmacy_and_admin(&ctx, sample_setup()),
            Err(CoreError::Conflict(_))
        ));

        // Owner has permissions
        assert!(ctx.session.require_permission("pos.sale.create").is_ok());
        assert!(ctx.session.require_permission("backup.restore").is_ok());

        // Lock blocks privileged commands until unlocked
        lock_session(&ctx).unwrap();
        assert!(matches!(
            ctx.session.require_permission("pos.sale.create"),
            Err(CoreError::SessionLocked)
        ));
        assert!(matches!(
            unlock_session(&ctx, "wrong-password"),
            Err(CoreError::InvalidCredentials)
        ));
        unlock_session(&ctx, "StrongPassword123!").unwrap();
        assert!(ctx.session.require_permission("pos.sale.create").is_ok());

        // Logout clears session
        logout(&ctx).unwrap();
        assert!(matches!(
            ctx.session.require_permission("pos.sale.create"),
            Err(CoreError::Unauthenticated)
        ));

        // Audit logs cannot be deleted or updated (trigger enforcement)
        let conn = ctx.db.lock_conn().unwrap();
        assert!(conn.execute("DELETE FROM audit_logs", []).is_err());
        assert!(conn
            .execute("UPDATE audit_logs SET summary = 'tampered'", [])
            .is_err());
    }

    #[test]
    fn rbac_cashier_and_inactive_user_login_validation() {
        let ctx = AppContext::open_in_memory().unwrap();
        initialize_pharmacy_and_admin(&ctx, sample_setup()).unwrap();
        logout(&ctx).unwrap();

        let cashier_hash = hash_password("CashierPass123").unwrap();
        let inactive_hash = hash_password("InactivePass123").unwrap();
        let now = Utc::now().to_rfc3339();
        ctx.db
            .with_tx(|tx| {
                let branch_id: String =
                    tx.query_row("SELECT id FROM branches LIMIT 1", [], |r| r.get(0))?;
                tx.execute(
                    "INSERT INTO users (id, branch_id, username, full_name, password_hash, is_active, created_at, updated_at)
                     VALUES ('u-cashier', ?1, 'cashier1', 'Bilal Ahmed', ?2, 1, ?3, ?3)",
                    rusqlite::params![branch_id, cashier_hash, now],
                )?;
                tx.execute(
                    "INSERT INTO user_roles (user_id, role_id) VALUES ('u-cashier', 'role-cashier')",
                    [],
                )?;
                tx.execute(
                    "INSERT INTO users (id, branch_id, username, full_name, password_hash, is_active, created_at, updated_at)
                     VALUES ('u-inactive', ?1, 'oldstaff', 'Former Staff', ?2, 0, ?3, ?3)",
                    rusqlite::params![branch_id, inactive_hash, now],
                )?;
                Ok(())
            })
            .unwrap();

        // Inactive user cannot log in
        assert!(matches!(
            login(
                &ctx,
                LoginInput {
                    username: "oldstaff".to_string(),
                    password: "InactivePass123".to_string(),
                }
            ),
            Err(CoreError::InvalidCredentials)
        ));

        // Unknown user rejected
        assert!(matches!(
            login(
                &ctx,
                LoginInput {
                    username: "ghost".to_string(),
                    password: "SomePassword123".to_string(),
                }
            ),
            Err(CoreError::InvalidCredentials)
        ));

        login(
            &ctx,
            LoginInput {
                username: "cashier1".to_string(),
                password: "CashierPass123".to_string(),
            },
        )
        .unwrap();

        assert!(ctx.session.require_permission("pos.sale.create").is_ok());
        assert!(matches!(
            ctx.session.require_permission("purchase.manage"),
            Err(CoreError::PermissionDenied(_))
        ));
        assert!(matches!(
            ctx.session.require_permission("settings.manage"),
            Err(CoreError::PermissionDenied(_))
        ));
        assert!(matches!(
            ctx.session.require_permission("backup.restore"),
            Err(CoreError::PermissionDenied(_))
        ));
    }

    #[test]
    fn five_failed_logins_lock_account() {
        let ctx = AppContext::open_in_memory().unwrap();
        initialize_pharmacy_and_admin(&ctx, sample_setup()).unwrap();
        logout(&ctx).unwrap();

        for attempt in 1..=4 {
            let res = login(
                &ctx,
                LoginInput {
                    username: "admin".to_string(),
                    password: "bad-password".to_string(),
                },
            );
            assert!(
                matches!(res, Err(CoreError::InvalidCredentials)),
                "attempt {attempt} should be InvalidCredentials"
            );
        }

        let fifth = login(
            &ctx,
            LoginInput {
                username: "admin".to_string(),
                password: "bad-password".to_string(),
            },
        );
        assert!(matches!(fifth, Err(CoreError::AccountLocked(_))));
    }
}
