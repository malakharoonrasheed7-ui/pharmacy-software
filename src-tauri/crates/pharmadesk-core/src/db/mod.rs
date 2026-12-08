use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

use chrono::Utc;
use rusqlite::{Connection, Transaction, TransactionBehavior};

use crate::error::{CoreError, CoreResult};

struct Migration {
    version: i64,
    name: &'static str,
    sql: &'static str,
}

const MIGRATIONS: &[Migration] = &[
    Migration {
        version: 1,
        name: "0001_init",
        sql: include_str!("../../migrations/0001_init.sql"),
    },
    Migration {
        version: 2,
        name: "0002_inventory",
        sql: include_str!("../../migrations/0002_inventory.sql"),
    },
    Migration {
        version: 3,
        name: "0003_purchasing",
        sql: include_str!("../../migrations/0003_purchasing.sql"),
    },
    Migration {
        version: 4,
        name: "0004_pos",
        sql: include_str!("../../migrations/0004_pos.sql"),
    },
    Migration {
        version: 5,
        name: "0005_accounts",
        sql: include_str!("../../migrations/0005_accounts.sql"),
    },
    Migration {
        version: 6,
        name: "0006_dashboard_settings",
        sql: include_str!("../../migrations/0006_dashboard_settings.sql"),
    },
    Migration {
        version: 7,
        name: "0007_backup_audit",
        sql: include_str!("../../migrations/0007_backup_audit.sql"),
    },
    Migration {
        version: 8,
        name: "0008_reference_catalog",
        sql: include_str!("../../migrations/0008_reference_catalog.sql"),
    },
    Migration {
        version: 9,
        name: "0009_pack_hierarchy",
        sql: include_str!("../../migrations/0009_pack_hierarchy.sql"),
    },
    Migration {
        version: 10,
        name: "0010_rack_location",
        sql: include_str!("../../migrations/0010_rack_location.sql"),
    },
];

pub struct Database {
    conn: Mutex<Connection>,
    db_path: Option<PathBuf>,
}

impl Database {
    /// Opens or creates a file-backed SQLite database, applies durability pragmas,
    /// and runs pending schema migrations.
    pub fn open_file(path: &Path) -> CoreResult<Self> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| CoreError::Internal(format!("Failed to create DB dir: {e}")))?;
        }
        let conn = Connection::open(path)?;
        Self::configure_connection(&conn, true)?;
        let db = Self {
            conn: Mutex::new(conn),
            db_path: Some(path.to_path_buf()),
        };
        db.run_migrations()?;
        Ok(db)
    }

    /// Opens an isolated in-memory SQLite database for automated testing.
    pub fn open_in_memory() -> CoreResult<Self> {
        let conn = Connection::open_in_memory()?;
        Self::configure_connection(&conn, false)?;
        let db = Self {
            conn: Mutex::new(conn),
            db_path: None,
        };
        db.run_migrations()?;
        Ok(db)
    }

    fn configure_connection(conn: &Connection, file_backed: bool) -> CoreResult<()> {
        conn.execute_batch(
            "PRAGMA foreign_keys = ON;
             PRAGMA busy_timeout = 5000;",
        )?;
        if file_backed {
            conn.execute_batch(
                "PRAGMA journal_mode = WAL;
                 PRAGMA synchronous = FULL;",
            )?;
        }
        Ok(())
    }

    pub fn lock_conn(&self) -> CoreResult<MutexGuard<'_, Connection>> {
        self.conn
            .lock()
            .map_err(|_| CoreError::Internal("Database mutex poisoned".to_string()))
    }

    pub fn with_tx<T, F>(&self, f: F) -> CoreResult<T>
    where
        F: FnOnce(&Transaction<'_>) -> CoreResult<T>,
    {
        let mut conn = self.lock_conn()?;
        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let result = f(&tx)?;
        tx.commit()?;
        Ok(result)
    }

    pub fn db_path(&self) -> Option<&Path> {
        self.db_path.as_deref()
    }

    pub fn run_migrations(&self) -> CoreResult<()> {
        let mut conn = self.lock_conn()?;
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS _schema_migrations (
                version INTEGER PRIMARY KEY,
                name TEXT NOT NULL,
                applied_at TEXT NOT NULL
            );",
        )?;

        let current_version: i64 = conn.query_row(
            "SELECT COALESCE(MAX(version), 0) FROM _schema_migrations",
            [],
            |row| row.get(0),
        )?;

        for m in MIGRATIONS {
            if m.version > current_version {
                // Disable FK enforcement only outside the transaction for table-rebuild migrations,
                // then immediately verify referential integrity afterward.
                conn.execute_batch("PRAGMA foreign_keys = OFF;")?;
                let res = (|| -> CoreResult<()> {
                    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
                    tx.execute_batch(m.sql)?;
                    tx.execute(
                        "INSERT INTO _schema_migrations (version, name, applied_at) VALUES (?1, ?2, ?3)",
                        rusqlite::params![m.version, m.name, Utc::now().to_rfc3339()],
                    )?;
                    tx.commit()?;
                    Ok(())
                })();
                conn.execute_batch("PRAGMA foreign_keys = ON;")?;
                res?;

                let fk_violation: Option<String> = conn
                    .query_row("PRAGMA foreign_key_check", [], |row| row.get::<_, String>(0))
                    .ok();
                if let Some(table) = fk_violation {
                    return Err(CoreError::Internal(format!(
                        "Foreign key integrity violation after migration {}: table {}",
                        m.name, table
                    )));
                }
            }
        }
        Ok(())
    }

    pub fn integrity_check(&self) -> CoreResult<(bool, String)> {
        let conn = self.lock_conn()?;
        let status: String = conn.query_row("PRAGMA integrity_check(1)", [], |row| row.get(0))?;
        Ok((status.eq_ignore_ascii_case("ok"), status))
    }

    pub fn schema_version(&self) -> CoreResult<i64> {
        let conn = self.lock_conn()?;
        let v: i64 = conn.query_row(
            "SELECT COALESCE(MAX(version), 0) FROM _schema_migrations",
            [],
            |row| row.get(0),
        )?;
        Ok(v)
    }

    pub fn latest_supported_schema_version() -> i64 {
        MIGRATIONS.last().map(|m| m.version).unwrap_or(0)
    }

    /// Creates a consistent point-in-time snapshot using SQLite's online Backup API,
    /// including committed WAL data without blocking concurrent readers.
    pub fn backup_to_file(&self, dest_path: &Path) -> CoreResult<()> {
        let src = self.lock_conn()?;
        // Flush any committed WAL frames cleanly before/during backup
        let _ = src.execute_batch("PRAGMA wal_checkpoint(PASSIVE);");
        let mut dest = Connection::open(dest_path)?;
        {
            let backup = rusqlite::backup::Backup::new(&src, &mut dest)?;
            backup.run_to_completion(250, std::time::Duration::from_millis(5), None)?;
        }
        Ok(())
    }

    /// Safely replaces the operational database with a verified temporary database file,
    /// closing active handles cleanly and rolling back to the original file if replacement fails.
    pub fn replace_database_file(&self, verified_staging_path: &Path) -> CoreResult<()> {
        let mut guard = self.lock_conn()?;
        if let Some(ref op_path) = self.db_path {
            // Release active SQLite connection & WAL/SHM locks
            let dummy = Connection::open_in_memory()?;
            let old_conn = std::mem::replace(&mut *guard, dummy);
            drop(old_conn);

            let rollback_path = op_path.with_extension("db.rollback_tmp");
            if let Err(e) = std::fs::copy(op_path, &rollback_path) {
                let reopened = Connection::open(op_path)?;
                Self::configure_connection(&reopened, true)?;
                *guard = reopened;
                return Err(CoreError::Internal(format!(
                    "Failed to stage rollback safety copy: {e}"
                )));
            }

            let wal_path = PathBuf::from(format!("{}-wal", op_path.display()));
            let shm_path = PathBuf::from(format!("{}-shm", op_path.display()));
            let _ = std::fs::remove_file(&wal_path);
            let _ = std::fs::remove_file(&shm_path);

            if let Err(e) = std::fs::copy(verified_staging_path, op_path) {
                let _ = std::fs::copy(&rollback_path, op_path);
                let _ = std::fs::remove_file(&rollback_path);
                let reopened = Connection::open(op_path)?;
                Self::configure_connection(&reopened, true)?;
                *guard = reopened;
                return Err(CoreError::Internal(format!(
                    "Failed to replace operational database; original preserved: {e}"
                )));
            }

            match Connection::open(op_path) {
                Ok(new_conn) => {
                    if let Err(e) = Self::configure_connection(&new_conn, true) {
                        drop(new_conn);
                        let _ = std::fs::copy(&rollback_path, op_path);
                        let _ = std::fs::remove_file(&rollback_path);
                        let reopened = Connection::open(op_path)?;
                        Self::configure_connection(&reopened, true)?;
                        *guard = reopened;
                        return Err(e);
                    }
                    *guard = new_conn;
                    let _ = std::fs::remove_file(&rollback_path);
                    Ok(())
                }
                Err(e) => {
                    let _ = std::fs::copy(&rollback_path, op_path);
                    let _ = std::fs::remove_file(&rollback_path);
                    let reopened = Connection::open(op_path)?;
                    Self::configure_connection(&reopened, true)?;
                    *guard = reopened;
                    Err(CoreError::Internal(format!(
                        "Failed to reopen restored database; original preserved: {e}"
                    )))
                }
            }
        } else {
            // In-memory DB restore (used in unit tests)
            let src = Connection::open(verified_staging_path)?;
            {
                let backup = rusqlite::backup::Backup::new(&src, &mut *guard)?;
                backup.run_to_completion(250, std::time::Duration::from_millis(0), None)?;
            }
            Ok(())
        }
    }
}
