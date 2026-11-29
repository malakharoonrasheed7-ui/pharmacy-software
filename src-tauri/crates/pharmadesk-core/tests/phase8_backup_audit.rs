use std::fs;
use std::path::Path;

use pharmadesk_core::commands::audit_logs::{
    export_audit_logs_csv, list_audit_logs, verify_audit_chain, AuditLogFilter,
};
use pharmadesk_core::commands::auth::{
    initialize_pharmacy_and_admin, login, logout, InitializeSetupInput, LoginInput,
};
use pharmadesk_core::commands::backup::{
    create_backup, delete_backup, get_backup_overview, preview_retention_prune, prune_backups,
    restore_backup, run_auto_backup_on_close, verify_backup_file, CreateBackupInput,
    RestoreBackupInput,
};
use pharmadesk_core::commands::medicines::{upsert_medicine, UpsertMedicineInput};
use pharmadesk_core::commands::settings::{
    update_security_and_backup_settings, UpdateSecurityBackupInput,
};
use pharmadesk_core::error::CoreError;
use pharmadesk_core::security::hash_password;
use pharmadesk_core::AppContext;
use rusqlite::Connection;
use tempfile::TempDir;
use uuid::Uuid;

fn setup_admin_ctx() -> (AppContext, TempDir) {
    let dir = TempDir::new().unwrap();
    let ctx = AppContext::open(dir.path().to_path_buf()).unwrap();
    initialize_pharmacy_and_admin(
        &ctx,
        InitializeSetupInput {
            pharmacy_name: "Al-Shifa Pharmacy".to_string(),
            owner_name: "Dr. Tariq".to_string(),
            pharmacy_phone: Some("0300-1112233".to_string()),
            pharmacy_address: Some("Main Boulevard".to_string()),
            license_no: Some("PH-8899".to_string()),
            currency_code: Some("PKR".to_string()),
            currency_symbol: Some("Rs.".to_string()),
            timezone: Some("Asia/Karachi".to_string()),
            admin_full_name: "Dr. Tariq".to_string(),
            admin_username: "admin".to_string(),
            admin_password: "StrongPassword!123".to_string(),
        },
    )
    .unwrap();
    (ctx, dir)
}

fn create_cashier_and_login(ctx: &AppContext) {
    logout(ctx).unwrap();
    let cashier_id = Uuid::new_v4().to_string();
    let hash = hash_password("CashierPass!123").unwrap();
    let now = chrono::Utc::now().to_rfc3339();
    ctx.db
        .with_tx(|tx| {
            let role_id = "role-cashier";
            let branch_id: String =
                tx.query_row("SELECT id FROM branches LIMIT 1", [], |r| r.get(0))?;
            tx.execute(
                "INSERT INTO users (id, branch_id, username, full_name, password_hash, is_active, created_at, updated_at)
                 VALUES (?1, ?2, 'cashier1', 'Cashier One', ?3, 1, ?4, ?4)",
                rusqlite::params![cashier_id, branch_id, hash, now],
            )?;
            tx.execute(
                "INSERT INTO user_roles (user_id, role_id) VALUES (?1, ?2)",
                rusqlite::params![cashier_id, role_id],
            )?;
            Ok(())
        })
        .unwrap();

    login(
        ctx,
        LoginInput {
            username: "cashier1".to_string(),
            password: "CashierPass!123".to_string(),
        },
    )
    .unwrap();
}

fn sample_medicine(sku: &str, name: &str) -> UpsertMedicineInput {
    UpsertMedicineInput {
        id: None,
        sku: Some(sku.to_string()),
        name: name.to_string(),
        brand_name: Some(name.to_string()),
        generic_id: None,
        manufacturer_id: None,
        category_id: None,
        dosage_form: Some("Tablet".to_string()),
        strength: Some("500mg".to_string()),
        packaging: None,
        base_unit_id: None,
        pack_size: Some(10),
        barcode: None,
        default_purchase_price_minor: 1000,
        default_selling_price_minor: 1500,
        tax_rate_id: Some("tax-exempt".to_string()),
        reorder_level: 5,
        prescription_type: "OTC".to_string(),
        is_active: Some(true),
        description: None,
    }
}

#[test]
fn wal_backup_manifest_verification_and_security_guards() {
    let (ctx, dir) = setup_admin_ctx();

    upsert_medicine(&ctx, sample_medicine("MED-801", "Panadol Extra")).unwrap();

    // 1. Create backup in default folder
    let created = create_backup(
        &ctx,
        Some(CreateBackupInput {
            destination_dir: None,
            file_name: Some("daily_snap.db".to_string()),
            trigger_label: Some("MANUAL".to_string()),
            notes: Some("Pre-close snapshot".to_string()),
            min_free_bytes_override: None,
        }),
    )
    .unwrap();
    assert_eq!(created.file_name, "daily_snap.db");
    assert_eq!(created.integrity_status, "VERIFIED");
    assert!(Path::new(&created.file_path).exists());
    assert!(Path::new(created.manifest_path.as_ref().unwrap()).exists());

    // 2. Verify backup passes SHA-256, PRAGMA integrity_check, FK check, schema, pharmacy
    let verification =
        verify_backup_file(&ctx, &created.file_path, created.manifest_path.as_deref()).unwrap();
    assert!(verification.valid);
    assert!(verification.checksum_matches_manifest);
    assert!(verification.integrity_ok);
    assert!(verification.foreign_keys_ok);
    assert!(verification.schema_compatible);
    assert!(verification.pharmacy_matches);

    // 3. Duplicate filename rejected
    let dup_err = create_backup(
        &ctx,
        Some(CreateBackupInput {
            destination_dir: None,
            file_name: Some("daily_snap.db".to_string()),
            trigger_label: None,
            notes: None,
            min_free_bytes_override: None,
        }),
    )
    .unwrap_err();
    assert!(matches!(dup_err, CoreError::Conflict(_)));

    // 4. Missing destination directory rejected
    let missing_dir = dir.path().join("does-not-exist");
    let missing_err = create_backup(
        &ctx,
        Some(CreateBackupInput {
            destination_dir: Some(missing_dir.to_string_lossy().to_string()),
            file_name: None,
            trigger_label: None,
            notes: None,
            min_free_bytes_override: None,
        }),
    )
    .unwrap_err();
    assert!(matches!(missing_err, CoreError::NotFound(_)));

    // 5. Path traversal rejected
    let traversal_err = create_backup(
        &ctx,
        Some(CreateBackupInput {
            destination_dir: Some(format!("{}/../escape", dir.path().display())),
            file_name: None,
            trigger_label: None,
            notes: None,
            min_free_bytes_override: None,
        }),
    )
    .unwrap_err();
    assert!(matches!(traversal_err, CoreError::Validation(_)));

    // 6. Insufficient disk space rejected
    let space_err = create_backup(
        &ctx,
        Some(CreateBackupInput {
            destination_dir: None,
            file_name: Some("space_fail.db".to_string()),
            trigger_label: None,
            notes: None,
            min_free_bytes_override: Some(u64::MAX / 2),
        }),
    )
    .unwrap_err();
    assert!(matches!(space_err, CoreError::Validation(_)));

    // 7. Symlink target rejected (Unix)
    #[cfg(unix)]
    {
        let real_target = dir.path().join("real_backup_dir");
        fs::create_dir_all(&real_target).unwrap();
        let symlink_dir = dir.path().join("symlink_backup_dir");
        std::os::unix::fs::symlink(&real_target, &symlink_dir).unwrap();
        let sym_err = create_backup(
            &ctx,
            Some(CreateBackupInput {
                destination_dir: Some(symlink_dir.to_string_lossy().to_string()),
                file_name: None,
                trigger_label: None,
                notes: None,
                min_free_bytes_override: None,
            }),
        )
        .unwrap_err();
        assert!(matches!(sym_err, CoreError::Validation(_)));
    }
}

#[test]
fn restore_workflow_safety_snapshot_and_tamper_rejections() {
    let (ctx, dir) = setup_admin_ctx();

    upsert_medicine(&ctx, sample_medicine("BASE-01", "Baseline Med")).unwrap();

    let backup = create_backup(
        &ctx,
        Some(CreateBackupInput {
            destination_dir: None,
            file_name: Some("baseline.db".to_string()),
            trigger_label: Some("MANUAL".to_string()),
            notes: None,
            min_free_bytes_override: None,
        }),
    )
    .unwrap();

    upsert_medicine(&ctx, sample_medicine("POST-02", "Post Backup Med")).unwrap();

    // Confirmation flag required
    let unconfirmed = restore_backup(
        &ctx,
        RestoreBackupInput {
            backup_path: backup.file_path.clone(),
            manifest_path: backup.manifest_path.clone(),
            confirm: false,
        },
    )
    .unwrap_err();
    assert!(matches!(unconfirmed, CoreError::Validation(_)));

    // Tampered copy must fail verification & restore without touching live DB
    let tampered_path = dir.path().join("tampered.db");
    fs::copy(&backup.file_path, &tampered_path).unwrap();
    let mut bytes = fs::read(&tampered_path).unwrap();
    let mid = bytes.len() / 2;
    bytes[mid] ^= 0xFF;
    fs::write(&tampered_path, bytes).unwrap();
    let tampered_ver = verify_backup_file(
        &ctx,
        tampered_path.to_str().unwrap(),
        backup.manifest_path.as_deref(),
    )
    .unwrap();
    assert!(!tampered_ver.valid);
    assert!(!tampered_ver.checksum_matches_manifest);
    assert!(restore_backup(
        &ctx,
        RestoreBackupInput {
            backup_path: tampered_path.to_string_lossy().to_string(),
            manifest_path: backup.manifest_path.clone(),
            confirm: true,
        },
    )
    .is_err());

    // Wrong pharmacy ID copy must fail
    let wrong_pharm_path = dir.path().join("wrong_pharmacy.db");
    fs::copy(&backup.file_path, &wrong_pharm_path).unwrap();
    {
        let conn = Connection::open(&wrong_pharm_path).unwrap();
        conn.execute_batch("PRAGMA foreign_keys = OFF; UPDATE pharmacies SET id = 'other-pharmacy-id';")
            .unwrap();
    }
    let wrong_ver = verify_backup_file(&ctx, wrong_pharm_path.to_str().unwrap(), None).unwrap();
    assert!(!wrong_ver.valid);
    assert!(!wrong_ver.pharmacy_matches);

    // Incompatible future schema version must fail
    let future_schema_path = dir.path().join("future_schema.db");
    fs::copy(&backup.file_path, &future_schema_path).unwrap();
    {
        let conn = Connection::open(&future_schema_path).unwrap();
        conn.execute(
            "INSERT INTO _schema_migrations (version, name, applied_at) VALUES (999, 'future', '2030-01-01T00:00:00Z')",
            [],
        )
        .unwrap();
    }
    let future_ver = verify_backup_file(&ctx, future_schema_path.to_str().unwrap(), None).unwrap();
    assert!(!future_ver.valid);
    assert!(!future_ver.schema_compatible);

    // Valid restore succeeds, removes POST-02, preserves BASE-01, creates PRE_RESTORE snapshot
    let restored = restore_backup(
        &ctx,
        RestoreBackupInput {
            backup_path: backup.file_path.clone(),
            manifest_path: backup.manifest_path.clone(),
            confirm: true,
        },
    )
    .unwrap();
    assert!(restored.restored);
    assert!(restored.integrity_ok);
    assert!(restored.foreign_keys_ok);
    assert!(!restored.pre_restore_backup_file.is_empty());

    let (base_count, post_count): (i64, i64) = ctx
        .db
        .with_tx(|tx| {
            let base: i64 = tx.query_row(
                "SELECT COUNT(*) FROM medicines WHERE sku = 'BASE-01'",
                [],
                |r| r.get(0),
            )?;
            let post: i64 = tx.query_row(
                "SELECT COUNT(*) FROM medicines WHERE sku = 'POST-02'",
                [],
                |r| r.get(0),
            )?;
            Ok((base, post))
        })
        .unwrap();
    assert_eq!(base_count, 1);
    assert_eq!(post_count, 0);

    let logs = list_audit_logs(
        &ctx,
        Some(AuditLogFilter {
            action: Some("BACKUP_RESTORED".to_string()),
            ..Default::default()
        }),
    )
    .unwrap();
    assert_eq!(logs.total, 1);
}

#[test]
fn retention_pruning_auto_backup_on_close_and_delete() {
    let (ctx, _dir) = setup_admin_ctx();

    update_security_and_backup_settings(
        &ctx,
        UpdateSecurityBackupInput {
            inactivity_lock_minutes: 15,
            failed_login_max_attempts: 5,
            failed_login_lockout_minutes: 15,
            backup_directory: None,
            backup_retention_count: 2,
            backup_auto_on_close: true,
        },
    )
    .unwrap();

    let b1 = create_backup(
        &ctx,
        Some(CreateBackupInput {
            file_name: Some("b1.db".to_string()),
            ..Default::default()
        }),
    )
    .unwrap();
    let _b2 = create_backup(
        &ctx,
        Some(CreateBackupInput {
            file_name: Some("b2.db".to_string()),
            ..Default::default()
        }),
    )
    .unwrap();
    let _b3 = create_backup(
        &ctx,
        Some(CreateBackupInput {
            file_name: Some("b3.db".to_string()),
            ..Default::default()
        }),
    )
    .unwrap();

    let preview = preview_retention_prune(&ctx).unwrap();
    assert_eq!(preview.retention_count, 2);
    assert_eq!(preview.verified_count, 3);
    assert_eq!(preview.candidates.len(), 1);
    assert_eq!(preview.candidates[0].id, b1.id);

    let pruned = prune_backups(&ctx).unwrap();
    assert_eq!(pruned, 1);
    assert!(!Path::new(&b1.file_path).exists());

    // Recent backup (<60s) skips duplicate auto-backup; older backup triggers AUTO_ON_CLOSE
    assert!(run_auto_backup_on_close(&ctx).unwrap().is_none());
    ctx.db
        .with_tx(|tx| {
            tx.execute("UPDATE backups SET created_at = '2026-01-01T00:00:00Z'", [])?;
            Ok(())
        })
        .unwrap();
    let auto_created = run_auto_backup_on_close(&ctx).unwrap();
    assert!(auto_created.is_some());
    assert_eq!(auto_created.unwrap().trigger_label, "AUTO_ON_CLOSE");

    // Delete individual backup
    let overview = get_backup_overview(&ctx).unwrap();
    let target_id = overview.history.last().unwrap().id.clone();
    delete_backup(&ctx, &target_id).unwrap();
    let after = get_backup_overview(&ctx).unwrap();
    assert!(after.history.iter().all(|b| b.id != target_id));
}

#[test]
fn audit_pagination_filters_export_hash_chain_and_rbac() {
    let (ctx, _dir) = setup_admin_ctx();

    create_backup(
        &ctx,
        Some(CreateBackupInput {
            file_name: Some("audit_test.db".to_string()),
            ..Default::default()
        }),
    )
    .unwrap();

    // Hash chain is valid
    let chain = verify_audit_chain(&ctx).unwrap();
    assert!(chain.valid);
    assert!(chain.checked_count >= 2);
    assert_eq!(chain.legacy_unchained_count, 0);

    // Filter + pagination
    let filtered = list_audit_logs(
        &ctx,
        Some(AuditLogFilter {
            module: Some("BACKUP".to_string()),
            action: Some("BACKUP_CREATED".to_string()),
            limit: Some(10),
            offset: Some(0),
            ..Default::default()
        }),
    )
    .unwrap();
    assert_eq!(filtered.total, 1);
    assert_eq!(filtered.items[0].role_snapshot.as_deref(), Some("OWNER"));

    // CSV export
    let csv = export_audit_logs_csv(&ctx, AuditLogFilter::default()).unwrap();
    assert!(csv.row_count >= 2);
    assert!(Path::new(&csv.file_path).exists());
    let csv_text = String::from_utf8(csv.bytes).unwrap();
    assert!(csv_text.contains("BACKUP_CREATED"));

    // Cashier RBAC rejections
    create_cashier_and_login(&ctx);
    assert!(matches!(
        get_backup_overview(&ctx),
        Err(CoreError::PermissionDenied(_))
    ));
    assert!(matches!(
        create_backup(&ctx, Some(CreateBackupInput::default())),
        Err(CoreError::PermissionDenied(_))
    ));
    assert!(matches!(
        list_audit_logs(&ctx, Some(AuditLogFilter::default())),
        Err(CoreError::PermissionDenied(_))
    ));
    assert!(matches!(
        verify_audit_chain(&ctx),
        Err(CoreError::PermissionDenied(_))
    ));
    assert!(matches!(
        export_audit_logs_csv(&ctx, AuditLogFilter::default()),
        Err(CoreError::PermissionDenied(_))
    ));
}

#[test]
fn upgrade_from_v1_v6_to_v7_preserves_legacy_audit_rows_and_chains_new_ones() {
    let dir = TempDir::new().unwrap();
    let db_path = dir.path().join("data").join("pharmadesk.db");
    fs::create_dir_all(db_path.parent().unwrap()).unwrap();

    {
        let conn = Connection::open(&db_path).unwrap();
        conn.execute_batch(
            "PRAGMA foreign_keys = ON;
             CREATE TABLE _schema_migrations (
               version INTEGER PRIMARY KEY,
               name TEXT NOT NULL,
               applied_at TEXT NOT NULL
             );",
        )
        .unwrap();

        let migrations = [
            (1i64, "0001_init", include_str!("../migrations/0001_init.sql")),
            (
                2i64,
                "0002_inventory",
                include_str!("../migrations/0002_inventory.sql"),
            ),
            (
                3i64,
                "0003_purchasing",
                include_str!("../migrations/0003_purchasing.sql"),
            ),
            (4i64, "0004_pos", include_str!("../migrations/0004_pos.sql")),
            (
                5i64,
                "0005_accounts",
                include_str!("../migrations/0005_accounts.sql"),
            ),
            (
                6i64,
                "0006_dashboard_settings",
                include_str!("../migrations/0006_dashboard_settings.sql"),
            ),
        ];

        for (ver, name, sql) in migrations {
            conn.execute_batch(sql).unwrap();
            conn.execute(
                "INSERT INTO _schema_migrations (version, name, applied_at) VALUES (?1, ?2, '2026-01-01T00:00:00Z')",
                rusqlite::params![ver, name],
            )
            .unwrap();
        }

        // Insert a legacy pre-v7 audit row (without prev_hash / entry_hash)
        conn.execute(
            "INSERT INTO audit_logs (id, user_id, username, action, module, summary, created_at)
             VALUES ('legacy-audit-1', NULL, 'legacy_admin', 'LEGACY_ACTION', 'SYSTEM', 'Pre-v7 entry', '2026-01-01T00:00:00Z')",
            [],
        )
        .unwrap();
    }

    let ctx = AppContext::open(dir.path().to_path_buf()).unwrap();
    assert_eq!(ctx.db.schema_version().unwrap(), 8);
    assert!(ctx.db.integrity_check().unwrap().0);

    initialize_pharmacy_and_admin(
        &ctx,
        InitializeSetupInput {
            pharmacy_name: "Legacy Pharmacy".to_string(),
            owner_name: "Owner".to_string(),
            pharmacy_phone: None,
            pharmacy_address: None,
            license_no: None,
            currency_code: Some("PKR".to_string()),
            currency_symbol: Some("Rs.".to_string()),
            timezone: Some("Asia/Karachi".to_string()),
            admin_full_name: "Owner".to_string(),
            admin_username: "owner".to_string(),
            admin_password: "StrongPassword!123".to_string(),
        },
    )
    .unwrap();

    let chain = verify_audit_chain(&ctx).unwrap();
    assert!(chain.valid);
    assert_eq!(chain.legacy_unchained_count, 1);
    assert!(chain.checked_count >= 1);
}
