# PharmaDesk — SQLite Database Schema Specification

## 1. Database Conventions & Pragmas

- **Engine**: SQLite 3 (statically bundled via `rusqlite`).
- **Connection Pragmas** (applied on every open connection):
  - `PRAGMA foreign_keys = ON;`
  - `PRAGMA journal_mode = WAL;`
  - `PRAGMA synchronous = FULL;` (guarantees ACID durability on unexpected power loss)
  - `PRAGMA busy_timeout = 5000;`
- **Primary Keys**: Text UUID v4/v7 (`TEXT PRIMARY KEY`) generated in Rust so IDs are collision-free and deterministic across exports/merges.       
- **Timestamps**: ISO-8601 UTC strings (`YYYY-MM-DDTHH:MM:SS.sssZ`), formatted in the UI using the configured timezone (default `Asia/Karachi`, Pakistan Standard Time `UTC+05:00`). Dates without time (e.g., `expiry_date`, `manufacturing_date`, `business_date`) use `YYYY-MM-DD`.
- **Money Representation**: All monetary columns end in `_minor` (`INTEGER NOT NULL`), representing integer minor units (e.g., `100 = 1.00 PKR`). Floating-point (`REAL`) columns are forbidden for financial values.
- **Quantities**: Stored as `INTEGER` in the medicine's smallest sellable base unit (e.g., tablet/capsule/vial/pack).

---

## 2. Schema Modules & Tables

### 2.1 Organization, Users & RBAC

| Table | Key Columns | Purpose |
|---|---|---|
| `pharmacies` | `id`, `name`, `legal_name`, `license_no`, `ntn_no`, `phone`, `email`, `address`, `logo_path`, `is_active`, `created_at`, `updated_at` | Local pharmacy installation identity |
| `branches` | `id`, `pharmacy_id` (FK), `code` (UNIQUE), `name`, `address`, `phone`, `is_default`, `is_active` | Branch / store support (default main branch created on init) |
| `users` | `id`, `branch_id` (FK), `username` (UNIQUE), `full_name`, `password_hash` (Argon2id), `pin_hash` (nullable), `phone`, `is_active`, `failed_login_count`, `locked_until`, `last_login_at`, `created_at`, `updated_at` | Local staff accounts (never plaintext passwords) |
| `roles` | `id`, `code` (UNIQUE: `OWNER`, `PHARMACIST`, `MANAGER`, `CASHIER`, `INVENTORY`), `name`, `description`, `is_system` | Role definitions |
| `permissions` | `id`, `code` (UNIQUE, e.g., `pos.sale.create`), `module`, `description` | Granular permission catalog |
| `user_roles` | `user_id` (FK), `role_id` (FK), `PRIMARY KEY (user_id, role_id)` | User-to-role assignment |
| `role_permissions` | `role_id` (FK), `permission_id` (FK), `PRIMARY KEY (role_id, permission_id)` | Role-to-permission mapping |
| `login_history` | `id`, `user_id` (FK nullable), `username_attempted`, `success` (0/1), `failure_reason`, `event_type` (`LOGIN`/`LOGOUT`/`LOCK`/`UNLOCK`), `created_at` | Authentication history |

---

### 2.2 Medicine Catalog & Batch Inventory

| Table | Key Columns | Purpose |
|---|---|---|
| `medicine_categories` | `id`, `name` (UNIQUE), `description`, `is_active` | Therapeutic/store categories (Tablets, Syrups, Antibiotics, etc.) |
| `manufacturers` | `id`, `name` (UNIQUE), `country`, `contact_info`, `address`, `is_active` | Pharmaceutical manufacturers |
| `generic_medicines` | `id`, `name` (UNIQUE), `therapeutic_class`, `description`, `notes`, `is_active` | Active chemical/generic ingredients |
| `medicine_units` | `id`, `name` (UNIQUE), `abbreviation`, `conversion_factor`, `is_active` | Base & packaging units (Tablet, Strip, Box, Bottle) |
| `medicines` | `id`, `sku` (UNIQUE), `name`, `brand_name`, `generic_id` (FK), `manufacturer_id` (FK), `category_id` (FK), `dosage_form`, `strength`, `packaging`, `base_unit_id` (FK), `pack_size` (INT > 0), `barcode` (UNIQUE nullable), `default_purchase_price_minor`, `default_selling_price_minor`, `tax_rate_id` (FK), `reorder_level`, `prescription_type` (`OTC`\|`RX`\|`CONTROLLED`), `is_active`, `description`, `created_at`, `updated_at` | Master medicine catalog |
| `medicine_barcodes` | `id`, `medicine_id` (FK), `barcode` (UNIQUE), `unit_label`, `units_per_scan` | Supports multiple barcodes per medicine (e.g., strip barcode vs box barcode) |
| `medicine_batches` | `id`, `medicine_id` (FK), `batch_number`, `manufacturing_date`, `expiry_date`, `purchase_cost_minor`, `selling_price_minor`, `supplier_id` (FK nullable), `goods_receipt_item_id` (FK nullable), `status` (`ACTIVE`\|`QUARANTINED`\|`EXPIRED`\|`WRITTEN_OFF`\|`DEPLETED`), `quarantine_reason`, `quarantined_at`, `quarantined_by`, `written_off_reason`, `written_off_at`, `written_off_by`, `created_at`, `updated_at`, `UNIQUE (medicine_id, batch_number, expiry_date)` | Individual physical batches with actual cost, expiry & quarantine/write-off metadata |
| `batch_inventory` | `id`, `batch_id` (FK), `branch_id` (FK), `quantity_on_hand` (INT >= 0 unless configured), `reserved_quantity` (INT >= 0), `updated_at`, `UNIQUE (batch_id, branch_id)` | Authoritative stock per batch per branch |
| `stock_movements` | `id`, `branch_id` (FK), `medicine_id` (FK), `batch_id` (FK), `movement_type` (`OPENING_STOCK`\|`PURCHASE_RECEIPT`\|`SALE`\|`SALE_RETURN`\|`PURCHASE_RETURN`\|`ADJUSTMENT_IN`\|`ADJUSTMENT_OUT`\|`TRANSFER_IN`\|`TRANSFER_OUT`\|`EXPIRED_WRITEOFF`), `quantity_delta` (INT != 0), `previous_quantity` (INT), `balance_after` (INT), `unit_cost_minor`, `reference_type`, `reference_id`, `reason`, `created_by` (FK), `created_at` | Immutable stock audit trail |
| `stock_adjustments` | `id`, `adjustment_no` (UNIQUE), `branch_id` (FK), `medicine_id` (FK), `batch_id` (FK), `quantity_delta`, `reason_code` (`DAMAGE`\|`COUNT_VARIANCE`\|`EXPIRY_WRITEOFF`\|`OPENING_BALANCE`\|`OTHER`), `notes`, `approved_by` (FK), `created_by` (FK), `created_at` | Explicit stock adjustments |
| `stock_transfers` | `id`, `transfer_no` (UNIQUE), `from_branch_id` (FK), `to_branch_id` (FK), `status` (`DRAFT`\|`APPROVED`\|`IN_TRANSIT`\|`RECEIVED`\|`CANCELLED`), `notes`, `created_by` (FK), `approved_by`, `approved_at`, `dispatched_at`, `received_by`, `received_at`, `cancelled_by`, `cancelled_at`, `created_at` | Inter-branch stock transfers |
| `stock_transfer_items` | `id`, `transfer_id` (FK), `medicine_id` (FK), `batch_id` (FK), `quantity` | Line items for transfers |

**FEFO Query Rule**:
Sellable batches for a medicine are selected where:
- `medicine_batches.status = 'ACTIVE'`
- `medicine_batches.expiry_date >= :business_today`
- `batch_inventory.quantity_on_hand - batch_inventory.reserved_quantity > 0`
Ordered by `medicine_batches.expiry_date ASC, medicine_batches.created_at ASC`.

---

### 2.3 Suppliers & Purchases

| Table | Key Columns | Purpose |
|---|---|---|
| `suppliers` | `id`, `code` (UNIQUE), `name`, `company_name`, `contact_person`, `phone`, `email`, `address`, `city`, `tax_no`, `opening_balance_minor`, `notes`, `is_active`, `created_at`, `updated_at` | Vendor directory |
| `purchase_orders` | `id`, `po_number` (UNIQUE), `branch_id` (FK), `supplier_id` (FK), `order_date`, `expected_date`, `status` (`DRAFT`\|`ORDERED`\|`PARTIAL`\|`RECEIVED`\|`CANCELLED`), `subtotal_minor`, `discount_minor`, `tax_minor`, `total_minor`, `notes`, `created_by` (FK), `ordered_at`, `cancelled_by`, `cancelled_at`, `created_at`, `updated_at` | Purchase orders |
| `purchase_order_items` | `id`, `po_id` (FK), `medicine_id` (FK), `unit_id` (FK), `ordered_qty`, `received_qty`, `unit_cost_minor`, `discount_minor`, `tax_rate_bps`, `tax_minor`, `line_total_minor` | PO line items |
| `goods_receipts` | `id`, `grn_number` (UNIQUE), `idempotency_key` (UNIQUE), `po_id` (FK nullable), `branch_id` (FK), `supplier_id` (FK), `supplier_invoice_no`, `received_date`, `status` (`POSTED`), `subtotal_minor`, `discount_minor`, `tax_minor`, `total_minor`, `notes`, `received_by` (FK), `created_at` | Receiving goods into batch inventory |
| `goods_receipt_items` | `id`, `grn_id` (FK), `po_item_id` (FK nullable), `medicine_id` (FK), `batch_id` (FK), `batch_number`, `manufacturing_date`, `expiry_date`, `quantity_received`, `bonus_quantity`, `unit_cost_minor`, `selling_price_minor`, `discount_minor`, `tax_minor`, `line_total_minor` | Creates/updates `medicine_batches` + `batch_inventory` + `stock_movements` |
| `purchase_invoices` | `id`, `invoice_number` (UNIQUE), `grn_id` (FK, partial unique active), `po_id` (FK nullable), `supplier_id` (FK), `supplier_invoice_no`, `invoice_date`, `due_date`, `subtotal_minor`, `discount_minor`, `tax_minor`, `total_minor`, `paid_minor`, `balance_due_minor`, `status` (`UNPAID`\|`PARTIAL`\|`PAID`\|`OVERDUE`\|`CANCELLED`), `notes`, `created_by`, `cancelled_by`, `cancelled_at`, `created_at` | Payable invoice tracking |
| `purchase_invoice_items` | `id`, `purchase_invoice_id` (FK), `medicine_id` (FK), `batch_id` (FK), `quantity`, `unit_cost_minor`, `discount_minor`, `tax_minor`, `line_total_minor` | Line items on purchase invoice |
| `purchase_returns` | `id`, `return_number` (UNIQUE), `idempotency_key` (UNIQUE), `grn_id` (FK nullable), `purchase_invoice_id` (FK nullable), `supplier_id` (FK), `branch_id` (FK), `return_date`, `reason_code`, `reason`, `supplier_credit_ref`, `notes`, `total_minor`, `status` (`POSTED`\|`REVERSED`), `created_by` (FK), `created_at` | Returning received stock to suppliers |
| `purchase_return_items` | `id`, `purchase_return_id` (FK), `goods_receipt_item_id` (FK nullable), `medicine_id` (FK), `batch_id` (FK), `quantity`, `unit_cost_minor`, `line_total_minor`, `physical_stock_deducted` | Deducts batch inventory + logs `PURCHASE_RETURN` stock movement |
| `supplier_payments` | `id`, `payment_no` (UNIQUE), `idempotency_key` (UNIQUE), `supplier_id` (FK), `purchase_invoice_id` (FK nullable), `payment_date`, `payment_method` (`CASH`\|`BANK`\|`CARD`\|`CHEQUE`\|`OTHER`), `amount_minor`, `is_advance`, `reference_no`, `notes`, `status` (`POSTED`\|`REVERSED`), `reversal_of_id`, `reversed_by`, `reversed_at`, `reversal_reason`, `created_by` (FK), `created_at` | Payments, advances & reversals to suppliers |

---

### 2.4 Customers, Prescriptions & POS Sales

| Table | Key Columns | Purpose |
|---|---|---|
| `customers` | `id`, `code` (UNIQUE), `name`, `phone`, `email`, `address`, `cnic_or_id`, `customer_type`, `credit_limit_minor`, `opening_balance_minor`, `notes`, `is_walk_in` (0/1), `is_active`, `created_at`, `updated_at` | Customer directory & credit limits |
| `customer_payments` | `id`, `payment_no` (UNIQUE), `idempotency_key` (UNIQUE), `customer_id` (FK), `branch_id` (FK), `cash_session_id` (FK nullable), `payment_date`, `payment_method`, `amount_minor`, `allocated_minor`, `unallocated_minor`, `status` (`POSTED`\|`REVERSED`), `reversal_of_id`, `reversal_reason` | Customer AR payment collection & reversals |
| `customer_payment_allocations` | `id`, `customer_payment_id` (FK), `sale_id` (FK), `amount_minor`, `created_at` | Invoice-level AR payment allocation |
| `prescriptions` | `id`, `prescription_no` (UNIQUE), `customer_id` (FK nullable), `patient_name`, `patient_age`, `prescriber_name`, `prescriber_license`, `prescription_date`, `expiry_date`, `status` (`PENDING_REVIEW`\|`VERIFIED`\|`PARTIAL`\|`DISPENSED`\|`CANCELLED`), `requires_review`, `verified_by`, `verified_at`, `notes`, `created_by` (FK), `created_at`, `updated_at` | Prescription records & pharmacist verification |
| `prescription_items` | `id`, `prescription_id` (FK), `medicine_id` (FK), `medicine_name_written`, `strength`, `dosage_instructions`, `frequency`, `duration`, `prescribed_qty`, `dispensed_qty`, `item_notes` | Rx items & dispensed quantity tracking |
| `prescription_amendments` | `id`, `prescription_id` (FK), `amendment_type`, `summary`, `previous_json`, `new_json`, `reason`, `amended_by` (FK), `amended_at` | Immutable prescription amendment audit history |
| `prescription_dispensings` | `id`, `prescription_id` (FK), `prescription_item_id` (FK), `sale_id` (FK), `sale_item_id` (FK), `batch_id` (FK), `quantity`, `dispensed_by` (FK), `dispensed_at` | Atomic Rx-to-POS dispensing link |
| `prescription_attachments` | `id`, `prescription_id` (FK), `stored_filename` (UNIQUE), `original_filename`, `mime_type`, `size_bytes`, `sha256_checksum`, `uploaded_by` (FK), `uploaded_at` | Local scanned prescription attachment metadata |
| `sales` | `id`, `invoice_number` (UNIQUE), `idempotency_key` (UNIQUE), `branch_id` (FK), `customer_id` (FK nullable), `customer_name_snapshot`, `prescription_id` (FK nullable), `cash_session_id` (FK nullable), `cashier_id` (FK), `cashier_name_snapshot`, `status` (`HELD`\|`COMPLETED`\|`PARTIAL_RETURN`\|`RETURNED`\|`VOIDED`), `sale_date`, `subtotal_minor`, `discount_minor`, `invoice_discount_minor`, `tax_minor`, `total_minor`, `paid_minor`, `change_minor`, `balance_due_minor`, `total_cost_minor`, `notes`, `created_at`, `completed_at` | Sales header (completed invoices, discounts, snapshots) |
| `held_sales` | `id`, `hold_number` (UNIQUE), `hold_reference`, `branch_id` (FK), `customer_id` (FK nullable), `cashier_id` (FK), `items_json`, `invoice_discount_minor`, `notes`, `status` (`HELD`\|`RESUMED`\|`CANCELLED`), `resumed_sale_id` (FK nullable), `cancelled_by` (FK nullable), `cancelled_at`, `created_at`, `updated_at` | Parked POS carts without stock deduction |
| `sale_items` | `id`, `sale_id` (FK), `medicine_id` (FK), `batch_id` (FK), `medicine_name_snapshot`, `sku_snapshot`, `barcode_snapshot`, `batch_number_snapshot`, `expiry_date_snapshot`, `quantity`, `original_unit_price_minor`, `unit_price_minor`, `unit_cost_minor`, `discount_minor`, `tax_rate_bps`, `tax_minor`, `line_total_minor`, `returned_qty` | Batch-linked sale items with immutable snapshot prices, batch numbers, and cost |
| `sale_payments` | `id`, `sale_id` (FK), `payment_method` (`CASH`\|`CARD`\|`BANK`\|`CREDIT`\|`OTHER`), `amount_minor`, `reference_no`, `status` (`POSTED`\|...), `reversal_of_id` (FK nullable), `received_by` (FK), `created_at` | Split, single, and reversal payment records |
| `sales_returns` | `id`, `return_number` (UNIQUE), `idempotency_key` (UNIQUE partial), `original_sale_id` (FK), `branch_id` (FK), `customer_id` (FK nullable), `cash_session_id` (FK nullable), `return_date`, `reason_code`, `reason`, `refund_method`, `status`, `total_refund_minor`, `created_by` (FK), `created_at` | Customer returns & refunds |
| `sales_return_items` | `id`, `sales_return_id` (FK), `sale_item_id` (FK), `medicine_id` (FK), `batch_id` (FK), `medicine_name_snapshot`, `batch_number_snapshot`, `quantity`, `unit_refund_minor`, `unit_cost_minor`, `line_refund_minor`, `restock_action` (`RESTOCK`\|`QUARANTINE`\|`DAMAGED`), `restock_eligible` (0/1), `restocked` (0/1) | Linked to original `sale_item` and `batch_id` with restock policy |

---

### 2.5 Finance, Cash Register & Ledgers

| Table | Key Columns | Purpose |
|---|---|---|
| `accounts` | `id`, `code` (UNIQUE), `name`, `account_type` (`ASSET`\|`LIABILITY`\|`EQUITY`\|`REVENUE`\|`EXPENSE`), `is_system`, `is_active` | Chart of accounts (`1010`–`6010`, incl. `3010` Equity & `4090` Other Income) |
| `accounting_periods` | `id`, `name` (UNIQUE), `fiscal_year`, `start_date`, `end_date`, `status` (`OPEN`\|`CLOSED`), `closed_by`, `closed_at`, `reopened_by`, `reopened_at`, `notes` | Fiscal period boundaries & posting lock |
| `journal_entries` | `id`, `journal_number` (UNIQUE), `idempotency_key` (UNIQUE), `branch_id` (FK), `entry_date`, `source_type`, `source_id`, `description`, `status` (`DRAFT`\|`POSTED`\|`REVERSED`), `total_debit_minor`, `total_credit_minor`, `reversal_of_id`, `reversed_by_id` | Double-entry journal header (immutable once posted) |
| `journal_entry_lines` | `id`, `journal_entry_id` (FK), `line_no`, `account_id` (FK), `debit_minor`, `credit_minor`, `description` | Balanced journal debit/credit lines |
| `financial_transactions` | `id`, `txn_number` (UNIQUE), `txn_date`, `account_id` (FK), `entry_type` (`DEBIT`\|`CREDIT`), `amount_minor` (> 0), `reference_type`, `reference_id`, `reversal_of_id` (FK nullable), `description`, `created_by` (FK), `created_at` | Immutable accounting ledger |
| `expense_categories` | `id`, `name` (UNIQUE), `description`, `is_active` | Rent, Utilities, Salaries, Packaging, Maintenance |
| `expenses` | `id`, `expense_no` (UNIQUE), `branch_id` (FK), `category_id` (FK), `account_id` (FK), `cash_session_id` (FK nullable), `payment_method`, `amount_minor`, `expense_date`, `vendor_name`, `reference_no`, `notes`, `status` (`POSTED`\|`APPROVED`\|`REVERSED`), `approved_by`, `reversed_by`, `reversal_reason`, `attachment_filename`, `created_by` (FK), `created_at` | Operating expenses with approval & reversal |
| `customer_ledger` | `id`, `customer_id` (FK), `entry_date`, `entry_type` (`SALE_CREDIT`\|`PAYMENT`\|`RETURN_CREDIT`\|`ADJUSTMENT`), `debit_minor`, `credit_minor`, `balance_after_minor`, `reference_type`, `reference_id`, `notes`, `created_by` (FK), `created_at` | Customer receivables ledger |
| `supplier_ledger` | `id`, `supplier_id` (FK), `entry_date`, `entry_type` (`PURCHASE_INVOICE`\|`PAYMENT`\|`PURCHASE_RETURN`\|`ADJUSTMENT`), `debit_minor`, `credit_minor`, `balance_after_minor`, `reference_type`, `reference_id`, `notes`, `created_by` (FK), `created_at` | Supplier payables ledger |
| `cash_registers` | `id`, `branch_id` (FK), `name`, `is_active` | Physical POS cash drawers |
| `cash_sessions` | `id`, `register_id` (FK), `opened_by` (FK), `closed_by` (FK nullable), `opened_at`, `closed_at`, `opening_cash_minor`, `expected_cash_minor`, `counted_cash_minor`, `variance_minor`, `status` (`OPEN`\|`CLOSED`), `notes` | Daily shift cash open/close & reconciliation |

---

### 2.6 System, Settings, Notifications, Audit & Backups

| Table | Key Columns | Purpose |
|---|---|---|
| `tax_rates` | `id`, `name` (UNIQUE), `rate_bps` (basis points, e.g. `1700` = `17.00%`), `is_inclusive`, `is_default`, `is_active`, `effective_from`, `effective_to`, `updated_at` | Exact integer basis-point tax configuration |
| `tax_rate_history` | `id`, `tax_rate_id` (FK), `name`, `rate_bps`, `is_inclusive`, `is_active`, `effective_from`, `effective_to`, `changed_by` (FK), `changed_at` | Immutable tax configuration audit history |
| `pharmacy_settings` | `id`, `pharmacy_id` (FK), `currency_code`, `currency_symbol`, `currency_minor_unit`, `currency_display_format`, `date_format`, `time_format`, `timezone`, `low_stock_threshold`, `expiry_warning_days`, `allow_negative_stock`, `allow_restock_on_return`, `default_payment_method`, `max_discount_bps`, `require_cash_session`, `receipt_format`, `receipt_footer`, `return_policy_text`, `printer_name`, `receipt_copies`, `auto_print_receipt`, `show_batch_expiry_on_receipt`, `inactivity_lock_minutes`, `failed_login_max_attempts`, `failed_login_lockout_minutes`, `backup_directory`, `backup_retention_count`, `backup_auto_on_close`, `invoice_prefix`, `updated_at` | Centralized per-installation operational, POS, printer, security & backup preferences |
| `notifications` | `id`, `category` (`LOW_STOCK`\|`NEAR_EXPIRY`\|`EXPIRED`\|`SYSTEM`), `severity` (`INFO`\|`WARN`\|`CRITICAL`), `title`, `message`, `reference_type`, `reference_id`, `is_read`, `created_at` | Persistent alert center |
| `audit_logs` | `id`, `user_id` (FK nullable), `username`, `branch_id`, `role_snapshot`, `action`, `module`, `record_type`, `record_id`, `summary`, `details_json`, `prev_hash`, `entry_hash`, `created_at` | Append-only SHA-256 hash-chained audit trail |
| `backups` | `id`, `file_path`, `file_name`, `manifest_path`, `size_bytes`, `sha256_checksum`, `trigger_type` (`MANUAL`\|`SCHEDULED`\|`PRE_RESTORE`), `trigger_label` (`MANUAL`\|`SCHEDULED`\|`PRE_RESTORE`\|`AUTO_ON_CLOSE`), `integrity_status` (`VERIFIED`\|`FAILED`), `app_version`, `schema_version`, `pharmacy_id`, `pharmacy_name`, `is_deleted`, `created_by` (FK nullable), `created_at` | Local backup catalog |
| `app_settings` | `key` (PK), `value_json`, `updated_at` | Key-value technical settings (backup schedule, retention, license path, schema metadata) |

---

## 3. Critical Indexes

- `idx_medicines_name` on `medicines(name)`
- `idx_medicines_brand` on `medicines(brand_name)`
- `idx_medicines_barcode` on `medicines(barcode)`
- `idx_medicine_barcodes_code` on `medicine_barcodes(barcode)`
- `idx_batches_medicine_expiry` on `medicine_batches(medicine_id, expiry_date, status)`
- `idx_batches_number` on `medicine_batches(batch_number)`
- `idx_batches_expiry_status` on `medicine_batches(expiry_date, status)`
- `idx_stock_movements_med_date` on `stock_movements(medicine_id, created_at)`
- `idx_sales_date_status` on `sales(sale_date, status)`
- `idx_sales_customer` on `sales(customer_id, sale_date)`
- `idx_sale_items_sale` on `sale_items(sale_id)`
- `idx_sale_items_batch` on `sale_items(batch_id)`
- `idx_customer_ledger_cust_date` on `customer_ledger(customer_id, entry_date)`
- `idx_supplier_ledger_supp_date` on `supplier_ledger(supplier_id, entry_date)`
- `idx_audit_logs_created` on `audit_logs(created_at)`

---

## 4. Database Immutability & Integrity Triggers

1. **Audit Log Protection**:
   - `BEFORE UPDATE ON audit_logs` -> `RAISE(ABORT, 'audit_logs are immutable')`
   - `BEFORE DELETE ON audit_logs` -> `RAISE(ABORT, 'audit_logs cannot be deleted')`
2. **Financial Ledger Protection**:
   - `BEFORE UPDATE ON financial_transactions` -> `RAISE(ABORT, 'financial_transactions are immutable; post a reversal entry')`
   - `BEFORE DELETE ON financial_transactions` -> `RAISE(ABORT, 'financial_transactions cannot be deleted')`
3. **Stock Movement Protection**:
   - `BEFORE UPDATE ON stock_movements` -> `RAISE(ABORT, 'stock_movements are immutable')`
   - `BEFORE DELETE ON stock_movements` -> `RAISE(ABORT, 'stock_movements cannot be deleted')`
4. **Negative Stock Guard** (when `allow_negative_stock = 0`):
   - Enforced both in Rust domain logic and via `CHECK (quantity_on_hand >= 0)` / conditional update in `batch_inventory`.
