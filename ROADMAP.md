# PharmaDesk — Implementation Roadmap

## 1. Phase 1 Inspection Findings

### Existing Repository State
- Repository `/home/haroonrasheed/pharmacy-software` was initialized with a single commit (`Initial commit`) containing only `README.md` (`# pharmacy-software`).
- **Reusable Code**: None yet (greenfield project).
- **Incomplete Modules**: All modules (Tauri shell, SQLite database, POS, inventory, purchases, accounting, reports, backup/restore, Windows installer) are to be built from scratch cleanly following `ARCHITECTURE.md` and `DATABASE_SCHEMA.md`.

### Environment & Toolchain Audit (Host: Fedora Linux 45 x86_64)
- **Available**: `gcc`, `g++`, `make`, `pkg-config`, `python3` (3.15.2), `git`, `curl`, `wget`, `docker`, `podman`, `gtk3-devel`, `openssl-devel`, `mingw64-*` runtime libraries.
- **Missing / Needed Before Phase 2 Build**:
  1. **Rust toolchain** (`rustup`, `rustc`, `cargo`) + Windows target `x86_64-pc-windows-gnu` or `x86_64-pc-windows-msvc` (via `cargo-xwin` / NSIS).
  2. **Node.js & npm** (e.g., Node 22 LTS via `nvm` in user space).
  3. **Tauri Linux WebView dev headers** (if running native Linux Tauri preview on this machine: `webkit2gtk4.1-devel`, `libsoup3-devel`, `javascriptcoregtk4.1-devel`) OR building/testing Windows artifacts via cross-compilation (`cargo-xwin` + `nsis`) / Windows CI.
  4. **NSIS (`makensis`)** (for Windows installer packaging on Linux or Windows).

---

## 2. Phased Delivery Plan

### Phase 1 — Project Inspection and Planning (Current — Complete)
- Inspect existing repository and host build environment.
- Produce [ARCHITECTURE.md](file:///home/haroonrasheed/pharmacy-software/ARCHITECTURE.md), [DATABASE_SCHEMA.md](file:///home/haroonrasheed/pharmacy-software/DATABASE_SCHEMA.md), and [ROADMAP.md](file:///home/haroonrasheed/pharmacy-software/ROADMAP.md).

### Phase 2 — Foundation & Desktop Shell (Complete)
- Bootstrap Tauri 2 + React + TypeScript (strict) + Vite + Tailwind CSS + Lucide icons.
- Configure `src-tauri` with `rusqlite` (`bundled`), WAL mode, `foreign_keys = ON`, and embedded migration runner (`0001_init.sql` + seed system roles/permissions/accounts/default tax/PKR & `Asia/Karachi` settings).
- Implement Argon2id authentication, first-run **Pharmacy & Admin Setup Wizard**, login screen, inactivity lock screen, and Rust RBAC permission guard.
- Build the compact desktop shell (`1024×768`+ responsive): collapsible sidebar (13 modules), compact top header (page title, quick search, notifications, user menu, PKT clock), status bar, toast notifications, and reusable DataTable/Dialog/Form primitives.

### Phase 3 — Medicine Catalog & Batch Inventory (Complete)
- Full CRUD + safe deactivation for `medicine_categories`, `manufacturers`, `generic_medicines`, `medicine_units`, and `medicines` (with duplicate barcode, name+strength, and brand+generic+form checks, plus CSV preview/atomic import & export).
- Migration `0002_inventory.sql` refining taxonomy metadata, `medicine_batches` (`WRITTEN_OFF` + quarantine/write-off audit fields), `batch_inventory` (`UNIQUE(batch_id, branch_id)`), `stock_movements` (`OPENING_STOCK` + `previous_quantity`), `stock_transfers` workflow statuses, and Phase 3 permissions.
- Batch-wise inventory management, FEFO selection & deterministic allocation, mandatory-reason stock adjustments, multi-stage branch stock transfers, actual-cost integer inventory valuation, and immutable `stock_movements`.
- Expiry Management module: configurable warning window, near-expiry/expired/quarantined/written-off filters, quarantine/release, and RBAC-gated write-off.

### Phase 4 — Suppliers & Purchasing (Complete)
- Migration `0003_purchasing.sql` adding supplier profile fields, immutable `supplier_ledger` triggers, PO/GRN/Invoice/Payment/Return integrity indexes, and 11 granular Phase 4 RBAC permissions.
- Supplier directory CRUD, safe deactivation, immutable ledger, debit/credit adjustments, and automated ledger reconciliation.
- Purchase Orders (`DRAFT -> ORDERED -> PARTIAL -> RECEIVED / CANCELLED`), atomic Goods Receiving (`receive_goods`) creating/updating batches + stock movements + invoices + ledger + financial transactions, partial/full/advance Supplier Payments with reversals & vouchers, and stock-validated Purchase Returns.

### Phase 5 — POS, Billing, Receipts & Returns (Complete)
- Migration `0004_pos.sql` adding `held_sales`, historical snapshot columns on `sales`/`sale_items`/`sales_return_items`, reversal columns on `sale_payments`, immutability triggers (`trg_sales_completed_no_delete`, `trg_customer_ledger_no_update`, `trg_customer_ledger_no_delete`), and 8 Phase 5 RBAC permissions.
- Compact keyboard-friendly POS terminal (`F2` search, `F4` hold, `F6` held list, `F9` checkout) with instant search, barcode lookup, FEFO auto-suggestion + manual non-expired batch selection, and strict blocking of expired/quarantined/depleted/written-off batches.
- Discounts (line & invoice, RBAC-gated), exact integer tax & COGS accounting, Walk-In/customer selection with quick customer creation, Cash/Card/Bank/Other/Split/Authorized Credit payments, cash session open/close variance tracking, atomic checkout with `idempotency_key`, held/resumed sales, sales history & returns (`RESTOCK` / `QUARANTINE` / `DAMAGED`), and `58mm`/`80mm`/`A4` receipt payloads with audit-logged reprints.

### Phase 6 — Customers, Prescriptions & Accounting (Complete)
- Migration `0005_accounts.sql` adding `customer_payments`, `customer_payment_allocations`, `prescription_amendments`, `prescription_dispensings`, `prescription_attachments`, `accounting_periods`, `journal_entries`, `journal_entry_lines`, `acct-equity`/`acct-other-inc`, expense approval/reversal columns, journal immutability triggers, and 20 granular Phase 6 RBAC permissions.
- Customer directory, duplicate safeguards, safe deactivation, immutable `customer_ledger`, atomic AR payment collection/allocation/reversal, customer statements, and Rust-enforced credit limits.
- Prescription records (`PENDING_REVIEW` -> `VERIFIED` -> `PARTIAL` -> `DISPENSED`), audited amendments, local file attachments (`data_dir/attachments/prescriptions/`), and atomic Prescription-to-POS dispensing.
- Double-entry accounting engine, manual/reversal journals, operating expenses, fiscal period close/reopen locks, and reconciled financial reports (Trial Balance, Profit & Loss, Balance Sheet, General Ledger, AR Aging, AP Summary, Cash & Bank Summary).

### Phase 7 — Dashboard, Reports & Settings (Complete)
- Migration `0006_dashboard_settings.sql` extending `pharmacy_settings` and `tax_rates`, adding `tax_rate_history`, dashboard/report performance indexes, and 15 granular `reports.*` & `settings.*` RBAC permissions.
- Real-time SQLite Dashboard (`DashboardPage`) with date-range presets, branch filter, actual-cost gross profit, AR/AP summaries, daily sales trend, permission-gated alerts, and recent activity.
- Unified Reports workspace (`ReportsPage`) covering Sales, Purchases, Inventory, Customers, Suppliers, Prescriptions, and Financial reports, accounting reconciliation checks, and pure-Rust offline CSV / XLSX / PDF export engine (`export::mod`).
- Centralized Settings workspace (`SettingsPage`) covering Pharmacy Profile, Currency & Localization, Tax Rates & History, Inventory Thresholds, POS Rules, Printer & Receipt Preferences, and Security & Backup Config.

### Phase 8 — Security, Audit Logs & Backup/Restore (Complete)
- Migration `0007_backup_audit.sql` extending `audit_logs` (branch, role snapshot, SHA-256 hash chain) and `backups` (manifest, app/schema version, pharmacy identity, `trigger_label`, soft delete) plus 5 granular Phase 8 RBAC permissions.
- Immutable `audit_logs` viewer (`BackupAuditPage`) with date/user/action/module/search filters, pagination, detail modal, local SHA-256 hash-chain verification (`verify_audit_chain`), and CSV export (`export_audit_logs_csv`).
- Full offline SQLite Backup & Restore engine (`commands/backup.rs`, `Database::backup_to_file`, `Database::replace_database_file`): WAL-safe hot backups, `.sha256.json` manifest, `PRAGMA integrity_check` & `foreign_key_check`, USB/custom folder export with path-traversal/symlink/disk-space validation, retention pruning, close-triggered `AUTO_ON_CLOSE` backups, and safe restore with automatic `PRE_RESTORE` snapshot and rollback.

### Phase 9 — Comprehensive Automated & Workflow Testing (Complete)
- Cross-module end-to-end commercial pharmacy lifecycle integration test (`phase9_e2e_workflows.rs`) and frontend authentication/lock flow tests (`AuthFlows.test.tsx`).
- Full verification passing: `cargo test -p pharmadesk-core` (33/33), `npm run typecheck`, `npm run lint`, `npm test` (16/16 files, 25/25 tests), and `npm run build`, documented in `TESTING_REPORT.md`.

### Phase 10 — Windows Packaging, Installer & Commercial Documentation (Complete)
- Configured `src-tauri/tauri.conf.json` for Windows NSIS (`perMachine`) and MSI (`wix`) installers with WebView2 `embedBootstrapper`, application icons, and commercial metadata.
- Completed commercial documentation suite: `README.md`, `ARCHITECTURE.md`, `DATABASE_SCHEMA.md`, `DEVELOPMENT_GUIDE.md`, `INSTALLATION_GUIDE.md`, `USER_GUIDE.md`, `BACKUP_RESTORE_GUIDE.md`, `TESTING_REPORT.md`, and `CHANGELOG.md`.
