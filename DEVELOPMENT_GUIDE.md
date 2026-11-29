# PharmaDesk — Development Guide

## 1. User-Space Toolchain Setup (Fedora Linux)

All development runtimes are installed in user space without `sudo`:

1. **Rust & Cargo (`~/.cargo`, `~/.rustup`)**:
   ```bash
   curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --default-toolchain stable
   source "$HOME/.cargo/env"
   rustc --version   # rustc 1.100.1
   cargo --version   # cargo 1.100.1
   ```
2. **Node.js LTS & npm (`~/.nvm`)**:
   ```bash
   curl -o- https://raw.githubusercontent.com/nvm-sh/nvm/v0.40.1/install.sh | bash
   export NVM_DIR="$HOME/.nvm"
   . "$NVM_DIR/nvm.sh"
   nvm install --lts
   node -v           # v26.13.1
   npm -v            # 11.20.0
   ```
3. **Frontend Dependencies & Tauri CLI**:
   ```bash
   npm install
   npx tauri --version
   ```

### PATH Configuration
Ensure your shell profile loads both Cargo and NVM:
```bash
export PATH="$HOME/.cargo/bin:$PATH"
export NVM_DIR="$HOME/.nvm"
[ -s "$NVM_DIR/nvm.sh" ] && . "$NVM_DIR/nvm.sh"
```

---

## 2. Optional Linux GUI Dependencies (Requires `sudo`)

The core business engine (`pharmadesk-core`) compiles and runs its SQLite test suite on Linux with zero system WebView headers. To compile or launch the full Tauri desktop GUI binary (`pharmadesk`) directly on Fedora Linux, install the WebKitGTK development headers manually:

```bash
sudo dnf install -y \
  webkit2gtk4.1-devel \
  libsoup3-devel \
  javascriptcoregtk4.1-devel \
  libappindicator-gtk3-devel \
  librsvg2-devel
```

---

## 3. Windows Build & Installer Prerequisites

PharmaDesk targets Windows 10/11 (x64) for production commercial distribution. A Linux build is **not** a substitute for a tested Windows installer build. On the Windows build machine:

1. **Microsoft C++ Build Tools** (Visual Studio 2022 Build Tools with "Desktop development with C++").
2. **Rust (`x86_64-pc-windows-msvc`)** via `rustup-init.exe`.
3. **Node.js LTS** (v22+ / v26+).
4. **WebView2 Runtime** (preinstalled on Windows 10 21H2+ / Windows 11; Tauri bundler embeds/bootstraps it as configured).
5. **NSIS / WiX Toolset** (automatically fetched/invoked by `npm run tauri build` on Windows to produce `.exe` NSIS and `.msi` installers).

### Platform-Independent Paths
- Operational SQLite database path is resolved via Tauri's `app.path().app_local_data_dir()` (`%LOCALAPPDATA%\com.pharmadesk.app\data\pharmadesk.db` on Windows, `$XDG_DATA_HOME/com.pharmadesk.app/data/pharmadesk.db` on Linux)—never inside the source directory or `Program Files`.

---

## 4. Verification Commands

```bash
# Rust core unit & integration tests (bundled SQLite)
cd src-tauri && cargo test -p pharmadesk-core

# Frontend TypeScript strict check + Vite production bundle
npm run build

# Frontend ESLint check
npm run lint

# Frontend unit & component tests (Vitest)
npm test
```

---

## 5. Medicine Catalog CSV Format (Phase 3)

- **Required header**: `name`
- **Supported optional headers**: `brand_name`, `generic_name`, `manufacturer_name`, `category_name`, `dosage_form`, `strength`, `packaging`, `unit_name`, `pack_size`, `barcode`, `purchase_price`, `selling_price`, `reorder_level`, `prescription_type` (`OTC` | `RX` | `CONTROLLED`), `is_active` (`true`/`false`), `description`.
- **Prices**: Decimal major currency units (e.g. `180.50` -> `18050` paisa).
- **Workflow**: Files are validated and previewed (`validRows`, `duplicateRows`, `invalidRows`) before atomic transactional commit.

---

## 6. Supplier Ledger Convention (Phase 4)

- `credit_minor` increases payable owed to the supplier (`OPENING_BALANCE`, `PURCHASE_INVOICE`, `PAYMENT_REVERSAL`, `CREDIT_ADJUSTMENT`).
- `debit_minor` decreases payable owed (`PAYMENT`, `PURCHASE_RETURN`, `DEBIT_ADJUSTMENT`).
- `supplier_ledger` rows are immutable (enforced by SQLite triggers); corrections use explicit adjustments or payment reversals.

---

## 7. POS, Customer Ledger & Cash Session Conventions (Phase 5)

- **Money & Rounding**: All POS prices, discounts, taxes, payments, change, refunds, and batch COGS are `i64` minor units (`100` = `1.00`). Tax and discount basis-point calculations use integer half-up rounding via `domain::money`.
- **RBAC Separation**: Cashiers hold `pos.access`, `pos.sale.create`, `pos.sale.view`, `pos.sale.hold`, `pos.cash_session.open`, `pos.cash_session.close`, `pos.cash_session.view`, and `pos.receipt.reprint`, while discounts (`pos.discount.apply`), credit sales (`pos.credit.authorize`), and returns/refunds (`pos.return.create`, `pos.refund.create`) require explicit authorization.
- **Customer Ledger**: `customer_ledger` rows are immutable (protected by SQLite triggers); `debit_minor` increases customer receivable (`SALE_CREDIT`) and `credit_minor` reduces it (`RETURN_CREDIT`, `PAYMENT`).
- **Expected Drawer Cash**: Cash session closing calculates `expected_cash_minor = opening_cash_minor + cash_sales_minor - cash_refunds_minor` directly from committed DB records.

---

## 8. Prescriptions, Double-Entry Accounting & Backup Scope (Phase 6)

- **Prescription Safety**: Prescriptions never auto-approve (`status = 'PENDING_REVIEW'`, `requires_review = 1`) and require `prescription.verify`. Clinical amendments write before/after JSON snapshots to `prescription_amendments`. Prescription attachments reside in `data_dir/attachments/prescriptions/` and must be included alongside the SQLite database in local backup/restore archives.
- **Accounting Periods & Backdating**: `ensure_period_open_tx` blocks manual journals and expenses from posting into `CLOSED` periods; reopening requires `accounting.period.reopen` + reason.
- **Chart of Accounts**: `1010` Cash, `1020` Bank, `1100` AR, `1200` Inventory, `2010` AP, `2100` Sales Tax Payable, `3010` Owner Equity, `4010` Sales Revenue, `4020` Sales Returns, `4090` Other Income, `5010` COGS, `6010` Operating Expenses.

---

## 9. Dashboard, Reports, Exports & Settings (Phase 7)

- **Accounting Source of Truth**: `financial_transactions` is the unified GL ledger; `journal_entries` posts into it on `POST`/`REVERSE` without double-counting. `cmd_get_accounting_reconciliation` verifies Trial Balance, Balance Sheet, AR, AP, and Inventory valuation consistency.
- **Offline Exports**: `export::mod` writes UTF-8 CSV (with spreadsheet formula-injection neutralization), OOXML `.xlsx`, and multi-page PDF 1.4 (`Page X of Y`) to `data_dir/exports/` without overwriting existing files, gated by `reports.export` + category permission.
- **Settings & Tax History**: `tax_rate_history` records every tax configuration change while historical invoices keep their own `tax_rate_bps` and `tax_minor` snapshots.

## 10. Immutable Audit Viewer & Offline Backup/Restore (Phase 8)

- **Migration `0007_backup_audit.sql`**: Adds `branch_id`, `role_snapshot`, `prev_hash`, `entry_hash` to `audit_logs`, adds `manifest_path`, `app_version`, `schema_version`, `pharmacy_id`, `pharmacy_name`, `trigger_label`, `is_deleted` to `backups`, and seeds `audit.export`, `audit.integrity.verify`, `backup.view`, `backup.create`, `backup.delete`.
- **SQLite Online Backup & Safe Restore**: `Database::backup_to_file` uses `rusqlite::backup::Backup` for WAL-safe hot snapshots; `Database::replace_database_file` verifies checksum, manifest, `PRAGMA integrity_check`, `PRAGMA foreign_key_check`, schema compatibility, and pharmacy identity, creates a `PRE_RESTORE` safety snapshot, and rolls back automatically if reopening fails.
- **Close-Triggered Auto-Backup**: Tauri `on_window_event(WindowEvent::CloseRequested)` triggers `run_auto_backup_on_close` when `backup_auto_on_close` is enabled.
