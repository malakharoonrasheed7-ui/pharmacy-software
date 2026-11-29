# PharmaDesk — Offline Pharmacy Management System

**PharmaDesk** is a commercial-grade, fully offline desktop pharmacy management system built with **Tauri 2**, **Rust**, **bundled SQLite (`rusqlite`)**, **React**, **TypeScript**, and **Tailwind CSS**.

## Key Capabilities

- **100% Offline Operation:** All daily workflows (POS, inventory, purchasing, prescriptions, accounting, reports, backups, and audit logs) run locally against SQLite in WAL mode (`PRAGMA foreign_keys = ON`, `PRAGMA synchronous = FULL`).
- **Authentication & RBAC:** Argon2id password hashing, 5-attempt lockout, configurable inactivity auto-lock, and granular role permissions (`owner`, `manager`, `pharmacist`, `cashier`).
- **Medicine Catalog & FEFO Batch Inventory:** Multi-batch tracking, expiry buckets, quarantine, branch transfers, CSV import/export, and First-Expired-First-Out (FEFO) stock deduction.
- **Suppliers & Purchasing:** Purchase orders, partial goods receiving (GRN), bonus quantities, supplier invoices, payments, purchase returns, and immutable supplier ledgers.
- **POS & Billing:** USB HID barcode scanning, FEFO-aware cart, held sales, split/credit payments, idempotent checkout, sales returns/refunds, cash sessions, and 58mm/80mm/A4 receipts.
- **Customers, Prescriptions & Accounting:** Credit limits, AR statements & payment collection, prescription verification & dispensing links, double-entry Chart of Accounts, journal entries, expenses, and Trial Balance / P&L / Balance Sheet.
- **Dashboard, Reports, Exports & Settings:** Real-time actual-cost gross profit KPIs, operational & financial reports, pure-Rust CSV/XLSX/PDF exports, and centralized settings with tax history.
- **Immutable Audit & Backup/Restore:** SQLite trigger-protected SHA-256 hash-chained `audit_logs`, WAL-safe SQLite hot backups with `.sha256.json` manifests, USB export, retention pruning, close-triggered auto-backup, and safe restore with automatic `PRE_RESTORE` snapshot & rollback.

## Documentation

- [ARCHITECTURE.md](ARCHITECTURE.md) — System design, security model, and module breakdown
- [DATABASE_SCHEMA.md](DATABASE_SCHEMA.md) — SQLite schema (`v1`–`v7`), indexes, and immutability triggers
- [DEVELOPMENT_GUIDE.md](DEVELOPMENT_GUIDE.md) — Developer setup, commands, and module conventions
- [INSTALLATION_GUIDE.md](INSTALLATION_GUIDE.md) — Windows installer build, deployment, and upgrade guide
- [USER_GUIDE.md](USER_GUIDE.md) — Day-to-day pharmacy operator manual
- [BACKUP_RESTORE_GUIDE.md](BACKUP_RESTORE_GUIDE.md) — Backup, USB export, verification, and disaster recovery
- [TESTING_REPORT.md](TESTING_REPORT.md) — Automated Rust & frontend verification results
- [CHANGELOG.md](CHANGELOG.md) — Release history
- [ROADMAP.md](ROADMAP.md) — Implementation phases 1–10
