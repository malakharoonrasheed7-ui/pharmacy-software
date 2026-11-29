# PharmaDesk — System Architecture

## 1. Overview & Architectural Principles

**PharmaDesk** is a commercial, 100% offline Windows desktop application for pharmacy management (POS, batch-wise FEFO inventory, purchasing, customer/supplier ledgers, accounting, prescriptions, reporting, RBAC, audit logging, and local backup/restore).

### Core Non-Negotiable Constraints
1. **Offline-First Source of Truth**: All business state lives in a local SQLite database inside the user's application data directory (`%LOCALAPPDATA%\PharmaDesk\data\pharmadesk.db` on Windows, `$XDG_DATA_HOME/pharmadesk/data/pharmadesk.db` on Linux dev). Zero cloud APIs or internet connectivity are required for login, POS sales, printing, reports, or backup/restore.
2. **Rust-Enforced Business & Financial Integrity**: All database writes, stock deductions, FEFO batch selection, money arithmetic, RBAC checks, and audit entries execute inside the Rust backend (`src-tauri`), never in client-side JavaScript.
3. **Integer Minor Currency Units**: Every monetary value is stored and computed in integer minor units (`i64`, e.g., Pakistani Paisa where `100 paisa = 1.00 PKR`). Floating-point types (`f32`/`f64`) are forbidden for prices, discounts, taxes, totals, COGS, or balances.
4. **Immutable Financial & Audit Ledgers**: Completed sales, financial transactions, stock movements, and audit logs are append-only. Corrections use explicit reversal/adjustment/return records—never silent deletion or mutation.
5. **Compact Desktop-First UI**: Built for `1024×768`, `1280×720`, `1366×768`, and `1920×1080` resizable windows with dense data tables, keyboard-first POS workflows, and restrained business styling.

---

## 2. High-Level Technology Stack

| Layer | Technology | Rationale |
|---|---|---|
| Desktop Runtime | **Tauri 2** | Native Windows WebView2 shell, small installer footprint, fast startup, native filesystem/printer/dialog APIs without bundling Chromium or a separate Python runtime. |
| Backend Core | **Rust** (`src-tauri`) | Memory-safe compiled business logic, native SQLite transactions, OS-level file locking, Argon2id password hashing, Ed25519 offline license verification. |
| Local Database | **SQLite** (`rusqlite` with `bundled` feature) | Zero external DB server or DLL installation; static SQLite 3.x compiled directly into the binary with WAL mode, `PRAGMA foreign_keys = ON`, and embedded schema migrations. |
| Frontend UI | **React + TypeScript (strict) + Vite** | Component modularity, strict static typing aligned with Rust DTOs, instant local bundle loading. |
| Styling & Icons | **Tailwind CSS + shadcn/ui + Lucide** | Compact, consistent desktop design tokens (white/soft-gray surfaces, subtle borders, restrained blue accent). |
| Printing & Export | **Windows Print / ESC-POS + PDF/CSV/XLSX** | Native print templates for 58mm thermal, 80mm thermal, and A4 invoices; local Rust/client generation for CSV, XLSX, and PDF reports. |
| Windows Packaging | **Tauri NSIS / MSI Bundler** | Clean Windows installer with desktop/Start Menu shortcuts, metadata, safe upgrades, and an uninstaller that preserves user pharmacy data by default. |

---

## 3. Repository & Module Structure

```text
pharmacy-software/
├── src/                          # React + TypeScript frontend
│   ├── app/                      # App shell, router/view state, session lock guard
│   ├── components/
│   │   ├── layout/               # Compact Sidebar, TopHeader, StatusBar
│   │   ├── ui/                   # Reusable compact controls (DataTable, Dialog, Form, Badges)
│   │   └── pos/                  # POS search, barcode capture, FEFO batch picker, payment modal, receipt preview
│   ├── features/                 # Domain modules matching sidebar navigation
│   │   ├── auth/                 # Login, setup wizard (first admin), inactivity lock
│   │   ├── dashboard/            # Live KPI cards, alerts, daily chart, quick actions
│   │   ├── pos/                  # Fast checkout, held sales, split/credit payments, returns
│   │   ├── medicines/            # Catalog CRUD, CSV/Excel import/export, duplicate checks
│   │   ├── inventory/            # Batch stock, adjustments, transfers, valuation, movements
│   │   ├── purchases/            # Suppliers, POs, goods receipts (creates batches), returns, payments
│   │   ├── customers/            # Profiles, credit limits, ledgers, payment receipts
│   │   ├── suppliers/            # Profiles, balances, ledgers, payments
│   │   ├── expiry/               # Near-expiry & expired quarantine/write-off/supplier returns
│   │   ├── accounting/           # Cashbook, cash register sessions, expenses, P&L
│   │   ├── prescriptions/        # Rx & controlled-medicine logs & restrictions
│   │   ├── employees/            # Users, roles, granular permissions, login history
│   │   ├── reports/              # Filterable paginated reports + CSV/XLSX/PDF exports
│   │   └── settings/             # Pharmacy profile, tax, timezone, printers, backup/restore, license
│   ├── lib/
│   │   ├── ipc.ts                # Typed Tauri invoke wrapper & error normalization
│   │   ├── money.ts              # Integer minor-unit formatting/parsing helpers (display only)
│   │   ├── datetime.ts           # Timezone formatting (default Asia/Karachi / PKT)
│   │   └── shortcuts.ts          # Global & POS keyboard shortcut bindings
│   └── types/                    # TypeScript interfaces mirroring Rust IPC DTOs
├── src-tauri/                    # Rust backend & Tauri configuration
│   ├── Cargo.toml
│   ├── tauri.conf.json
│   ├── capabilities/             # Least-privilege Tauri v2 capability permissions
│   ├── migrations/               # Numbered SQLite migrations (0001_init.sql, ...)
│   └── src/
│       ├── main.rs / lib.rs      # App bootstrap, DB init, migration runner, state setup
│       ├── db/                   # Connection pool/mutex, WAL setup, transaction helper, integrity check
│       ├── domain/               # Pure business rules (FEFO, tax/discount math, money, validation)
│       ├── commands/             # Tauri IPC handlers grouped by module
│       ├── security/             # Argon2id hashing, session manager, RBAC permission guard, inactivity lock
│       ├── audit/                # Append-only audit logger
│       ├── backup/               # Online SQLite backup, SHA-256 verification, pre-restore safety snapshot
│       ├── hardware/             # Printer enumeration, thermal/A4 receipt rendering, raw ESC/POS dispatch
│       ├── licensing/            # Optional offline Ed25519 signed license reader (non-blocking)
│       └── logging/              # Structured local rotating file logger (redacts secrets)
├── tests/                        # End-to-end & integration test suites
└── docs/ / *.md                  # Architecture, schema, user, installation, backup guides
```

---

## 4. Security & Access Control Architecture

1. **Authentication**:
   - Passwords hashed with **Argon2id** (`argon2` crate, unique random salt per user). Plaintext passwords are never stored or logged.
   - First launch detects zero users and launches a mandatory **First Administrator & Pharmacy Setup** workflow.
2. **Session & Inactivity Lock**:
   - Active user session lives in Rust `AppState` (`Mutex<Option<ActiveSession>>`), NOT trusted from localStorage.
   - Configurable inactivity timeout locks the UI to a quick PIN/password unlock screen without discarding held POS carts safely persisted in SQLite.
3. **RBAC Enforcement**:
   - Every Tauri command declares required permission keys (e.g., `pos.sale.create`, `inventory.adjust`, `purchase.cost.edit`, `users.manage`, `backup.restore`).
   - Rust middleware verifies the active session holds the permission before touching the database.
   - Sensitive operations (e.g., credit limit override, negative-stock override if enabled, DB restore, user role modification) require elevated permission or administrator re-authentication.
4. **SQL Injection & File Safety**:
   - All queries use parameterized SQLite bindings (`rusqlite::params!`).
   - File paths for backups, logos, and exports are canonicalized and validated against traversal.

---

## 5. Transaction, Inventory & Accounting Boundaries

### 5.1 Atomic POS Checkout Pipeline (Single `IMMEDIATE` SQLite Transaction)
1. Verify session permission (`pos.sale.create`) and open `cash_session` (when cash payment is used).
2. Verify `idempotency_key` does not already exist in `sales` (prevents accidental double-click/duplicate invoice).
3. For each line item:
   - Lock/read target `medicine_batches` + `batch_inventory` row.
   - Reject if batch is expired (`expiry_date < business_today`) or quarantined.
   - Reject if `available_qty < requested_qty` (unless negative stock is explicitly configured & authorized—never silently allow negative batch stock).
   - Snapshot actual batch `purchase_cost_minor` into `sale_items.unit_cost_minor`.
   - Deduct `batch_inventory.quantity_on_hand` and append a `stock_movements` row (`SALE`).
4. Validate payment total = `total_minor` (or authorized `CREDIT` balance within `customer.credit_limit_minor`).
5. Insert `sales`, `sale_items`, `sale_payments`, `customer_ledger` (if credit/account customer), `financial_transactions`, and `audit_logs`.
6. Commit transaction; if any step fails, SQLite rolls back everything cleanly.

### 5.2 Actual-Cost Profit Calculation
- Gross Revenue = `SUM(sale_items.line_total_minor - sale_items.tax_minor)` net of discounts and sales returns.
- COGS = `SUM(sale_items.quantity * sale_items.unit_cost_minor)` adjusted for restocked returns.
- Gross Profit = `Net Sales Revenue - COGS`.
- Net Profit = `Gross Profit - Operating Expenses`.

### 5.3 Medicine Catalog & Duplicate Rules (Phase 3)
- Master catalog (`medicines`) links to `medicine_categories`, `manufacturers`, `generic_medicines`, `medicine_units`, and `tax_rates`.
- Duplicate validation blocks conflicting barcodes (`medicines.barcode` and `medicine_barcodes.barcode`), duplicate `(name, strength)` pairs, and duplicate `(brand_name, generic_id, dosage_form, strength)` combinations while allowing distinct strengths of the same medicine name.
- Referenced taxonomy items cannot be deleted; administrators deactivate them instead to preserve historical audit integrity.

### 5.4 Batch-Wise Inventory, FEFO & Stock Movement Ledger
- **Authoritative Stock**: Stock is never stored as a single medicine-level counter. Every physical lot lives in `medicine_batches` with branch-level quantities in `batch_inventory (batch_id, branch_id)`.
- **FEFO Algorithm** (`domain::inventory::select_fefo_batches` & `suggest_fefo_allocation`):
  1. Filters batches where `status = 'ACTIVE'`, `available_qty = quantity_on_hand - reserved_quantity > 0`, and `expiry_date >= business_today`.
  2. Excludes expired (`expiry_date < business_today`), `QUARANTINED`, `WRITTEN_OFF`, and `DEPLETED` batches.
  3. Sorts deterministically by `(expiry_date ASC, created_at ASC, batch_number ASC, id ASC)`.
  4. Actual deduction re-validates stock inside an `IMMEDIATE` SQLite transaction using `WHERE (quantity_on_hand + delta) >= reserved_quantity` so concurrent deductions cannot oversell.
- **Immutable Stock Movement Ledger** (`stock_movements`): Every opening stock, adjustment, transfer dispatch/receipt, and expiry write-off appends an immutable row recording `previous_quantity`, `quantity_delta`, `balance_after`, `unit_cost_minor`, `reference_type`, `reference_id`, `reason`, `created_by`, and `created_at`.

### 5.5 Adjustments, Transfers, Expiry & Valuation
- **Stock Adjustments**: Require a valid `reason_code` (`DAMAGE`, `COUNT_VARIANCE`, `EXPIRY_WRITEOFF`, `OPENING_BALANCE`, `OTHER`), mandatory descriptive notes, and `inventory.adjust` permission. Respects `allow_negative_stock` setting.
- **Stock Transfers**: Follow `DRAFT -> APPROVED -> IN_TRANSIT -> RECEIVED` (or `CANCELLED`, returning in-transit stock if already dispatched) across configured branches.
- **Expiry Workflow**: Uses configurable `expiry_warning_days` (default `90`). Quarantine (`inventory.expiry.quarantine`) isolates suspicious/damaged lots; Write-off (`inventory.expiry.writeoff`) zeroes remaining stock, sets status `WRITTEN_OFF`, and logs `EXPIRED_WRITEOFF` without deleting history.
- **Inventory Valuation & Rounding**: Computed strictly in integer minor currency units (`quantity_on_hand * purchase_cost_minor` using checked `i64` arithmetic—never selling price and never floating point). Basis-point tax/discount helpers use integer half-up rounding (`(amount * bps + 5000) / 10000`). Sellable/near-expiry, expired, and quarantined values are reported separately.

### 5.6 CSV Import & Export Format
- Standard RFC-4180 UTF-8 CSV with header row (`name,brand_name,generic_name,manufacturer_name,category_name,dosage_form,strength,packaging,unit_name,pack_size,barcode,purchase_price,selling_price,reorder_level,prescription_type,is_active,description`).
- Prices are parsed as exact decimal strings into integer minor units (100 minor = 1.00 major) without floating-point math.
- Import validates and previews all rows (`validRows`, `duplicateRows`, `invalidRows`) before committing valid rows inside a single atomic transaction.

### 5.7 Suppliers, Purchasing, Invoices, Payments & Returns (Phase 4)
- **Supplier Ledger Convention**: Accounts Payable perspective in immutable `supplier_ledger` (protected by SQLite `BEFORE UPDATE`/`BEFORE DELETE` triggers). `credit_minor` increases payable owed (`OPENING_BALANCE`, `PURCHASE_INVOICE`, `PAYMENT_REVERSAL`, `CREDIT_ADJUSTMENT`); `debit_minor` decreases payable (`PAYMENT`, `PURCHASE_RETURN`, `DEBIT_ADJUSTMENT`). Net payable reconciles to `SUM(credit_minor) - SUM(debit_minor) == latest balance_after_minor`.
- **Purchase Order Lifecycle**: `DRAFT -> ORDERED -> PARTIAL -> RECEIVED` (with cancellation allowed on `DRAFT`/`ORDERED` only when `received_qty == 0`). Over-receiving beyond ordered quantities is blocked.
- **Atomic Goods Receiving (GRN)**: Single `IMMEDIATE` transaction validates supplier, branch, optional PO, unique `(supplier_id, supplier_invoice_no)`, and `idempotency_key`; blocks already-expired batches unless authorized into `QUARANTINED` stock; creates/updates `medicine_batches` and `batch_inventory`; appends `PURCHASE_RECEIPT` movement to `stock_movements`; updates PO line `received_qty` & PO status; optionally creates 1-to-1 `purchase_invoices` (preventing duplicate GRN liabilities), posts `supplier_ledger` credit, and records balanced `financial_transactions` (`DEBIT acct-inv` / `CREDIT acct-ap`).
- **Supplier Payments & Reversals**: Supports full, partial, and unallocated advance payments (`is_advance = 1`); blocks overpayment beyond `balance_due_minor` and duplicate `idempotency_key`; updates invoice status (`PARTIAL`/`PAID`), `supplier_ledger` (`PAYMENT`), and `financial_transactions` (`DEBIT acct-ap` / `CREDIT acct-cash|acct-bank`). Reversals require `purchase.payment.reverse` + reason, restore invoice balance/status, and append `PAYMENT_REVERSAL` + accounting reversal entries.
- **Purchase Returns**: Linked to original GRN item; caps returnable quantity at `quantity_received - previously_returned` AND verifies physical `batch_inventory` via `apply_batch_delta_tx(..., -qty, false)` so already-sold stock cannot be returned; records `PURCHASE_RETURN` stock movement, `supplier_ledger` debit, invoice credit adjustment, and `financial_transactions` (`DEBIT acct-ap` / `CREDIT acct-inv`).

### 5.8 POS, Batch-Aware Sales, Held Sales, Returns & Receipts (Phase 5)
- **Batch-Aware Search & FEFO Suggestion**: `cmd_search_pos_medicines` and `cmd_lookup_pos_barcode` surface only sellable, non-expired, non-quarantined, positive-stock batches sorted by FEFO (`expiry_date ASC`, `created_at ASC`, `batch_number ASC`), marking the earliest lot as recommended while permitting manual selection of other eligible batches. Expired, quarantined, depleted, and written-off lots are blocked both in search and again inside the checkout transaction.
- **Atomic Checkout & Idempotency**: `cmd_checkout_sale` runs inside an `IMMEDIATE` SQLite transaction, deduplicates by `idempotency_key` (returning the existing `Sale` safely on retries), enforces RBAC (`pos.sale.create`, `pos.discount.apply` for discounts, `pos.credit.authorize` + customer credit limit check for `CREDIT`), validates integer minor-unit calculations (`subtotal`, line & proportional invoice discounts, integer half-up tax, batch COGS `unit_cost_minor`), deducts `batch_inventory` (`apply_batch_delta_tx(..., -qty, false)`), writes `SALE` `stock_movements`, records `sales`/`sale_items`/`sale_payments` with immutable item snapshots, posts `customer_ledger` (`SALE_CREDIT`) when credit is used, and records balanced double-entry `financial_transactions` (`DEBIT acct-cash`/`acct-bank`/`acct-ar`, `CREDIT acct-sales`/`acct-tax-pay`, plus `DEBIT acct-cogs`/`CREDIT acct-inv`).
- **Held Sales & Cash Sessions**: `held_sales` stores parked carts (`HELD` -> `RESUMED`/`CANCELLED`) without allocating or deducting stock; `cmd_resume_held_sale` re-validates batch availability and live selling price on resume. `cash_sessions` tracks drawer shifts (`OPEN`/`CLOSED`), computing `expected_cash_minor = opening_cash_minor + cash_sales_minor - cash_refunds_minor` from `sale_payments` and `sales_returns` rather than trusting client-side totals.
- **Sales Returns & Receipts**: `cmd_create_sales_return` enforces returnable quantity caps (`quantity - returned_qty`) and RBAC (`pos.return.create`/`pos.refund.create`), applies configurable `RESTOCK` (returns to original sellable batch), `QUARANTINE` (creates/moves into a non-sellable quarantined batch), or `DAMAGED` write-off, reverses proportional revenue/tax/COGS in `financial_transactions`, credits `customer_ledger` when `CREDIT_ADJUSTMENT` is used, and updates invoice status (`PARTIAL_RETURN`/`RETURNED`). Receipts render `58mm`, `80mm`, and `A4` formats offline (`EscPosPrinterTransport` / `LocalPrinterGateway` trait abstraction), and historical reprints invoke `cmd_reprint_sale_receipt` to append an audit log.

### 5.9 Customers, Prescriptions, AR & Complete Double-Entry Accounting (Phase 6)
- **Customer Lifecycle & AR**: `customers` enforces unique CNIC and `(name, phone)` pairs while permitting shared household phone numbers across distinct named customers; customers with historical sales, payments, prescriptions, or ledger entries cannot be deleted (deactivation only). `cmd_collect_customer_payment` runs inside an `IMMEDIATE` SQLite transaction with `idempotency_key`, allocates receipts across unpaid credit sales (or holds unallocated advances), updates `customer_ledger`, and posts balanced `financial_transactions` (`DEBIT acct-cash|acct-bank` / `CREDIT acct-ar`). Reversals require `customer.payment.reverse` + reason. Credit limits are enforced in Rust both on limit assignment (`customer.credit.authorize`) and on POS credit checkout.
- **Prescription Records & Rx-to-POS**: Prescriptions start as `PENDING_REVIEW` with `requires_review = 1` (never auto-approved or auto-prescribed) and require pharmacist verification (`prescription.verify`). Amendments preserve full before/after JSON snapshots in `prescription_amendments` with mandatory reason. Attachments are validated (JPEG/PNG/WebP/PDF, max 10 MB), SHA-256 checksummed, and stored under `data_dir/attachments/prescriptions/` with UUID filenames (included in local backup/restore). `cmd_checkout_sale` accepts `prescription_id` + `prescription_item_id` inside its atomic transaction, enforcing `prescription.dispense`, capping dispensed quantities at `prescribed_qty`, writing `prescription_dispensings`, and rolling back cleanly if checkout fails.
- **Double-Entry Accounting, Expenses & Periods**: Chart of Accounts preserves all Phases 1–5 IDs (`1010`–`6010`) and adds `3010` (`acct-equity`) and `4090` (`acct-other-inc`). `journal_entries` & `journal_entry_lines` enforce `>= 2` lines, `total_debit == total_credit > 0`, unique `(source_type, source_id)`, and SQLite triggers protecting `POSTED`/`REVERSED` rows from silent edits or deletion. `accounting_periods` (`OPEN`/`CLOSED`) block backdated postings into closed periods via `ensure_period_open_tx` (reopening requires `accounting.period.reopen` + reason). `expenses` post balanced entries (`DEBIT acct-opex` / `CREDIT acct-cash|acct-bank`), link open cash sessions for cash payouts, and support approval & reversal. Financial reports (`Trial Balance`, `Profit & Loss`, `Balance Sheet`, `General Ledger`, `AR Aging`, `AP Summary`, `Cash & Bank Summary`) read directly from unified `financial_transactions` and Phase 4/5 operational ledgers.

### 5.10 Dashboard, Operational Reports, Offline Export Engine & Settings (Phase 7)
- **Dashboard (`cmd_get_dashboard_summary`)**: Computes real-time KPIs (`gross/returns/net sales`, actual-cost `gross_profit_minor`, `purchase_value_minor`, `inventory_valuation_minor`, `low_stock_count`, `expired_batch_count`, `near_expiry_batch_count`, `outstanding_ar_minor`, `outstanding_ap_minor`, `cash_collections_minor`, `refunds_minor`) using indexed aggregate SQL queries with date-range and branch filters, permission-filtered AR/AP/profit fields, actionable alerts (`LOW_STOCK`, `NEAR_EXPIRY`, `EXPIRED_STOCK`, `QUARANTINED_STOCK`, `NEGATIVE_STOCK`, `UNPAID_CUSTOMERS`, `OVERDUE_SUPPLIER_INVOICES`, `OPEN_CASH_SESSIONS`, `GL_UNBALANCED`, `DB_INTEGRITY`), and recent activity.
- **Unified Reports & Accounting Source of Truth (`cmd_run_report`, `cmd_get_accounting_reconciliation`)**: Exposes Sales, Purchase, Inventory, Customer, Supplier, Prescription (omitting clinical dosage details from general registers), and Financial reports through a single paginated query layer. `financial_transactions` is the authoritative GL source of truth (`journal_entries` posts into it on `POST`/`REVERSE` without double-counting), and `get_accounting_reconciliation` verifies Trial Balance, Balance Sheet (`A = L + E`), AR vs `acct-ar`, AP vs `acct-ap`, and Inventory valuation vs `acct-inv`.
- **Offline Export Engine (`export::mod`)**: Generates UTF-8 CSV (with RFC-4180 escaping and spreadsheet formula-injection neutralization), pure-Rust OOXML `.xlsx` (numeric currency/integer formatting, frozen headers, auto-filters, totals), and multi-page PDF 1.4 (branding, date range, timestamp, repeated table headers, `Page X of Y`), writing non-overwriting files to `data_dir/exports/` and auditing `REPORT_EXPORTED` under `reports.export`.
- **Centralized Settings (`commands/settings.rs`)**: Extends `pharmacy_settings` and `tax_rates` (plus `tax_rate_history`) for Pharmacy Profile, Currency & Localization, Tax Rules (preserving historical invoice tax snapshots), Inventory Thresholds, POS Rules, Printer/Receipt Preferences (printer unavailability never blocks checkout), Security Policies, and Phase 8 Backup Config, with granular `settings.*` RBAC and old/new audit logging.

### 5.11 Immutable Audit Viewer & Offline Backup/Restore Engine (Phase 8)
- **Hash-Chained Audit Trail (`audit/mod.rs`, `commands/audit_logs.rs`)**: Extends `audit_logs` via `0007_backup_audit.sql` with `branch_id`, `role_snapshot`, `prev_hash`, and `entry_hash` (SHA-256 chain rooted at `"GENESIS"`). Protected by SQLite `BEFORE UPDATE`/`BEFORE DELETE` immutability triggers; `verify_audit_chain` validates all chained rows while handling legacy pre-v7 rows and documenting local DB-chain trust boundaries.
- **SQLite Hot Backup & Restore (`db/mod.rs`, `commands/backup.rs`)**: Uses `rusqlite::backup::Backup` (`backup_to_file`) with WAL-safe point-in-time snapshots, `.sha256.json` manifest sidecars, path-traversal/symlink/disk-space validation, `PRAGMA integrity_check` + `PRAGMA foreign_key_check`, retention pruning (preserving at least one verified backup), close-triggered `AUTO_ON_CLOSE` backups, and `replace_database_file` with automatic pre-restore safety snapshot and rollback on failure.

---

## 6. Local Backup, Restore & Disaster Recovery

- **Online Atomic Backup**: Uses SQLite's native backup API (`rusqlite::backup::Backup`) or `VACUUM INTO` to write a consistent point-in-time snapshot even while the POS is open—never copies a live WAL file via naive OS file copy.
- **Validation & Checksums**: Generates a manifest/SHA-256 checksum and runs `PRAGMA integrity_check` on the backup file before marking it valid.
- **Safe Restore Flow**:
  1. Verify backup file structure, schema version, and `PRAGMA integrity_check == "ok"`.
  2. Automatically create a timestamped **pre-restore safety backup** of the current active database.
  3. Close active DB connections cleanly, swap the validated database file atomically, reopen and run pending forward migrations if needed.
  4. Record restore event in `audit_logs` and notify the user.
- **Scheduled Backups & USB Export**: Configurable local backup directory, automatic scheduled backups on interval/close, configurable retention count, and one-click export copy to any USB drive path.

---

## 7. Hardware & Printing Integration

- **USB Barcode Scanners**: Standard HID keyboard-wedge scanners work out-of-the-box via global POS focus/prefix-or-rapid-entry detection (distinguishing rapid scanner keystrokes ending in `Enter` from slow manual typing, plus dedicated barcode input focus shortcut).
- **Receipts (58mm / 80mm / A4)**:
  - Unified receipt builder in Rust produces structured receipt payloads.
  - Supports Windows standard print spooler (via styled print templates sized to 58mm, 80mm, or A4) AND direct raw ESC/POS printer dispatch (including cash drawer kick pulse `\x1B\x70\x00...` when configured and tested on actual hardware).
  - Includes a built-in **Test Print** action in Printer Settings.

---

## 8. Commercial Distribution & Offline Licensing

- **Per-Installation Isolation**: Each pharmacy installation initializes its own local database, pharmacy profile, invoice prefixes, branding, and receipt settings.
- **Optional Offline License**:
  - Uses an asymmetric **Ed25519** signed license payload (`license.json` / `.lic`) verified locally against an embedded public key.
  - Never blocks normal offline sales if the internet is disconnected.
  - Never corrupts, locks out historical access to, or deletes pharmacy data on license expiry.
- **Windows Installer & Upgrades**:
  - Packaged as a Windows NSIS/MSI installer (`PharmaDesk_x.y.z_x64-setup.exe` / `.msi`).
  - Database resides in `%LOCALAPPDATA%\PharmaDesk\`, separate from `Program Files`, ensuring application upgrades preserve data and uninstallers do not silently wipe pharmacy records.
