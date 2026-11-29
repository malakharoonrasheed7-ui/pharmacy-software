# Changelog

## [0.1.0] — 2026-11-29 (Commercial Release Candidate — Phases 1–10 Complete)

### Added
- **Phase 1–2 (Foundation & Auth):** Tauri 2 + Rust (`pharmadesk-core`) + React + TypeScript + bundled SQLite (WAL, FK, `synchronous = FULL`), versioned migrations, Argon2id auth, 5-attempt lockout, inactivity auto-lock, RBAC, and immutable `audit_logs`.
- **Phase 3 (Catalog & Inventory):** Medicines, categories, generics, manufacturers, multi-batch inventory, FEFO sorting, stock adjustments, expiry/quarantine management, branch transfers, and CSV import/export.
- **Phase 4 (Purchasing):** Suppliers, Purchase Orders, partial Goods Receiving (GRN), bonus stock, supplier invoices, payments, purchase returns, and supplier ledger reconciliation.
- **Phase 5 (POS & Billing):** Barcode scanning, FEFO-aware cart, held sales, split/credit checkout, idempotency protection, sales returns & restock/quarantine, cash sessions, and 58mm/80mm/A4 receipts.
- **Phase 6 (Customers, Rx & Accounting):** Customer credit limits & AR ledger, prescriptions & dispensing links, double-entry Chart of Accounts, journals, expenses, and financial statements.
- **Phase 7 (Dashboard, Reports, Exports & Settings):** Real-time KPIs & actual-cost profit, unified operational/financial reports, pure-Rust CSV/XLSX/PDF export engine, and centralized settings with tax history.
- **Phase 8 (Audit Viewer & Backup/Restore):** Migration `0007_backup_audit.sql`, SHA-256 hash-chained `audit_logs`, SQLite Online Backup API snapshots, `.sha256.json` manifests, USB export, retention pruning, `AUTO_ON_CLOSE` hook, and safe restore with `PRE_RESTORE` snapshot & automatic rollback.
- **Phase 9 (Automated Testing):** 33 Rust tests (including full E2E commercial pharmacy lifecycle) and 25 Vitest frontend tests across 16 test files, documented in `TESTING_REPORT.md`.
- **Phase 10 (Windows Packaging & Documentation):** Hardened `tauri.conf.json` NSIS/MSI packaging metadata and added `README.md`, `INSTALLATION_GUIDE.md`, `USER_GUIDE.md`, `BACKUP_RESTORE_GUIDE.md`, and `CHANGELOG.md`.
