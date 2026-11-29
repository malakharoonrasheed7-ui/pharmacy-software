# PharmaDesk — Backup, Restore & Disaster Recovery Guide

## 1. How Offline Backups Work

PharmaDesk never copies a live SQLite `-wal` file with OS file copy. Instead, it uses **SQLite's Online Backup API (`rusqlite::backup::Backup`)** to produce a consistent, point-in-time snapshot even while POS transactions are running.

Every backup creates two files:
1. `pharmadesk_backup_<timestamp>.db` — Self-contained SQLite database snapshot.
2. `pharmadesk_backup_<timestamp>.db.sha256.json` — Manifest recording `backupId`, `createdAt`, `appVersion`, `schemaVersion`, `checksumSha256`, `sizeBytes`, `pharmacyId`, `pharmacyName`, and `triggerLabel`.

---

## 2. Creating a Backup

- **Default Local Backup:** Open **Backup & Audit → Backup & Restore** and click **Backup to Default Folder**.
- **USB / External Drive Export:** Enter your USB drive folder path (e.g., `E:\PharmaDesk-Backups`) and click **Export Backup**. PharmaDesk validates that the destination exists, is writable, is not a symlink, has sufficient free disk space, and contains no path traversal (`..`).
- **Automatic Backup on Close:** Enable **Auto-backup on close** in **Settings → Security & Backup**. When closing PharmaDesk, an `AUTO_ON_CLOSE` snapshot is created automatically (skipped if a verified backup already completed within the last 60 seconds).

---

## 3. Retention Pruning

Click **Prune Old** to preview backups older than the configured retention count (default: `14`). PharmaDesk **always protects at least one verified backup** from pruning.

---

## 4. Verifying & Restoring a Backup

1. Click **Verify** on any backup in history (or enter an external `.db` and `.sha256.json` path). PharmaDesk checks:
   - SHA-256 checksum against the manifest
   - `PRAGMA integrity_check == "ok"`
   - `PRAGMA foreign_key_check` (zero violations)
   - Required core tables present
   - `schema_version <= supported_schema_version`
   - `pharmacy_id` matches the active pharmacy
2. Click **Restore**, review the verification summary, and type `RESTORE` to confirm.
3. Before replacing the live database, PharmaDesk automatically creates a **`PRE_RESTORE`** safety snapshot of your current database. If reopening or validating the restored database fails, PharmaDesk automatically rolls back to the live database.

---

## 5. Verifying the Immutable Audit Log

Open **Backup & Audit → Immutable Audit Log** and click **Verify Hash Chain** to validate the SHA-256 chain across all post-v7 `audit_logs` entries. Export filtered audit records anytime via **Export CSV**.
