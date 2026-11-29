use chrono::Utc;
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::audit::{compute_audit_entry_hash, record_audit, GENESIS_HASH};
use crate::error::{CoreError, CoreResult};
use crate::export::{
    render_csv, write_export_file, ExportCell, ExportColumn, ExportColumnKind, ReportExportData,
};
use crate::AppContext;

fn clean_opt(s: Option<&str>) -> Option<String> {
    s.map(str::trim)
        .filter(|v| !v.is_empty())
        .map(str::to_string)
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AuditLogFilter {
    pub date_from: Option<String>,
    pub date_to: Option<String>,
    pub username: Option<String>,
    pub action: Option<String>,
    pub module: Option<String>,
    pub record_type: Option<String>,
    pub branch_id: Option<String>,
    pub search: Option<String>,
    pub limit: Option<i64>,
    pub offset: Option<i64>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AuditLogDto {
    pub id: String,
    pub user_id: Option<String>,
    pub username: String,
    pub branch_id: Option<String>,
    pub role_snapshot: Option<String>,
    pub action: String,
    pub module: String,
    pub record_type: Option<String>,
    pub record_id: Option<String>,
    pub summary: String,
    pub details_json: Option<String>,
    pub prev_hash: Option<String>,
    pub entry_hash: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AuditLogPageDto {
    pub items: Vec<AuditLogDto>,
    pub total: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AuditChainVerificationDto {
    pub valid: bool,
    pub checked_count: usize,
    pub legacy_unchained_count: usize,
    pub broken_audit_id: Option<String>,
    pub latest_hash: Option<String>,
    pub limitation_note: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AuditExportResultDto {
    pub file_path: String,
    pub file_name: String,
    pub row_count: usize,
    pub bytes: Vec<u8>,
}

pub fn list_audit_logs(
    ctx: &AppContext,
    filter: Option<AuditLogFilter>,
) -> CoreResult<AuditLogPageDto> {
    ctx.session.require_permission("audit.view")?;
    let f = filter.unwrap_or_default();
    let df = clean_opt(f.date_from.as_deref());
    let dt = clean_opt(f.date_to.as_deref());
    let uname = clean_opt(f.username.as_deref());
    let action = clean_opt(f.action.as_deref());
    let module = clean_opt(f.module.as_deref());
    let rtype = clean_opt(f.record_type.as_deref());
    let branch_id = clean_opt(f.branch_id.as_deref());
    let search = clean_opt(f.search.as_deref()).map(|s| format!("%{}%", s.to_lowercase()));
    let limit = f.limit.unwrap_or(50).clamp(1, 500);
    let offset = f.offset.unwrap_or(0).max(0);

    let conn = ctx.db.lock_conn()?;
    let total: i64 = conn.query_row(
        "SELECT COUNT(*) FROM audit_logs
         WHERE (?1 IS NULL OR substr(created_at, 1, 10) >= ?1)
           AND (?2 IS NULL OR substr(created_at, 1, 10) <= ?2)
           AND (?3 IS NULL OR LOWER(username) LIKE '%' || LOWER(?3) || '%')
           AND (?4 IS NULL OR UPPER(action) = UPPER(?4))
           AND (?5 IS NULL OR LOWER(module) = LOWER(?5))
           AND (?6 IS NULL OR LOWER(COALESCE(record_type, '')) = LOWER(?6))
           AND (?7 IS NULL OR branch_id = ?7)
           AND (?8 IS NULL OR (
                LOWER(summary) LIKE ?8
                OR LOWER(action) LIKE ?8
                OR LOWER(username) LIKE ?8
                OR LOWER(COALESCE(record_id, '')) LIKE ?8
           ))",
        rusqlite::params![df, dt, uname, action, module, rtype, branch_id, search],
        |r| r.get(0),
    )?;

    let mut stmt = conn.prepare(
        "SELECT id, user_id, username, branch_id, role_snapshot, action, module,
                record_type, record_id, summary, details_json, prev_hash, entry_hash, created_at
         FROM audit_logs
         WHERE (?1 IS NULL OR substr(created_at, 1, 10) >= ?1)
           AND (?2 IS NULL OR substr(created_at, 1, 10) <= ?2)
           AND (?3 IS NULL OR LOWER(username) LIKE '%' || LOWER(?3) || '%')
           AND (?4 IS NULL OR UPPER(action) = UPPER(?4))
           AND (?5 IS NULL OR LOWER(module) = LOWER(?5))
           AND (?6 IS NULL OR LOWER(COALESCE(record_type, '')) = LOWER(?6))
           AND (?7 IS NULL OR branch_id = ?7)
           AND (?8 IS NULL OR (
                LOWER(summary) LIKE ?8
                OR LOWER(action) LIKE ?8
                OR LOWER(username) LIKE ?8
                OR LOWER(COALESCE(record_id, '')) LIKE ?8
           ))
         ORDER BY rowid DESC
         LIMIT ?9 OFFSET ?10",
    )?;
    let items = stmt
        .query_map(
            rusqlite::params![df, dt, uname, action, module, rtype, branch_id, search, limit, offset],
            |r| {
                Ok(AuditLogDto {
                    id: r.get(0)?,
                    user_id: r.get(1)?,
                    username: r.get(2)?,
                    branch_id: r.get(3)?,
                    role_snapshot: r.get(4)?,
                    action: r.get(5)?,
                    module: r.get(6)?,
                    record_type: r.get(7)?,
                    record_id: r.get(8)?,
                    summary: r.get(9)?,
                    details_json: r.get(10)?,
                    prev_hash: r.get(11)?,
                    entry_hash: r.get(12)?,
                    created_at: r.get(13)?,
                })
            },
        )?
        .collect::<Result<Vec<_>, _>>()?;

    Ok(AuditLogPageDto { items, total })
}

pub fn verify_audit_chain(ctx: &AppContext) -> CoreResult<AuditChainVerificationDto> {
    ctx.session
        .require_any_permission(&["audit.integrity.verify", "audit.view"])?;
    let conn = ctx.db.lock_conn()?;

    let legacy_unchained_count: usize = conn.query_row(
        "SELECT COUNT(*) FROM audit_logs WHERE entry_hash IS NULL",
        [],
        |r| r.get::<_, i64>(0),
    )? as usize;

    let mut stmt = conn.prepare(
        "SELECT id, user_id, username, action, module, record_type, record_id,
                summary, details_json, prev_hash, entry_hash, created_at
         FROM audit_logs
         WHERE entry_hash IS NOT NULL
         ORDER BY rowid ASC",
    )?;

    let mut expected_prev = GENESIS_HASH.to_string();
    let mut checked_count = 0_usize;
    let mut broken_audit_id: Option<String> = None;
    let mut latest_hash: Option<String> = None;

    let rows = stmt
        .query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, Option<String>>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, String>(4)?,
                r.get::<_, Option<String>>(5)?,
                r.get::<_, Option<String>>(6)?,
                r.get::<_, String>(7)?,
                r.get::<_, Option<String>>(8)?,
                r.get::<_, Option<String>>(9)?,
                r.get::<_, String>(10)?,
                r.get::<_, String>(11)?,
            ))
        })?
        .collect::<Result<Vec<_>, _>>()?;

    for (id, uid, uname, action, module, rtype, rid, summary, details, prev_hash, entry_hash, created_at) in rows {
        checked_count += 1;
        let actual_prev = prev_hash.as_deref().unwrap_or("");
        let recomputed = compute_audit_entry_hash(
            actual_prev,
            &id,
            uid.as_deref(),
            &uname,
            &action,
            &module,
            rtype.as_deref(),
            rid.as_deref(),
            &summary,
            details.as_deref(),
            &created_at,
        );
        if actual_prev != expected_prev || recomputed != entry_hash {
            broken_audit_id = Some(id);
            break;
        }
        expected_prev = entry_hash.clone();
        latest_hash = Some(entry_hash);
    }

    Ok(AuditChainVerificationDto {
        valid: broken_audit_id.is_none(),
        checked_count,
        legacy_unchained_count,
        broken_audit_id,
        latest_hash,
        limitation_note: "An in-database SHA-256 hash chain detects partial row tampering, but cannot alone stop a privileged OS attacker who rewrites the entire SQLite file. Pair with external verified backups and manifests.".to_string(),
    })
}

pub fn export_audit_logs_csv(
    ctx: &AppContext,
    mut filter: AuditLogFilter,
) -> CoreResult<AuditExportResultDto> {
    let user = ctx.session.require_permission("audit.view")?;
    if !user.has_permission("audit.export") && !user.has_permission("reports.export") {
        return Err(CoreError::PermissionDenied("audit.export".to_string()));
    }
    filter.offset = Some(0);
    filter.limit = Some(500);
    let page = list_audit_logs(ctx, Some(filter))?;

    let export_data = ReportExportData {
        title: "Immutable Audit Log Export".to_string(),
        pharmacy_name: "PharmaDesk".to_string(),
        currency_symbol: "Rs.".to_string(),
        date_range: "Filtered".to_string(),
        generated_at: Utc::now().format("%Y-%m-%d %H:%M UTC").to_string(),
        columns: vec![
            ExportColumn { header: "Timestamp".to_string(), kind: ExportColumnKind::Date },
            ExportColumn { header: "User".to_string(), kind: ExportColumnKind::Text },
            ExportColumn { header: "Role".to_string(), kind: ExportColumnKind::Text },
            ExportColumn { header: "Module".to_string(), kind: ExportColumnKind::Text },
            ExportColumn { header: "Action".to_string(), kind: ExportColumnKind::Text },
            ExportColumn { header: "Entity Type".to_string(), kind: ExportColumnKind::Text },
            ExportColumn { header: "Entity ID".to_string(), kind: ExportColumnKind::Text },
            ExportColumn { header: "Summary".to_string(), kind: ExportColumnKind::Text },
        ],
        rows: page
            .items
            .iter()
            .map(|a| {
                vec![
                    ExportCell::Date(a.created_at.clone()),
                    ExportCell::Text(a.username.clone()),
                    ExportCell::Text(a.role_snapshot.clone().unwrap_or_default()),
                    ExportCell::Text(a.module.clone()),
                    ExportCell::Text(a.action.clone()),
                    ExportCell::Text(a.record_type.clone().unwrap_or_default()),
                    ExportCell::Text(a.record_id.clone().unwrap_or_default()),
                    ExportCell::Text(a.summary.clone()),
                ]
            })
            .collect(),
        totals: None,
    };

    let bytes = render_csv(&export_data);
    let path = write_export_file(&ctx.data_dir, "audit_logs", "csv", &bytes)?;
    let file_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("audit_logs.csv")
        .to_string();

    {
        let conn = ctx.db.lock_conn()?;
        record_audit(
            &conn,
            Some(&user.user_id),
            &user.username,
            "AUDIT_EXPORTED",
            "audit",
            Some("audit_logs"),
            None,
            &format!("Exported {} audit log record(s)", page.items.len()),
            Some(&json!({ "fileName": file_name, "rowCount": page.items.len() })),
        )?;
    }

    Ok(AuditExportResultDto {
        file_path: path.to_string_lossy().to_string(),
        file_name,
        row_count: page.items.len(),
        bytes,
    })
}
