-- PharmaDesk Phase 8: Immutable Audit Hash-Chain, Backup Manifests & RBAC (0007_backup_audit.sql)

-- ---------------------------------------------------------------------------
-- 1. Extend audit_logs with branch, role snapshot, and SHA-256 hash chain
-- ---------------------------------------------------------------------------
ALTER TABLE audit_logs ADD COLUMN branch_id TEXT;
ALTER TABLE audit_logs ADD COLUMN role_snapshot TEXT;
ALTER TABLE audit_logs ADD COLUMN prev_hash TEXT;
ALTER TABLE audit_logs ADD COLUMN entry_hash TEXT;

CREATE INDEX IF NOT EXISTS idx_audit_logs_module_action ON audit_logs(module, action, created_at);
CREATE INDEX IF NOT EXISTS idx_audit_logs_user ON audit_logs(username, created_at);

-- ---------------------------------------------------------------------------
-- 2. Extend backups for manifests, version, pharmacy identity & soft-retention tracking
-- ---------------------------------------------------------------------------
ALTER TABLE backups ADD COLUMN trigger_label TEXT NOT NULL DEFAULT 'MANUAL';
ALTER TABLE backups ADD COLUMN manifest_path TEXT;
ALTER TABLE backups ADD COLUMN app_version TEXT;
ALTER TABLE backups ADD COLUMN schema_version INTEGER;
ALTER TABLE backups ADD COLUMN pharmacy_id TEXT;
ALTER TABLE backups ADD COLUMN pharmacy_name TEXT;
ALTER TABLE backups ADD COLUMN notes TEXT;
ALTER TABLE backups ADD COLUMN is_deleted INTEGER NOT NULL DEFAULT 0;

CREATE INDEX IF NOT EXISTS idx_backups_created ON backups(created_at, is_deleted);

-- ---------------------------------------------------------------------------
-- 3. Phase 8 Granular Audit & Backup Permissions
-- ---------------------------------------------------------------------------
INSERT OR IGNORE INTO permissions (id, code, module, description) VALUES
    ('perm-audit-export', 'audit.export', 'audit', 'Export authorized audit log records to CSV'),
    ('perm-audit-verify', 'audit.integrity.verify', 'audit', 'Verify audit log hash-chain integrity'),
    ('perm-backup-view', 'backup.view', 'settings', 'View local backup history and manifests'),
    ('perm-backup-create', 'backup.create', 'settings', 'Create manual and automatic local backups'),
    ('perm-backup-delete', 'backup.delete', 'settings', 'Prune or delete old verified backups');

-- Owner gets all Phase 8 permissions
INSERT OR IGNORE INTO role_permissions (role_id, permission_id)
SELECT 'role-owner', id FROM permissions WHERE id IN (
    'perm-audit-export', 'perm-audit-verify',
    'perm-backup-view', 'perm-backup-create', 'perm-backup-delete'
);

-- Manager can view/verify audit and view/create backups (cannot delete backups or restore without elevated backup.restore)
INSERT OR IGNORE INTO role_permissions (role_id, permission_id)
SELECT 'role-manager', id FROM permissions WHERE id IN (
    'perm-audit-verify', 'perm-backup-view', 'perm-backup-create'
);
