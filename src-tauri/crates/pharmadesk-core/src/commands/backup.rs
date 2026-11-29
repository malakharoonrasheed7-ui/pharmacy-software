use std::fs;
use std::path::{Component, Path, PathBuf};

use chrono::{DateTime, Utc};
use rusqlite::{Connection, OpenFlags, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::json;
use uuid::Uuid;

use crate::audit::{record_audit, sha256_file};
use crate::db::Database;
use crate::error::{CoreError, CoreResult};
use crate::AppContext;

const REQUIRED_TABLES: &[&str] = &[
    "pharmacies",
    "branches",
    "users",
    "roles",
    "permissions",
    "medicines",
    "medicine_batches",
    "sales",
    "audit_logs",
    "financial_transactions",
    "_schema_migrations",
];

fn clean_opt(s: Option<&str>) -> Option<String> {
    s.map(str::trim)
        .filter(|v| !v.is_empty())
        .map(str::to_string)
}

fn validate_no_traversal(p: &Path) -> CoreResult<()> {
    for comp in p.components() {
        if matches!(comp, Component::ParentDir) {
            return Err(CoreError::Validation(
                "Path traversal ('..') is not allowed in backup paths.".to_string(),
            ));
        }
    }
    Ok(())
}

fn validate_filename(name: &str) -> CoreResult<String> {
    let trimmed = name.trim();
    if trimmed.is_empty()
        || trimmed.contains('/')
        || trimmed.contains('\\')
        || trimmed.contains("..")
    {
        return Err(CoreError::Validation(
            "Invalid backup filename.".to_string(),
        ));
    }
    Ok(trimmed.to_string())
}

#[cfg(unix)]
fn check_available_disk_bytes(dir: &Path) -> Option<u64> {
    use std::ffi::CString;
    use std::mem::MaybeUninit;
    let c_path = CString::new(dir.to_string_lossy().as_bytes()).ok()?;
    let mut stat = MaybeUninit::<libc_statvfs>::uninit();
    extern "C" {
        fn statvfs(path: *const i8, buf: *mut libc_statvfs) -> i32;
    }
    #[repr(C)]
    struct libc_statvfs {
        f_bsize: u64,
        f_frsize: u64,
        f_blocks: u64,
        f_bfree: u64,
        f_bavail: u64,
        _rest: [u64; 16],
    }
    let rc = unsafe { statvfs(c_path.as_ptr(), stat.as_mut_ptr()) };
    if rc == 0 {
        let s = unsafe { stat.assume_init() };
        Some(s.f_bavail.saturating_mul(s.f_frsize))
    } else {
        None
    }
}

#[cfg(not(unix))]
fn check_available_disk_bytes(_dir: &Path) -> Option<u64> {
    None
}

fn resolve_and_validate_dest_dir(
    ctx: &AppContext,
    explicit_dir: Option<&str>,
    create_if_default: bool,
) -> CoreResult<PathBuf> {
    let configured_dir: Option<String> = {
        let conn = ctx.db.lock_conn()?;
        conn.query_row(
            "SELECT backup_directory FROM pharmacy_settings LIMIT 1",
            [],
            |r| r.get(0),
        )
        .optional()?
        .flatten()
    };

    let target = if let Some(d) = clean_opt(explicit_dir) {
        let p = PathBuf::from(&d);
        validate_no_traversal(&p)?;
        if !p.exists() {
            return Err(CoreError::NotFound(format!(
                "Backup destination directory does not exist or removable drive is unavailable: {}",
                p.display()
            )));
        }
        p
    } else if let Some(d) = clean_opt(configured_dir.as_deref()) {
        let p = PathBuf::from(&d);
        validate_no_traversal(&p)?;
        if !p.exists() {
            return Err(CoreError::NotFound(format!(
                "Configured backup directory is unavailable: {}",
                p.display()
            )));
        }
        p
    } else {
        let p = ctx.data_dir.join("backups");
        if create_if_default {
            fs::create_dir_all(&p)
                .map_err(|e| CoreError::Internal(format!("Failed to create backup dir: {e}")))?;
        }
        p
    };

    if let Ok(meta) = fs::symlink_metadata(&target) {
        if meta.file_type().is_symlink() {
            return Err(CoreError::Validation(
                "Symbolic-link backup destination directories are not permitted.".to_string(),
            ));
        }
        if !meta.is_dir() {
            return Err(CoreError::Validation(
                "Backup destination must be a directory.".to_string(),
            ));
        }
    }

    // Probe writeability without leaving stray files
    let probe = target.join(format!(".write_probe_{}", Uuid::new_v4()));
    fs::write(&probe, b"ok").map_err(|e| {
        CoreError::Validation(format!(
            "Backup destination is not writable ({}): {e}",
            target.display()
        ))
    })?;
    let _ = fs::remove_file(&probe);

    Ok(target)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupManifestDto {
    pub backup_id: String,
    pub file_name: String,
    pub created_at: String,
    pub app_version: String,
    pub schema_version: i64,
    pub checksum_sha256: String,
    pub size_bytes: u64,
    pub pharmacy_id: Option<String>,
    pub pharmacy_name: Option<String>,
    pub status: String,
    pub trigger_type: String,
    pub trigger_label: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupRecordDto {
    pub id: String,
    pub file_name: String,
    pub file_path: String,
    pub manifest_path: Option<String>,
    pub size_bytes: i64,
    pub sha256_checksum: String,
    pub trigger_type: String,
    pub trigger_label: String,
    pub integrity_status: String,
    pub app_version: Option<String>,
    pub schema_version: Option<i64>,
    pub pharmacy_id: Option<String>,
    pub pharmacy_name: Option<String>,
    pub created_by_username: Option<String>,
    pub created_at: String,
    pub file_exists: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupOverviewDto {
    pub backup_directory: String,
    pub retention_count: i64,
    pub auto_on_close: bool,
    pub total_count: usize,
    pub verified_count: usize,
    pub last_backup: Option<BackupRecordDto>,
    pub history: Vec<BackupRecordDto>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateBackupInput {
    pub destination_dir: Option<String>,
    pub file_name: Option<String>,
    pub trigger_label: Option<String>, // MANUAL | SCHEDULED | PRE_RESTORE | AUTO_ON_CLOSE
    pub notes: Option<String>,
    pub min_free_bytes_override: Option<u64>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupVerificationDto {
    pub valid: bool,
    pub file_name: String,
    pub checksum_sha256: String,
    pub checksum_matches_manifest: bool,
    pub integrity_ok: bool,
    pub foreign_keys_ok: bool,
    pub schema_compatible: bool,
    pub pharmacy_matches: bool,
    pub schema_version: i64,
    pub pharmacy_id: Option<String>,
    pub pharmacy_name: Option<String>,
    pub created_at: Option<String>,
    pub size_bytes: u64,
    pub error_message: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RestoreBackupInput {
    pub backup_path: String,
    pub manifest_path: Option<String>,
    pub confirm: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RestoreResultDto {
    pub restored: bool,
    pub pre_restore_backup_file: String,
    pub restored_schema_version: i64,
    pub integrity_ok: bool,
    pub foreign_keys_ok: bool,
    pub message: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RetentionPrunePreviewDto {
    pub retention_count: i64,
    pub verified_count: usize,
    pub candidates: Vec<BackupRecordDto>,
}

fn verify_sqlite_backup_file(path: &Path) -> CoreResult<(bool, bool, i64, Option<String>, Option<String>, Option<String>)> {
    let conn = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)
        .map_err(|e| CoreError::Validation(format!("Cannot open backup SQLite file: {e}")))?;

    let integrity: String = conn
        .query_row("PRAGMA integrity_check(1)", [], |r| r.get(0))
        .unwrap_or_else(|_| "error".to_string());
    let integrity_ok = integrity.eq_ignore_ascii_case("ok");

    let fk_bad: Option<String> = conn
        .query_row("PRAGMA foreign_key_check", [], |r| r.get::<_, String>(0))
        .ok();
    let fk_ok = fk_bad.is_none();

    for req_tbl in REQUIRED_TABLES {
        let exists: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name=?1",
                rusqlite::params![req_tbl],
                |r| r.get(0),
            )
            .unwrap_or(0);
        if exists == 0 {
            return Ok((
                false,
                fk_ok,
                0,
                None,
                None,
                Some(format!("Required table '{req_tbl}' missing in backup.")),
            ));
        }
    }

    let schema_ver: i64 = conn
        .query_row(
            "SELECT COALESCE(MAX(version), 0) FROM _schema_migrations",
            [],
            |r| r.get(0),
        )
        .unwrap_or(0);

    let pharm: Option<(String, String)> = conn
        .query_row(
            "SELECT id, name FROM pharmacies WHERE is_active = 1 ORDER BY created_at ASC LIMIT 1",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()
        .unwrap_or(None);

    let (pid, pname) = match pharm {
        Some((id, name)) => (Some(id), Some(name)),
        None => (None, None),
    };

    Ok((integrity_ok, fk_ok, schema_ver, pid, pname, None))
}

pub fn create_backup(
    ctx: &AppContext,
    input: Option<CreateBackupInput>,
) -> CoreResult<BackupRecordDto> {
    let user = ctx
        .session
        .require_any_permission(&["backup.create", "backup.manage"])?;
    let inp = input.unwrap_or_default();
    let trigger_label = clean_opt(inp.trigger_label.as_deref())
        .unwrap_or_else(|| "MANUAL".to_string())
        .to_uppercase();
    let trigger_type = match trigger_label.as_str() {
        "PRE_RESTORE" => "PRE_RESTORE",
        "SCHEDULED" | "AUTO_ON_CLOSE" => "SCHEDULED",
        _ => "MANUAL",
    };

    let dest_dir = resolve_and_validate_dest_dir(ctx, inp.destination_dir.as_deref(), true)?;

    // Check available disk space
    let min_needed = inp.min_free_bytes_override.unwrap_or(1024 * 1024); // at least 1 MB
    if let Some(avail) = check_available_disk_bytes(&dest_dir) {
        if avail < min_needed {
            return Err(CoreError::Validation(format!(
                "Insufficient disk space at {} (available: {} bytes, required: {} bytes).",
                dest_dir.display(),
                avail,
                min_needed
            )));
        }
    }

    let stamp = Utc::now().format("%Y%m%d_%H%M%S_%3f");
    let final_name = match clean_opt(inp.file_name.as_deref()) {
        Some(n) => validate_filename(&n)?,
        None => format!("pharmadesk_backup_{stamp}.db"),
    };
    let final_path = dest_dir.join(&final_name);
    if final_path.exists() {
        return Err(CoreError::Conflict(format!(
            "Backup file '{final_name}' already exists; refusing to overwrite."
        )));
    }

    let tmp_path = dest_dir.join(format!(".{final_name}.{}.tmp", Uuid::new_v4()));
    if let Err(e) = ctx.db.backup_to_file(&tmp_path) {
        let _ = fs::remove_file(&tmp_path);
        return Err(e);
    }

    // Verify temporary backup before promoting to final destination
    let (integrity_ok, fk_ok, schema_ver, pharm_id, pharm_name, tbl_err) =
        verify_sqlite_backup_file(&tmp_path)?;
    if !integrity_ok || !fk_ok || tbl_err.is_some() {
        let _ = fs::remove_file(&tmp_path);
        return Err(CoreError::Internal(format!(
            "Backup verification failed: integrity_ok={integrity_ok}, fk_ok={fk_ok}, err={tbl_err:?}"
        )));
    }

    let checksum = sha256_file(&tmp_path)?;
    let size_bytes = fs::metadata(&tmp_path)
        .map(|m| m.len())
        .map_err(|e| CoreError::Internal(format!("Failed to stat backup: {e}")))?;

    fs::rename(&tmp_path, &final_path).map_err(|e| {
        let _ = fs::remove_file(&tmp_path);
        CoreError::Internal(format!("Failed to finalize backup file: {e}"))
    })?;

    let backup_id = Uuid::new_v4().to_string();
    let created_at = Utc::now().to_rfc3339();
    let app_version = env!("CARGO_PKG_VERSION").to_string();

    let manifest = BackupManifestDto {
        backup_id: backup_id.clone(),
        file_name: final_name.clone(),
        created_at: created_at.clone(),
        app_version: app_version.clone(),
        schema_version: schema_ver,
        checksum_sha256: checksum.clone(),
        size_bytes,
        pharmacy_id: pharm_id.clone(),
        pharmacy_name: pharm_name.clone(),
        status: "VERIFIED".to_string(),
        trigger_type: trigger_type.to_string(),
        trigger_label: trigger_label.clone(),
    };

    let manifest_path = dest_dir.join(format!("{final_name}.manifest.json"));
    let manifest_tmp = dest_dir.join(format!(".{final_name}.manifest.tmp"));
    let manifest_json = serde_json::to_string_pretty(&manifest)
        .map_err(|e| CoreError::Internal(e.to_string()))?;
    fs::write(&manifest_tmp, manifest_json.as_bytes())
        .and_then(|_| fs::rename(&manifest_tmp, &manifest_path))
        .map_err(|e| {
            let _ = fs::remove_file(&manifest_tmp);
            CoreError::Internal(format!("Failed to write backup manifest: {e}"))
        })?;

    let final_path_str = final_path.to_string_lossy().to_string();
    let manifest_path_str = manifest_path.to_string_lossy().to_string();

    ctx.db.with_tx(|tx| {
        tx.execute(
            "INSERT INTO backups (
                id, file_path, file_name, manifest_path, size_bytes, sha256_checksum,
                trigger_type, trigger_label, integrity_status, app_version, schema_version,
                pharmacy_id, pharmacy_name, notes, is_deleted, created_by, created_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 'VERIFIED', ?9, ?10, ?11, ?12, ?13, 0, ?14, ?15)",
            rusqlite::params![
                backup_id,
                final_path_str,
                final_name,
                manifest_path_str,
                size_bytes as i64,
                checksum,
                trigger_type,
                trigger_label,
                app_version,
                schema_ver,
                pharm_id,
                pharm_name,
                clean_opt(inp.notes.as_deref()),
                user.user_id,
                created_at,
            ],
        )?;
        record_audit(
            tx,
            Some(&user.user_id),
            &user.username,
            "BACKUP_CREATED",
            "backup",
            Some("backup"),
            Some(&backup_id),
            &format!("Created verified {trigger_label} backup ({final_name})"),
            Some(&json!({
                "fileName": final_name,
                "sizeBytes": size_bytes,
                "schemaVersion": schema_ver,
                "triggerLabel": trigger_label
            })),
        )?;
        Ok(())
    })?;

    Ok(BackupRecordDto {
        id: backup_id,
        file_name: final_name,
        file_path: final_path_str,
        manifest_path: Some(manifest_path_str),
        size_bytes: size_bytes as i64,
        sha256_checksum: checksum,
        trigger_type: trigger_type.to_string(),
        trigger_label,
        integrity_status: "VERIFIED".to_string(),
        app_version: Some(app_version),
        schema_version: Some(schema_ver),
        pharmacy_id: pharm_id,
        pharmacy_name: pharm_name,
        created_by_username: Some(user.username),
        created_at,
        file_exists: true,
    })
}

pub fn get_backup_overview(ctx: &AppContext) -> CoreResult<BackupOverviewDto> {
    ctx.session
        .require_any_permission(&["backup.view", "backup.manage"])?;
    let conn = ctx.db.lock_conn()?;
    let (cfg_dir, retention_count, auto_on_close): (Option<String>, i64, bool) = conn
        .query_row(
            "SELECT backup_directory, COALESCE(backup_retention_count, 10), COALESCE(backup_auto_on_close, 0)
             FROM pharmacy_settings LIMIT 1",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get::<_, i64>(2)? == 1)),
        )
        .optional()?
        .unwrap_or((None, 10, false));

    let backup_directory = clean_opt(cfg_dir.as_deref())
        .unwrap_or_else(|| ctx.data_dir.join("backups").to_string_lossy().to_string());

    let mut stmt = conn.prepare(
        "SELECT b.id, b.file_name, b.file_path, b.manifest_path, b.size_bytes,
                b.sha256_checksum, b.trigger_type, COALESCE(b.trigger_label, b.trigger_type),
                b.integrity_status, b.app_version, b.schema_version, b.pharmacy_id,
                b.pharmacy_name, u.username, b.created_at
         FROM backups b
         LEFT JOIN users u ON u.id = b.created_by
         WHERE b.is_deleted = 0
         ORDER BY b.created_at DESC, b.rowid DESC
         LIMIT 200",
    )?;
    let history = stmt
        .query_map([], |r| {
            let fpath: String = r.get(2)?;
            Ok(BackupRecordDto {
                id: r.get(0)?,
                file_name: r.get(1)?,
                file_exists: Path::new(&fpath).exists(),
                file_path: fpath,
                manifest_path: r.get(3)?,
                size_bytes: r.get(4)?,
                sha256_checksum: r.get(5)?,
                trigger_type: r.get(6)?,
                trigger_label: r.get(7)?,
                integrity_status: r.get(8)?,
                app_version: r.get(9)?,
                schema_version: r.get(10)?,
                pharmacy_id: r.get(11)?,
                pharmacy_name: r.get(12)?,
                created_by_username: r.get(13)?,
                created_at: r.get(14)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;

    let total_count = history.len();
    let verified_count = history
        .iter()
        .filter(|b| b.integrity_status == "VERIFIED" && b.file_exists)
        .count();
    let last_backup = history
        .iter()
        .find(|b| b.integrity_status == "VERIFIED")
        .cloned();

    Ok(BackupOverviewDto {
        backup_directory,
        retention_count,
        auto_on_close,
        total_count,
        verified_count,
        last_backup,
        history,
    })
}

pub fn verify_backup_file(
    ctx: &AppContext,
    backup_path: &str,
    manifest_path: Option<&str>,
) -> CoreResult<BackupVerificationDto> {
    ctx.session
        .require_any_permission(&["backup.view", "backup.restore", "backup.manage"])?;

    let bpath = PathBuf::from(backup_path.trim());
    validate_no_traversal(&bpath)?;
    if !bpath.exists() {
        return Err(CoreError::NotFound("Backup file not found.".to_string()));
    }
    let file_name = bpath
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("backup.db")
        .to_string();
    let size_bytes = fs::metadata(&bpath)
        .map(|m| m.len())
        .map_err(|e| CoreError::Internal(e.to_string()))?;
    let actual_checksum = sha256_file(&bpath)?;

    // Check manifest if provided or sidecar exists
    let resolved_manifest = clean_opt(manifest_path)
        .map(PathBuf::from)
        .or_else(|| {
            let sidecar = PathBuf::from(format!("{}.manifest.json", bpath.display()));
            if sidecar.exists() { Some(sidecar) } else { None }
        });

    let mut checksum_matches_manifest = true;
    let mut manifest_created_at = None;
    if let Some(ref mpath) = resolved_manifest {
        validate_no_traversal(mpath)?;
        let raw = fs::read_to_string(mpath)
            .map_err(|e| CoreError::Validation(format!("Cannot read backup manifest: {e}")))?;
        let manifest: BackupManifestDto = serde_json::from_str(&raw)
            .map_err(|e| CoreError::Validation(format!("Invalid backup manifest JSON: {e}")))?;
        checksum_matches_manifest = manifest.checksum_sha256 == actual_checksum;
        manifest_created_at = Some(manifest.created_at);
    }

    let (integrity_ok, foreign_keys_ok, schema_version, b_pharm_id, b_pharm_name, tbl_err) =
        verify_sqlite_backup_file(&bpath)?;

    let max_supported = Database::latest_supported_schema_version();
    let schema_compatible = schema_version > 0 && schema_version <= max_supported;

    let current_pharm_id: Option<String> = {
        let conn = ctx.db.lock_conn()?;
        conn.query_row(
            "SELECT id FROM pharmacies WHERE is_active = 1 ORDER BY created_at ASC LIMIT 1",
            [],
            |r| r.get(0),
        )
        .optional()?
    };
    let pharmacy_matches = match (&current_pharm_id, &b_pharm_id) {
        (Some(cur), Some(bk)) => cur == bk,
        (None, _) => true,
        (Some(_), None) => false,
    };

    let mut err_parts = Vec::new();
    if !checksum_matches_manifest {
        err_parts.push("SHA-256 checksum does not match manifest (file may be corrupted or modified).".to_string());
    }
    if !integrity_ok {
        err_parts.push("SQLite PRAGMA integrity_check failed.".to_string());
    }
    if !foreign_keys_ok {
        err_parts.push("SQLite PRAGMA foreign_key_check failed.".to_string());
    }
    if !schema_compatible {
        err_parts.push(format!(
            "Incompatible schema version {schema_version} (supported: 1..={max_supported})."
        ));
    }
    if !pharmacy_matches {
        err_parts.push("Backup belongs to a different pharmacy identity.".to_string());
    }
    if let Some(te) = tbl_err {
        err_parts.push(te);
    }

    let valid = err_parts.is_empty();
    Ok(BackupVerificationDto {
        valid,
        file_name,
        checksum_sha256: actual_checksum,
        checksum_matches_manifest,
        integrity_ok,
        foreign_keys_ok,
        schema_compatible,
        pharmacy_matches,
        schema_version,
        pharmacy_id: b_pharm_id,
        pharmacy_name: b_pharm_name,
        created_at: manifest_created_at,
        size_bytes,
        error_message: if valid { None } else { Some(err_parts.join(" ")) },
    })
}

pub fn restore_backup(
    ctx: &AppContext,
    input: RestoreBackupInput,
) -> CoreResult<RestoreResultDto> {
    let user = ctx.session.require_permission("backup.restore")?;
    if !input.confirm {
        return Err(CoreError::Validation(
            "Explicit restore confirmation is required.".to_string(),
        ));
    }

    // 1-6. Verify checksum, manifest, integrity, FKs, schema compatibility & pharmacy identity
    let ver = verify_backup_file(
        ctx,
        &input.backup_path,
        input.manifest_path.as_deref(),
    )?;
    if !ver.valid {
        return Err(CoreError::Validation(
            ver.error_message
                .unwrap_or_else(|| "Backup verification failed.".to_string()),
        ));
    }

    // 9. Create verified pre-restore safety backup before touching operational DB
    let pre_restore = create_backup(
        ctx,
        Some(CreateBackupInput {
            destination_dir: None,
            file_name: None,
            trigger_label: Some("PRE_RESTORE".to_string()),
            notes: Some(format!("Automatic pre-restore snapshot before restoring {}", ver.file_name)),
            min_free_bytes_override: None,
        }),
    )?;

    // 11. Stage into temporary file and verify staging copy before swap
    let staging_dir = ctx.data_dir.join("backups").join(".restore_tmp");
    fs::create_dir_all(&staging_dir)
        .map_err(|e| CoreError::Internal(format!("Failed to create restore staging dir: {e}")))?;
    let staging_path = staging_dir.join(format!("restore_{}.db.tmp", Uuid::new_v4()));
    if let Err(e) = fs::copy(input.backup_path.trim(), &staging_path) {
        let _ = fs::remove_file(&staging_path);
        return Err(CoreError::Internal(format!(
            "Failed to stage backup file: {e}"
        )));
    }

    let (st_ok, st_fk, _, _, _, st_tbl_err) = verify_sqlite_backup_file(&staging_path)?;
    if !st_ok || !st_fk || st_tbl_err.is_some() {
        let _ = fs::remove_file(&staging_path);
        return Err(CoreError::Validation(
            "Staged backup failed integrity/FK verification; operational DB untouched.".to_string(),
        ));
    }

    // 10 & 16. Atomically replace operational DB (rolls back automatically on error)
    let replace_res = ctx.db.replace_database_file(&staging_path);
    let _ = fs::remove_file(&staging_path);
    replace_res?;

    // 12-14. Run forward migrations if restoring an older compatible version, then verify integrity & FKs
    ctx.db.run_migrations()?;
    let (post_ok, post_msg) = ctx.db.integrity_check()?;
    let post_schema = ctx.db.schema_version()?;
    let fk_ok = {
        let conn = ctx.db.lock_conn()?;
        conn.query_row("PRAGMA foreign_key_check", [], |r| r.get::<_, String>(0))
            .is_err()
    };
    if !post_ok || !fk_ok {
        return Err(CoreError::Internal(format!(
            "Post-restore check failed ({post_msg}). Pre-restore safety backup saved at {}.",
            pre_restore.file_name
        )));
    }

    {
        let conn = ctx.db.lock_conn()?;
        record_audit(
            &conn,
            Some(&user.user_id),
            &user.username,
            "BACKUP_RESTORED",
            "backup",
            Some("database"),
            None,
            &format!("Restored database from {} (pre-restore snapshot: {})", ver.file_name, pre_restore.file_name),
            Some(&json!({
                "restoredFile": ver.file_name,
                "preRestoreBackup": pre_restore.file_name,
                "schemaVersion": post_schema
            })),
        )?;
    }

    Ok(RestoreResultDto {
        restored: true,
        pre_restore_backup_file: pre_restore.file_name.clone(),
        restored_schema_version: post_schema,
        integrity_ok: post_ok,
        foreign_keys_ok: fk_ok,
        message: format!(
            "Database successfully restored from {}. Pre-restore safety snapshot: {}.",
            ver.file_name, pre_restore.file_name
        ),
    })
}

pub fn preview_retention_prune(ctx: &AppContext) -> CoreResult<RetentionPrunePreviewDto> {
    ctx.session
        .require_any_permission(&["backup.view", "backup.delete", "backup.manage"])?;
    let ov = get_backup_overview(ctx)?;
    let keep = (ov.retention_count.max(1)) as usize;
    let verified: Vec<BackupRecordDto> = ov
        .history
        .into_iter()
        .filter(|b| b.integrity_status == "VERIFIED" && b.file_exists)
        .collect();
    let verified_count = verified.len();
    let candidates = if verified_count > keep {
        verified.into_iter().skip(keep).collect()
    } else {
        Vec::new()
    };
    Ok(RetentionPrunePreviewDto {
        retention_count: ov.retention_count,
        verified_count,
        candidates,
    })
}

pub fn prune_backups(ctx: &AppContext) -> CoreResult<usize> {
    let user = ctx
        .session
        .require_any_permission(&["backup.delete", "backup.manage"])?;
    let preview = preview_retention_prune(ctx)?;
    if preview.candidates.is_empty() {
        return Ok(0);
    }

    // Never prune the only remaining verified backup
    if preview.verified_count <= 1 {
        return Ok(0);
    }

    let mut deleted_count = 0_usize;
    for b in preview.candidates {
        if preview.verified_count - deleted_count <= 1 {
            break;
        }
        let p = Path::new(&b.file_path);
        if !p.parent().is_some_and(|dir| dir.exists()) {
            continue;
        }
        let _ = fs::remove_file(p);
        if let Some(ref mp) = b.manifest_path {
            let _ = fs::remove_file(mp);
        }
        ctx.db.with_tx(|tx| {
            tx.execute(
                "UPDATE backups SET is_deleted = 1 WHERE id = ?1",
                rusqlite::params![b.id],
            )?;
            record_audit(
                tx,
                Some(&user.user_id),
                &user.username,
                "BACKUP_PRUNED",
                "backup",
                Some("backup"),
                Some(&b.id),
                &format!("Pruned old backup {} per retention policy", b.file_name),
                None,
            )?;
            Ok(())
        })?;
        deleted_count += 1;
    }
    Ok(deleted_count)
}

pub fn delete_backup(ctx: &AppContext, backup_id: &str) -> CoreResult<()> {
    let user = ctx
        .session
        .require_any_permission(&["backup.delete", "backup.manage"])?;
    let ov = get_backup_overview(ctx)?;
    let target = ov
        .history
        .iter()
        .find(|b| b.id == backup_id)
        .cloned()
        .ok_or_else(|| CoreError::NotFound("Backup record not found.".to_string()))?;

    if target.integrity_status == "VERIFIED" && target.file_exists && ov.verified_count <= 1 {
        return Err(CoreError::Conflict(
            "Cannot delete the only remaining verified backup.".to_string(),
        ));
    }

    let p = Path::new(&target.file_path);
    if p.exists() {
        fs::remove_file(p)
            .map_err(|e| CoreError::Internal(format!("Failed to delete backup file: {e}")))?;
    }
    if let Some(ref mp) = target.manifest_path {
        let _ = fs::remove_file(mp);
    }

    ctx.db.with_tx(|tx| {
        tx.execute(
            "UPDATE backups SET is_deleted = 1 WHERE id = ?1",
            rusqlite::params![backup_id],
        )?;
        record_audit(
            tx,
            Some(&user.user_id),
            &user.username,
            "BACKUP_DELETED",
            "backup",
            Some("backup"),
            Some(backup_id),
            &format!("Manually deleted backup {}", target.file_name),
            None,
        )?;
        Ok(())
    })
}

pub fn run_auto_backup_on_close(ctx: &AppContext) -> CoreResult<Option<BackupRecordDto>> {
    let (enabled, last_created): (bool, Option<String>) = {
        let conn = ctx.db.lock_conn()?;
        let en = conn
            .query_row(
                "SELECT COALESCE(backup_auto_on_close, 0) FROM pharmacy_settings LIMIT 1",
                [],
                |r| r.get::<_, i64>(0),
            )
            .optional()?
            .unwrap_or(0)
            == 1;
        let last: Option<String> = conn
            .query_row(
                "SELECT created_at FROM backups WHERE is_deleted = 0 AND integrity_status = 'VERIFIED' ORDER BY created_at DESC LIMIT 1",
                [],
                |r| r.get(0),
            )
            .optional()?;
        (en, last)
    };
    if !enabled {
        return Ok(None);
    }
    // Avoid duplicate auto-backups if one completed within the last 60 seconds
    if let Some(ts) = last_created {
        if let Ok(dt) = DateTime::parse_from_rfc3339(&ts) {
            if (Utc::now() - dt.with_timezone(&Utc)).num_seconds() < 60 {
                return Ok(None);
            }
        }
    }
    if ctx.session.current()?.is_none() {
        return Ok(None);
    }
    let res = create_backup(
        ctx,
        Some(CreateBackupInput {
            destination_dir: None,
            file_name: None,
            trigger_label: Some("AUTO_ON_CLOSE".to_string()),
            notes: Some("Automatic backup on application close".to_string()),
            min_free_bytes_override: None,
        }),
    )?;
    let _ = prune_backups(ctx);
    Ok(Some(res))
}
