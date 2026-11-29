-- PharmaDesk Initial Schema Migration (0001_init.sql)
-- Strictly offline SQLite relational schema with integer minor currency units (_minor)

-- ---------------------------------------------------------------------------
-- 1. Organization, Users & RBAC
-- ---------------------------------------------------------------------------

CREATE TABLE IF NOT EXISTS pharmacies (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    owner_name TEXT,
    legal_name TEXT,
    license_no TEXT,
    ntn_no TEXT,
    phone TEXT,
    email TEXT,
    address TEXT,
    logo_path TEXT,
    is_active INTEGER NOT NULL DEFAULT 1,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS branches (
    id TEXT PRIMARY KEY,
    pharmacy_id TEXT NOT NULL REFERENCES pharmacies(id) ON DELETE RESTRICT,
    code TEXT NOT NULL UNIQUE,
    name TEXT NOT NULL,
    address TEXT,
    phone TEXT,
    is_default INTEGER NOT NULL DEFAULT 0,
    is_active INTEGER NOT NULL DEFAULT 1,
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS users (
    id TEXT PRIMARY KEY,
    branch_id TEXT NOT NULL REFERENCES branches(id) ON DELETE RESTRICT,
    username TEXT NOT NULL UNIQUE,
    full_name TEXT NOT NULL,
    password_hash TEXT NOT NULL,
    pin_hash TEXT,
    phone TEXT,
    is_active INTEGER NOT NULL DEFAULT 1,
    failed_login_count INTEGER NOT NULL DEFAULT 0,
    locked_until TEXT,
    last_login_at TEXT,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS roles (
    id TEXT PRIMARY KEY,
    code TEXT NOT NULL UNIQUE,
    name TEXT NOT NULL,
    description TEXT,
    is_system INTEGER NOT NULL DEFAULT 1
);

CREATE TABLE IF NOT EXISTS permissions (
    id TEXT PRIMARY KEY,
    code TEXT NOT NULL UNIQUE,
    module TEXT NOT NULL,
    description TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS user_roles (
    user_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    role_id TEXT NOT NULL REFERENCES roles(id) ON DELETE CASCADE,
    PRIMARY KEY (user_id, role_id)
);

CREATE TABLE IF NOT EXISTS role_permissions (
    role_id TEXT NOT NULL REFERENCES roles(id) ON DELETE CASCADE,
    permission_id TEXT NOT NULL REFERENCES permissions(id) ON DELETE CASCADE,
    PRIMARY KEY (role_id, permission_id)
);

CREATE TABLE IF NOT EXISTS login_history (
    id TEXT PRIMARY KEY,
    user_id TEXT REFERENCES users(id) ON DELETE SET NULL,
    username_attempted TEXT NOT NULL,
    success INTEGER NOT NULL,
    failure_reason TEXT,
    event_type TEXT NOT NULL,
    created_at TEXT NOT NULL
);

-- ---------------------------------------------------------------------------
-- 2. Medicine Catalog & Batch Inventory
-- ---------------------------------------------------------------------------

CREATE TABLE IF NOT EXISTS medicine_categories (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL UNIQUE,
    description TEXT,
    is_active INTEGER NOT NULL DEFAULT 1
);

CREATE TABLE IF NOT EXISTS manufacturers (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL UNIQUE,
    country TEXT,
    contact_info TEXT,
    is_active INTEGER NOT NULL DEFAULT 1
);

CREATE TABLE IF NOT EXISTS generic_medicines (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL UNIQUE,
    therapeutic_class TEXT,
    notes TEXT
);

CREATE TABLE IF NOT EXISTS medicine_units (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL UNIQUE,
    abbreviation TEXT NOT NULL,
    conversion_factor INTEGER NOT NULL DEFAULT 1 CHECK (conversion_factor > 0)
);

CREATE TABLE IF NOT EXISTS tax_rates (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL UNIQUE,
    rate_bps INTEGER NOT NULL DEFAULT 0 CHECK (rate_bps >= 0),
    is_default INTEGER NOT NULL DEFAULT 0,
    is_active INTEGER NOT NULL DEFAULT 1
);

CREATE TABLE IF NOT EXISTS medicines (
    id TEXT PRIMARY KEY,
    sku TEXT NOT NULL UNIQUE,
    name TEXT NOT NULL,
    brand_name TEXT,
    generic_id TEXT REFERENCES generic_medicines(id) ON DELETE SET NULL,
    manufacturer_id TEXT REFERENCES manufacturers(id) ON DELETE SET NULL,
    category_id TEXT REFERENCES medicine_categories(id) ON DELETE SET NULL,
    dosage_form TEXT,
    strength TEXT,
    packaging TEXT,
    base_unit_id TEXT REFERENCES medicine_units(id) ON DELETE SET NULL,
    pack_size INTEGER NOT NULL DEFAULT 1 CHECK (pack_size > 0),
    barcode TEXT UNIQUE,
    default_purchase_price_minor INTEGER NOT NULL DEFAULT 0 CHECK (default_purchase_price_minor >= 0),
    default_selling_price_minor INTEGER NOT NULL DEFAULT 0 CHECK (default_selling_price_minor >= 0),
    tax_rate_id TEXT REFERENCES tax_rates(id) ON DELETE SET NULL,
    reorder_level INTEGER NOT NULL DEFAULT 10 CHECK (reorder_level >= 0),
    prescription_type TEXT NOT NULL DEFAULT 'OTC' CHECK (prescription_type IN ('OTC', 'RX', 'CONTROLLED')),
    is_active INTEGER NOT NULL DEFAULT 1,
    description TEXT,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS medicine_barcodes (
    id TEXT PRIMARY KEY,
    medicine_id TEXT NOT NULL REFERENCES medicines(id) ON DELETE CASCADE,
    barcode TEXT NOT NULL UNIQUE,
    unit_label TEXT,
    units_per_scan INTEGER NOT NULL DEFAULT 1 CHECK (units_per_scan > 0)
);

CREATE TABLE IF NOT EXISTS suppliers (
    id TEXT PRIMARY KEY,
    code TEXT NOT NULL UNIQUE,
    name TEXT NOT NULL,
    company_name TEXT,
    phone TEXT,
    email TEXT,
    address TEXT,
    tax_no TEXT,
    opening_balance_minor INTEGER NOT NULL DEFAULT 0,
    is_active INTEGER NOT NULL DEFAULT 1,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS medicine_batches (
    id TEXT PRIMARY KEY,
    medicine_id TEXT NOT NULL REFERENCES medicines(id) ON DELETE RESTRICT,
    batch_number TEXT NOT NULL,
    manufacturing_date TEXT,
    expiry_date TEXT NOT NULL,
    purchase_cost_minor INTEGER NOT NULL CHECK (purchase_cost_minor >= 0),
    selling_price_minor INTEGER NOT NULL CHECK (selling_price_minor >= 0),
    supplier_id TEXT REFERENCES suppliers(id) ON DELETE SET NULL,
    goods_receipt_item_id TEXT,
    status TEXT NOT NULL DEFAULT 'ACTIVE' CHECK (status IN ('ACTIVE', 'QUARANTINED', 'EXPIRED', 'DEPLETED')),
    created_at TEXT NOT NULL,
    UNIQUE (medicine_id, batch_number, expiry_date)
);

CREATE TABLE IF NOT EXISTS batch_inventory (
    id TEXT PRIMARY KEY,
    batch_id TEXT NOT NULL UNIQUE REFERENCES medicine_batches(id) ON DELETE RESTRICT,
    branch_id TEXT NOT NULL REFERENCES branches(id) ON DELETE RESTRICT,
    quantity_on_hand INTEGER NOT NULL DEFAULT 0,
    reserved_quantity INTEGER NOT NULL DEFAULT 0 CHECK (reserved_quantity >= 0),
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS stock_movements (
    id TEXT PRIMARY KEY,
    branch_id TEXT NOT NULL REFERENCES branches(id) ON DELETE RESTRICT,
    medicine_id TEXT NOT NULL REFERENCES medicines(id) ON DELETE RESTRICT,
    batch_id TEXT NOT NULL REFERENCES medicine_batches(id) ON DELETE RESTRICT,
    movement_type TEXT NOT NULL CHECK (
        movement_type IN (
            'PURCHASE_RECEIPT', 'SALE', 'SALE_RETURN', 'PURCHASE_RETURN',
            'ADJUSTMENT_IN', 'ADJUSTMENT_OUT', 'TRANSFER_IN', 'TRANSFER_OUT',
            'EXPIRED_WRITEOFF'
        )
    ),
    quantity_delta INTEGER NOT NULL CHECK (quantity_delta != 0),
    balance_after INTEGER NOT NULL,
    unit_cost_minor INTEGER NOT NULL DEFAULT 0,
    reference_type TEXT NOT NULL,
    reference_id TEXT NOT NULL,
    reason TEXT NOT NULL,
    created_by TEXT NOT NULL REFERENCES users(id) ON DELETE RESTRICT,
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS stock_adjustments (
    id TEXT PRIMARY KEY,
    adjustment_no TEXT NOT NULL UNIQUE,
    branch_id TEXT NOT NULL REFERENCES branches(id) ON DELETE RESTRICT,
    medicine_id TEXT NOT NULL REFERENCES medicines(id) ON DELETE RESTRICT,
    batch_id TEXT NOT NULL REFERENCES medicine_batches(id) ON DELETE RESTRICT,
    quantity_delta INTEGER NOT NULL CHECK (quantity_delta != 0),
    reason_code TEXT NOT NULL CHECK (reason_code IN ('DAMAGE', 'COUNT_VARIANCE', 'EXPIRY_WRITEOFF', 'OPENING_BALANCE', 'OTHER')),
    notes TEXT,
    approved_by TEXT NOT NULL REFERENCES users(id) ON DELETE RESTRICT,
    created_by TEXT NOT NULL REFERENCES users(id) ON DELETE RESTRICT,
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS stock_transfers (
    id TEXT PRIMARY KEY,
    transfer_no TEXT NOT NULL UNIQUE,
    from_branch_id TEXT NOT NULL REFERENCES branches(id) ON DELETE RESTRICT,
    to_branch_id TEXT NOT NULL REFERENCES branches(id) ON DELETE RESTRICT,
    status TEXT NOT NULL DEFAULT 'COMPLETED' CHECK (status IN ('DRAFT', 'COMPLETED', 'CANCELLED')),
    notes TEXT,
    created_by TEXT NOT NULL REFERENCES users(id) ON DELETE RESTRICT,
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS stock_transfer_items (
    id TEXT PRIMARY KEY,
    transfer_id TEXT NOT NULL REFERENCES stock_transfers(id) ON DELETE CASCADE,
    medicine_id TEXT NOT NULL REFERENCES medicines(id) ON DELETE RESTRICT,
    batch_id TEXT NOT NULL REFERENCES medicine_batches(id) ON DELETE RESTRICT,
    quantity INTEGER NOT NULL CHECK (quantity > 0)
);

-- ---------------------------------------------------------------------------
-- 3. Purchases & Suppliers
-- ---------------------------------------------------------------------------

CREATE TABLE IF NOT EXISTS purchase_orders (
    id TEXT PRIMARY KEY,
    po_number TEXT NOT NULL UNIQUE,
    branch_id TEXT NOT NULL REFERENCES branches(id) ON DELETE RESTRICT,
    supplier_id TEXT NOT NULL REFERENCES suppliers(id) ON DELETE RESTRICT,
    order_date TEXT NOT NULL,
    expected_date TEXT,
    status TEXT NOT NULL DEFAULT 'DRAFT' CHECK (status IN ('DRAFT', 'ORDERED', 'PARTIAL', 'RECEIVED', 'CANCELLED')),
    subtotal_minor INTEGER NOT NULL DEFAULT 0,
    discount_minor INTEGER NOT NULL DEFAULT 0,
    tax_minor INTEGER NOT NULL DEFAULT 0,
    total_minor INTEGER NOT NULL DEFAULT 0,
    notes TEXT,
    created_by TEXT NOT NULL REFERENCES users(id) ON DELETE RESTRICT,
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS purchase_order_items (
    id TEXT PRIMARY KEY,
    po_id TEXT NOT NULL REFERENCES purchase_orders(id) ON DELETE CASCADE,
    medicine_id TEXT NOT NULL REFERENCES medicines(id) ON DELETE RESTRICT,
    ordered_qty INTEGER NOT NULL CHECK (ordered_qty > 0),
    received_qty INTEGER NOT NULL DEFAULT 0 CHECK (received_qty >= 0),
    unit_cost_minor INTEGER NOT NULL CHECK (unit_cost_minor >= 0),
    discount_minor INTEGER NOT NULL DEFAULT 0,
    tax_minor INTEGER NOT NULL DEFAULT 0,
    line_total_minor INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE IF NOT EXISTS goods_receipts (
    id TEXT PRIMARY KEY,
    grn_number TEXT NOT NULL UNIQUE,
    po_id TEXT REFERENCES purchase_orders(id) ON DELETE SET NULL,
    branch_id TEXT NOT NULL REFERENCES branches(id) ON DELETE RESTRICT,
    supplier_id TEXT NOT NULL REFERENCES suppliers(id) ON DELETE RESTRICT,
    supplier_invoice_no TEXT,
    received_date TEXT NOT NULL,
    status TEXT NOT NULL DEFAULT 'POSTED',
    subtotal_minor INTEGER NOT NULL DEFAULT 0,
    discount_minor INTEGER NOT NULL DEFAULT 0,
    tax_minor INTEGER NOT NULL DEFAULT 0,
    total_minor INTEGER NOT NULL DEFAULT 0,
    notes TEXT,
    received_by TEXT NOT NULL REFERENCES users(id) ON DELETE RESTRICT,
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS goods_receipt_items (
    id TEXT PRIMARY KEY,
    grn_id TEXT NOT NULL REFERENCES goods_receipts(id) ON DELETE CASCADE,
    medicine_id TEXT NOT NULL REFERENCES medicines(id) ON DELETE RESTRICT,
    batch_id TEXT NOT NULL REFERENCES medicine_batches(id) ON DELETE RESTRICT,
    batch_number TEXT NOT NULL,
    manufacturing_date TEXT,
    expiry_date TEXT NOT NULL,
    quantity_received INTEGER NOT NULL CHECK (quantity_received > 0),
    bonus_quantity INTEGER NOT NULL DEFAULT 0 CHECK (bonus_quantity >= 0),
    unit_cost_minor INTEGER NOT NULL CHECK (unit_cost_minor >= 0),
    selling_price_minor INTEGER NOT NULL CHECK (selling_price_minor >= 0),
    discount_minor INTEGER NOT NULL DEFAULT 0,
    tax_minor INTEGER NOT NULL DEFAULT 0,
    line_total_minor INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE IF NOT EXISTS purchase_invoices (
    id TEXT PRIMARY KEY,
    invoice_number TEXT NOT NULL UNIQUE,
    grn_id TEXT NOT NULL REFERENCES goods_receipts(id) ON DELETE RESTRICT,
    supplier_id TEXT NOT NULL REFERENCES suppliers(id) ON DELETE RESTRICT,
    supplier_invoice_no TEXT,
    invoice_date TEXT NOT NULL,
    due_date TEXT,
    total_minor INTEGER NOT NULL DEFAULT 0,
    paid_minor INTEGER NOT NULL DEFAULT 0,
    balance_due_minor INTEGER NOT NULL DEFAULT 0,
    status TEXT NOT NULL DEFAULT 'UNPAID' CHECK (status IN ('UNPAID', 'PARTIAL', 'PAID')),
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS purchase_invoice_items (
    id TEXT PRIMARY KEY,
    purchase_invoice_id TEXT NOT NULL REFERENCES purchase_invoices(id) ON DELETE CASCADE,
    medicine_id TEXT NOT NULL REFERENCES medicines(id) ON DELETE RESTRICT,
    batch_id TEXT NOT NULL REFERENCES medicine_batches(id) ON DELETE RESTRICT,
    quantity INTEGER NOT NULL CHECK (quantity > 0),
    unit_cost_minor INTEGER NOT NULL,
    discount_minor INTEGER NOT NULL DEFAULT 0,
    tax_minor INTEGER NOT NULL DEFAULT 0,
    line_total_minor INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS purchase_returns (
    id TEXT PRIMARY KEY,
    return_number TEXT NOT NULL UNIQUE,
    grn_id TEXT REFERENCES goods_receipts(id) ON DELETE SET NULL,
    supplier_id TEXT NOT NULL REFERENCES suppliers(id) ON DELETE RESTRICT,
    branch_id TEXT NOT NULL REFERENCES branches(id) ON DELETE RESTRICT,
    return_date TEXT NOT NULL,
    reason TEXT NOT NULL,
    total_minor INTEGER NOT NULL DEFAULT 0,
    created_by TEXT NOT NULL REFERENCES users(id) ON DELETE RESTRICT,
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS purchase_return_items (
    id TEXT PRIMARY KEY,
    purchase_return_id TEXT NOT NULL REFERENCES purchase_returns(id) ON DELETE CASCADE,
    medicine_id TEXT NOT NULL REFERENCES medicines(id) ON DELETE RESTRICT,
    batch_id TEXT NOT NULL REFERENCES medicine_batches(id) ON DELETE RESTRICT,
    quantity INTEGER NOT NULL CHECK (quantity > 0),
    unit_cost_minor INTEGER NOT NULL,
    line_total_minor INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS supplier_payments (
    id TEXT PRIMARY KEY,
    payment_no TEXT NOT NULL UNIQUE,
    supplier_id TEXT NOT NULL REFERENCES suppliers(id) ON DELETE RESTRICT,
    purchase_invoice_id TEXT REFERENCES purchase_invoices(id) ON DELETE SET NULL,
    payment_date TEXT NOT NULL,
    payment_method TEXT NOT NULL CHECK (payment_method IN ('CASH', 'BANK', 'CARD', 'CHEQUE', 'OTHER')),
    amount_minor INTEGER NOT NULL CHECK (amount_minor > 0),
    reference_no TEXT,
    notes TEXT,
    created_by TEXT NOT NULL REFERENCES users(id) ON DELETE RESTRICT,
    created_at TEXT NOT NULL
);

-- ---------------------------------------------------------------------------
-- 4. Customers, Prescriptions, POS & Sales Returns
-- ---------------------------------------------------------------------------

CREATE TABLE IF NOT EXISTS customers (
    id TEXT PRIMARY KEY,
    code TEXT NOT NULL UNIQUE,
    name TEXT NOT NULL,
    phone TEXT,
    address TEXT,
    cnic_or_id TEXT,
    credit_limit_minor INTEGER NOT NULL DEFAULT 0 CHECK (credit_limit_minor >= 0),
    opening_balance_minor INTEGER NOT NULL DEFAULT 0,
    is_walk_in INTEGER NOT NULL DEFAULT 0,
    is_active INTEGER NOT NULL DEFAULT 1,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS prescriptions (
    id TEXT PRIMARY KEY,
    prescription_no TEXT NOT NULL UNIQUE,
    customer_id TEXT REFERENCES customers(id) ON DELETE SET NULL,
    patient_name TEXT NOT NULL,
    patient_age TEXT,
    prescriber_name TEXT NOT NULL,
    prescriber_license TEXT,
    prescription_date TEXT NOT NULL,
    notes TEXT,
    created_by TEXT NOT NULL REFERENCES users(id) ON DELETE RESTRICT,
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS prescription_items (
    id TEXT PRIMARY KEY,
    prescription_id TEXT NOT NULL REFERENCES prescriptions(id) ON DELETE CASCADE,
    medicine_id TEXT NOT NULL REFERENCES medicines(id) ON DELETE RESTRICT,
    dosage_instructions TEXT,
    prescribed_qty INTEGER NOT NULL CHECK (prescribed_qty > 0),
    dispensed_qty INTEGER NOT NULL DEFAULT 0 CHECK (dispensed_qty >= 0)
);

CREATE TABLE IF NOT EXISTS cash_registers (
    id TEXT PRIMARY KEY,
    branch_id TEXT NOT NULL REFERENCES branches(id) ON DELETE RESTRICT,
    name TEXT NOT NULL,
    is_active INTEGER NOT NULL DEFAULT 1
);

CREATE TABLE IF NOT EXISTS cash_sessions (
    id TEXT PRIMARY KEY,
    register_id TEXT NOT NULL REFERENCES cash_registers(id) ON DELETE RESTRICT,
    opened_by TEXT NOT NULL REFERENCES users(id) ON DELETE RESTRICT,
    closed_by TEXT REFERENCES users(id) ON DELETE RESTRICT,
    opened_at TEXT NOT NULL,
    closed_at TEXT,
    opening_cash_minor INTEGER NOT NULL DEFAULT 0 CHECK (opening_cash_minor >= 0),
    expected_cash_minor INTEGER NOT NULL DEFAULT 0,
    counted_cash_minor INTEGER,
    variance_minor INTEGER,
    status TEXT NOT NULL DEFAULT 'OPEN' CHECK (status IN ('OPEN', 'CLOSED')),
    notes TEXT
);

CREATE TABLE IF NOT EXISTS sales (
    id TEXT PRIMARY KEY,
    invoice_number TEXT NOT NULL UNIQUE,
    idempotency_key TEXT NOT NULL UNIQUE,
    branch_id TEXT NOT NULL REFERENCES branches(id) ON DELETE RESTRICT,
    customer_id TEXT REFERENCES customers(id) ON DELETE RESTRICT,
    prescription_id TEXT REFERENCES prescriptions(id) ON DELETE SET NULL,
    cash_session_id TEXT REFERENCES cash_sessions(id) ON DELETE RESTRICT,
    cashier_id TEXT NOT NULL REFERENCES users(id) ON DELETE RESTRICT,
    status TEXT NOT NULL CHECK (status IN ('HELD', 'COMPLETED', 'PARTIAL_RETURN', 'RETURNED', 'VOIDED')),
    sale_date TEXT NOT NULL,
    subtotal_minor INTEGER NOT NULL DEFAULT 0,
    discount_minor INTEGER NOT NULL DEFAULT 0,
    tax_minor INTEGER NOT NULL DEFAULT 0,
    total_minor INTEGER NOT NULL DEFAULT 0,
    paid_minor INTEGER NOT NULL DEFAULT 0,
    change_minor INTEGER NOT NULL DEFAULT 0,
    balance_due_minor INTEGER NOT NULL DEFAULT 0,
    total_cost_minor INTEGER NOT NULL DEFAULT 0,
    notes TEXT,
    created_at TEXT NOT NULL,
    completed_at TEXT
);

CREATE TABLE IF NOT EXISTS sale_items (
    id TEXT PRIMARY KEY,
    sale_id TEXT NOT NULL REFERENCES sales(id) ON DELETE CASCADE,
    medicine_id TEXT NOT NULL REFERENCES medicines(id) ON DELETE RESTRICT,
    batch_id TEXT NOT NULL REFERENCES medicine_batches(id) ON DELETE RESTRICT,
    quantity INTEGER NOT NULL CHECK (quantity > 0),
    unit_price_minor INTEGER NOT NULL CHECK (unit_price_minor >= 0),
    unit_cost_minor INTEGER NOT NULL CHECK (unit_cost_minor >= 0),
    discount_minor INTEGER NOT NULL DEFAULT 0,
    tax_rate_bps INTEGER NOT NULL DEFAULT 0,
    tax_minor INTEGER NOT NULL DEFAULT 0,
    line_total_minor INTEGER NOT NULL DEFAULT 0,
    returned_qty INTEGER NOT NULL DEFAULT 0 CHECK (returned_qty >= 0)
);

CREATE TABLE IF NOT EXISTS sale_payments (
    id TEXT PRIMARY KEY,
    sale_id TEXT NOT NULL REFERENCES sales(id) ON DELETE CASCADE,
    payment_method TEXT NOT NULL CHECK (payment_method IN ('CASH', 'CARD', 'BANK', 'CREDIT', 'OTHER')),
    amount_minor INTEGER NOT NULL CHECK (amount_minor > 0),
    reference_no TEXT,
    received_by TEXT NOT NULL REFERENCES users(id) ON DELETE RESTRICT,
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS sales_returns (
    id TEXT PRIMARY KEY,
    return_number TEXT NOT NULL UNIQUE,
    original_sale_id TEXT NOT NULL REFERENCES sales(id) ON DELETE RESTRICT,
    branch_id TEXT NOT NULL REFERENCES branches(id) ON DELETE RESTRICT,
    customer_id TEXT REFERENCES customers(id) ON DELETE RESTRICT,
    cash_session_id TEXT REFERENCES cash_sessions(id) ON DELETE RESTRICT,
    return_date TEXT NOT NULL,
    reason TEXT NOT NULL,
    refund_method TEXT NOT NULL CHECK (refund_method IN ('CASH', 'CARD', 'BANK', 'CREDIT_ADJUSTMENT', 'OTHER')),
    total_refund_minor INTEGER NOT NULL DEFAULT 0,
    created_by TEXT NOT NULL REFERENCES users(id) ON DELETE RESTRICT,
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS sales_return_items (
    id TEXT PRIMARY KEY,
    sales_return_id TEXT NOT NULL REFERENCES sales_returns(id) ON DELETE CASCADE,
    sale_item_id TEXT NOT NULL REFERENCES sale_items(id) ON DELETE RESTRICT,
    medicine_id TEXT NOT NULL REFERENCES medicines(id) ON DELETE RESTRICT,
    batch_id TEXT NOT NULL REFERENCES medicine_batches(id) ON DELETE RESTRICT,
    quantity INTEGER NOT NULL CHECK (quantity > 0),
    unit_refund_minor INTEGER NOT NULL,
    unit_cost_minor INTEGER NOT NULL,
    line_refund_minor INTEGER NOT NULL,
    restock_eligible INTEGER NOT NULL DEFAULT 1,
    restocked INTEGER NOT NULL DEFAULT 0
);

-- ---------------------------------------------------------------------------
-- 5. Accounting, Expenses & Ledgers
-- ---------------------------------------------------------------------------

CREATE TABLE IF NOT EXISTS accounts (
    id TEXT PRIMARY KEY,
    code TEXT NOT NULL UNIQUE,
    name TEXT NOT NULL,
    account_type TEXT NOT NULL CHECK (account_type IN ('ASSET', 'LIABILITY', 'EQUITY', 'REVENUE', 'EXPENSE')),
    is_system INTEGER NOT NULL DEFAULT 1,
    is_active INTEGER NOT NULL DEFAULT 1
);

CREATE TABLE IF NOT EXISTS financial_transactions (
    id TEXT PRIMARY KEY,
    txn_number TEXT NOT NULL,
    txn_date TEXT NOT NULL,
    account_id TEXT NOT NULL REFERENCES accounts(id) ON DELETE RESTRICT,
    entry_type TEXT NOT NULL CHECK (entry_type IN ('DEBIT', 'CREDIT')),
    amount_minor INTEGER NOT NULL CHECK (amount_minor > 0),
    reference_type TEXT NOT NULL,
    reference_id TEXT NOT NULL,
    reversal_of_id TEXT REFERENCES financial_transactions(id) ON DELETE RESTRICT,
    description TEXT NOT NULL,
    created_by TEXT NOT NULL REFERENCES users(id) ON DELETE RESTRICT,
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS expense_categories (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL UNIQUE,
    description TEXT,
    is_active INTEGER NOT NULL DEFAULT 1
);

CREATE TABLE IF NOT EXISTS expenses (
    id TEXT PRIMARY KEY,
    expense_no TEXT NOT NULL UNIQUE,
    branch_id TEXT NOT NULL REFERENCES branches(id) ON DELETE RESTRICT,
    category_id TEXT NOT NULL REFERENCES expense_categories(id) ON DELETE RESTRICT,
    cash_session_id TEXT REFERENCES cash_sessions(id) ON DELETE RESTRICT,
    payment_method TEXT NOT NULL CHECK (payment_method IN ('CASH', 'BANK', 'CARD', 'OTHER')),
    amount_minor INTEGER NOT NULL CHECK (amount_minor > 0),
    expense_date TEXT NOT NULL,
    vendor_name TEXT,
    reference_no TEXT,
    notes TEXT,
    created_by TEXT NOT NULL REFERENCES users(id) ON DELETE RESTRICT,
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS customer_ledger (
    id TEXT PRIMARY KEY,
    customer_id TEXT NOT NULL REFERENCES customers(id) ON DELETE RESTRICT,
    entry_date TEXT NOT NULL,
    entry_type TEXT NOT NULL CHECK (entry_type IN ('SALE_CREDIT', 'PAYMENT', 'RETURN_CREDIT', 'ADJUSTMENT')),
    debit_minor INTEGER NOT NULL DEFAULT 0 CHECK (debit_minor >= 0),
    credit_minor INTEGER NOT NULL DEFAULT 0 CHECK (credit_minor >= 0),
    balance_after_minor INTEGER NOT NULL,
    reference_type TEXT NOT NULL,
    reference_id TEXT NOT NULL,
    notes TEXT,
    created_by TEXT NOT NULL REFERENCES users(id) ON DELETE RESTRICT,
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS supplier_ledger (
    id TEXT PRIMARY KEY,
    supplier_id TEXT NOT NULL REFERENCES suppliers(id) ON DELETE RESTRICT,
    entry_date TEXT NOT NULL,
    entry_type TEXT NOT NULL CHECK (entry_type IN ('PURCHASE_INVOICE', 'PAYMENT', 'PURCHASE_RETURN', 'ADJUSTMENT')),
    debit_minor INTEGER NOT NULL DEFAULT 0 CHECK (debit_minor >= 0),
    credit_minor INTEGER NOT NULL DEFAULT 0 CHECK (credit_minor >= 0),
    balance_after_minor INTEGER NOT NULL,
    reference_type TEXT NOT NULL,
    reference_id TEXT NOT NULL,
    notes TEXT,
    created_by TEXT NOT NULL REFERENCES users(id) ON DELETE RESTRICT,
    created_at TEXT NOT NULL
);

-- ---------------------------------------------------------------------------
-- 6. System, Settings, Notifications, Audit Logs & Backups
-- ---------------------------------------------------------------------------

CREATE TABLE IF NOT EXISTS pharmacy_settings (
    id TEXT PRIMARY KEY,
    pharmacy_id TEXT NOT NULL REFERENCES pharmacies(id) ON DELETE CASCADE,
    currency_code TEXT NOT NULL DEFAULT 'PKR',
    currency_symbol TEXT NOT NULL DEFAULT 'Rs.',
    currency_minor_unit INTEGER NOT NULL DEFAULT 100,
    timezone TEXT NOT NULL DEFAULT 'Asia/Karachi',
    expiry_warning_days INTEGER NOT NULL DEFAULT 90,
    allow_negative_stock INTEGER NOT NULL DEFAULT 0,
    allow_restock_on_return INTEGER NOT NULL DEFAULT 1,
    receipt_format TEXT NOT NULL DEFAULT '80mm' CHECK (receipt_format IN ('58mm', '80mm', 'A4')),
    receipt_footer TEXT NOT NULL DEFAULT 'Thank you for choosing our pharmacy.',
    printer_name TEXT,
    auto_print_receipt INTEGER NOT NULL DEFAULT 0,
    inactivity_lock_minutes INTEGER NOT NULL DEFAULT 15,
    invoice_prefix TEXT NOT NULL DEFAULT 'INV',
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS notifications (
    id TEXT PRIMARY KEY,
    category TEXT NOT NULL CHECK (category IN ('LOW_STOCK', 'NEAR_EXPIRY', 'EXPIRED', 'SYSTEM')),
    severity TEXT NOT NULL CHECK (severity IN ('INFO', 'WARN', 'CRITICAL')),
    title TEXT NOT NULL,
    message TEXT NOT NULL,
    reference_type TEXT,
    reference_id TEXT,
    is_read INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS audit_logs (
    id TEXT PRIMARY KEY,
    user_id TEXT REFERENCES users(id) ON DELETE SET NULL,
    username TEXT NOT NULL,
    action TEXT NOT NULL,
    module TEXT NOT NULL,
    record_type TEXT,
    record_id TEXT,
    summary TEXT NOT NULL,
    details_json TEXT,
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS backups (
    id TEXT PRIMARY KEY,
    file_path TEXT NOT NULL,
    file_name TEXT NOT NULL,
    size_bytes INTEGER NOT NULL,
    sha256_checksum TEXT NOT NULL,
    trigger_type TEXT NOT NULL CHECK (trigger_type IN ('MANUAL', 'SCHEDULED', 'PRE_RESTORE')),
    integrity_status TEXT NOT NULL CHECK (integrity_status IN ('VERIFIED', 'FAILED')),
    created_by TEXT REFERENCES users(id) ON DELETE SET NULL,
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS app_settings (
    key TEXT PRIMARY KEY,
    value_json TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

-- ---------------------------------------------------------------------------
-- 7. Indexes
-- ---------------------------------------------------------------------------

CREATE INDEX IF NOT EXISTS idx_medicines_name ON medicines(name);
CREATE INDEX IF NOT EXISTS idx_medicines_brand ON medicines(brand_name);
CREATE INDEX IF NOT EXISTS idx_medicines_barcode ON medicines(barcode);
CREATE INDEX IF NOT EXISTS idx_medicine_barcodes_code ON medicine_barcodes(barcode);
CREATE INDEX IF NOT EXISTS idx_batches_medicine_expiry ON medicine_batches(medicine_id, expiry_date, status);
CREATE INDEX IF NOT EXISTS idx_batches_number ON medicine_batches(batch_number);
CREATE INDEX IF NOT EXISTS idx_batches_expiry_status ON medicine_batches(expiry_date, status);
CREATE INDEX IF NOT EXISTS idx_stock_movements_med_date ON stock_movements(medicine_id, created_at);
CREATE INDEX IF NOT EXISTS idx_sales_date_status ON sales(sale_date, status);
CREATE INDEX IF NOT EXISTS idx_sales_customer ON sales(customer_id, sale_date);
CREATE INDEX IF NOT EXISTS idx_sale_items_sale ON sale_items(sale_id);
CREATE INDEX IF NOT EXISTS idx_sale_items_batch ON sale_items(batch_id);
CREATE INDEX IF NOT EXISTS idx_customer_ledger_cust_date ON customer_ledger(customer_id, entry_date);
CREATE INDEX IF NOT EXISTS idx_supplier_ledger_supp_date ON supplier_ledger(supplier_id, entry_date);
CREATE INDEX IF NOT EXISTS idx_audit_logs_created ON audit_logs(created_at);

-- ---------------------------------------------------------------------------
-- 8. Immutability Triggers
-- ---------------------------------------------------------------------------

CREATE TRIGGER IF NOT EXISTS trg_audit_logs_no_update
BEFORE UPDATE ON audit_logs
BEGIN
    SELECT RAISE(ABORT, 'audit_logs are immutable');
END;

CREATE TRIGGER IF NOT EXISTS trg_audit_logs_no_delete
BEFORE DELETE ON audit_logs
BEGIN
    SELECT RAISE(ABORT, 'audit_logs cannot be deleted');
END;

CREATE TRIGGER IF NOT EXISTS trg_financial_txns_no_update
BEFORE UPDATE ON financial_transactions
BEGIN
    SELECT RAISE(ABORT, 'financial_transactions are immutable; create a reversal entry');
END;

CREATE TRIGGER IF NOT EXISTS trg_financial_txns_no_delete
BEFORE DELETE ON financial_transactions
BEGIN
    SELECT RAISE(ABORT, 'financial_transactions cannot be deleted');
END;

CREATE TRIGGER IF NOT EXISTS trg_stock_movements_no_update
BEFORE UPDATE ON stock_movements
BEGIN
    SELECT RAISE(ABORT, 'stock_movements are immutable');
END;

CREATE TRIGGER IF NOT EXISTS trg_stock_movements_no_delete
BEFORE DELETE ON stock_movements
BEGIN
    SELECT RAISE(ABORT, 'stock_movements cannot be deleted');
END;

-- ---------------------------------------------------------------------------
-- 9. System Seed Data (Idempotent)
-- ---------------------------------------------------------------------------

INSERT OR IGNORE INTO roles (id, code, name, description, is_system) VALUES
    ('role-owner', 'OWNER', 'Owner / Administrator', 'Full system administration and financial control', 1),
    ('role-pharmacist', 'PHARMACIST', 'Pharmacist', 'Dispensing, prescriptions, POS, inventory and expiry oversight', 1),
    ('role-manager', 'MANAGER', 'Manager', 'Store operations, purchasing, reports, and staff supervision', 1),
    ('role-cashier', 'CASHIER', 'Cashier', 'POS sales, customer receipts, and shift cash register', 1),
    ('role-inventory', 'INVENTORY', 'Inventory Staff', 'Medicine catalog, batches, receiving, and stock adjustments', 1);

INSERT OR IGNORE INTO permissions (id, code, module, description) VALUES
    ('perm-dash-view', 'dashboard.view', 'dashboard', 'View dashboard overview'),
    ('perm-pos-sale', 'pos.sale.create', 'pos', 'Create POS sales and process payments'),
    ('perm-pos-discount', 'pos.discount.apply', 'pos', 'Apply invoice or line discounts'),
    ('perm-pos-credit', 'pos.credit.authorize', 'pos', 'Authorize credit sales to customers'),
    ('perm-pos-return', 'pos.return.create', 'pos', 'Process customer sales returns and refunds'),
    ('perm-med-view', 'medicine.view', 'medicines', 'View medicine catalog'),
    ('perm-med-edit', 'medicine.manage', 'medicines', 'Create, edit, import, and archive medicines'),
    ('perm-inv-view', 'inventory.view', 'inventory', 'View batch inventory and stock movements'),
    ('perm-inv-adjust', 'inventory.adjust', 'inventory', 'Adjust stock quantities and quarantine/write-off expired batches'),
    ('perm-pur-view', 'purchase.view', 'purchases', 'View suppliers and purchase records'),
    ('perm-pur-manage', 'purchase.manage', 'purchases', 'Create POs, receive goods, edit purchase prices, and supplier payments'),
    ('perm-cust-manage', 'customer.manage', 'customers', 'Manage customers, credit limits, and ledger payments'),
    ('perm-rx-manage', 'prescription.manage', 'prescriptions', 'Record prescriptions and dispense controlled medicines'),
    ('perm-acct-view', 'accounting.view', 'accounting', 'View cashbook, expenses, and profit/loss'),
    ('perm-acct-manage', 'accounting.manage', 'accounting', 'Record expenses and reconcile cash sessions'),
    ('perm-rep-view', 'reports.view', 'reports', 'View and export operational and financial reports'),
    ('perm-users-manage', 'users.manage', 'employees', 'Create users, assign roles, and manage permissions'),
    ('perm-settings-manage', 'settings.manage', 'settings', 'Modify pharmacy, tax, printer, and system settings'),
    ('perm-backup-manage', 'backup.manage', 'settings', 'Create and verify local backups'),
    ('perm-backup-restore', 'backup.restore', 'settings', 'Restore database from local backup'),
    ('perm-audit-view', 'audit.view', 'audit', 'View immutable system audit logs');

-- Owner gets all permissions
INSERT OR IGNORE INTO role_permissions (role_id, permission_id)
SELECT 'role-owner', id FROM permissions;

-- Pharmacist permissions
INSERT OR IGNORE INTO role_permissions (role_id, permission_id) VALUES
    ('role-pharmacist', 'perm-dash-view'),
    ('role-pharmacist', 'perm-pos-sale'),
    ('role-pharmacist', 'perm-pos-discount'),
    ('role-pharmacist', 'perm-pos-return'),
    ('role-pharmacist', 'perm-med-view'),
    ('role-pharmacist', 'perm-med-edit'),
    ('role-pharmacist', 'perm-inv-view'),
    ('role-pharmacist', 'perm-inv-adjust'),
    ('role-pharmacist', 'perm-pur-view'),
    ('role-pharmacist', 'perm-cust-manage'),
    ('role-pharmacist', 'perm-rx-manage'),
    ('role-pharmacist', 'perm-rep-view');

-- Manager permissions
INSERT OR IGNORE INTO role_permissions (role_id, permission_id) VALUES
    ('role-manager', 'perm-dash-view'),
    ('role-manager', 'perm-pos-sale'),
    ('role-manager', 'perm-pos-discount'),
    ('role-manager', 'perm-pos-credit'),
    ('role-manager', 'perm-pos-return'),
    ('role-manager', 'perm-med-view'),
    ('role-manager', 'perm-med-edit'),
    ('role-manager', 'perm-inv-view'),
    ('role-manager', 'perm-inv-adjust'),
    ('role-manager', 'perm-pur-view'),
    ('role-manager', 'perm-pur-manage'),
    ('role-manager', 'perm-cust-manage'),
    ('role-manager', 'perm-rx-manage'),
    ('role-manager', 'perm-acct-view'),
    ('role-manager', 'perm-acct-manage'),
    ('role-manager', 'perm-rep-view'),
    ('role-manager', 'perm-backup-manage'),
    ('role-manager', 'perm-audit-view');

-- Cashier permissions (cannot edit purchase prices, settings, users, or restore)
INSERT OR IGNORE INTO role_permissions (role_id, permission_id) VALUES
    ('role-cashier', 'perm-dash-view'),
    ('role-cashier', 'perm-pos-sale'),
    ('role-cashier', 'perm-med-view'),
    ('role-cashier', 'perm-inv-view'),
    ('role-cashier', 'perm-cust-manage'),
    ('role-cashier', 'perm-acct-manage');

-- Inventory Staff permissions (cannot access financial settings or POS billing)
INSERT OR IGNORE INTO role_permissions (role_id, permission_id) VALUES
    ('role-inventory', 'perm-dash-view'),
    ('role-inventory', 'perm-med-view'),
    ('role-inventory', 'perm-med-edit'),
    ('role-inventory', 'perm-inv-view'),
    ('role-inventory', 'perm-inv-adjust'),
    ('role-inventory', 'perm-pur-view'),
    ('role-inventory', 'perm-pur-manage');

-- Default Chart of Accounts
INSERT OR IGNORE INTO accounts (id, code, name, account_type, is_system, is_active) VALUES
    ('acct-cash', '1010', 'Cash on Hand', 'ASSET', 1, 1),
    ('acct-bank', '1020', 'Bank Account', 'ASSET', 1, 1),
    ('acct-ar', '1100', 'Accounts Receivable (Customers)', 'ASSET', 1, 1),
    ('acct-inv', '1200', 'Medicine Inventory', 'ASSET', 1, 1),
    ('acct-ap', '2010', 'Accounts Payable (Suppliers)', 'LIABILITY', 1, 1),
    ('acct-tax-pay', '2100', 'Sales Tax Payable', 'LIABILITY', 1, 1),
    ('acct-sales', '4010', 'Pharmacy Sales Revenue', 'REVENUE', 1, 1),
    ('acct-sales-ret', '4020', 'Sales Returns & Allowances', 'REVENUE', 1, 1),
    ('acct-cogs', '5010', 'Cost of Goods Sold', 'EXPENSE', 1, 1),
    ('acct-opex', '6010', 'Operating Expenses', 'EXPENSE', 1, 1);

-- Default Tax Rates (integer basis points)
INSERT OR IGNORE INTO tax_rates (id, name, rate_bps, is_default, is_active) VALUES
    ('tax-exempt', 'Tax Exempt (0%)', 0, 1, 1),
    ('tax-gst-18', 'Standard GST (18%)', 1800, 0, 1);

-- Default Medicine Units
INSERT OR IGNORE INTO medicine_units (id, name, abbreviation, conversion_factor) VALUES
    ('unit-tablet', 'Tablet', 'Tab', 1),
    ('unit-capsule', 'Capsule', 'Cap', 1),
    ('unit-bottle', 'Bottle', 'Btl', 1),
    ('unit-vial', 'Vial', 'Vial', 1),
    ('unit-sachet', 'Sachet', 'Sach', 1),
    ('unit-tube', 'Tube', 'Tube', 1),
    ('unit-pack', 'Pack', 'Pack', 1);

-- Default Medicine Categories
INSERT OR IGNORE INTO medicine_categories (id, name, description, is_active) VALUES
    ('cat-tablets', 'Tablets & Capsules', 'Oral solid dosage forms', 1),
    ('cat-syrups', 'Syrups & Suspensions', 'Oral liquid formulations', 1),
    ('cat-injections', 'Injections & IV', 'Parenteral formulations', 1),
    ('cat-topical', 'Ointments & Creams', 'Dermatological preparations', 1),
    ('cat-drops', 'Eye / Ear / Nasal Drops', 'Sterile drops and sprays', 1),
    ('cat-otc', 'OTC & Wellness', 'Over-the-counter health & surgical supplies', 1);

-- Default Expense Categories
INSERT OR IGNORE INTO expense_categories (id, name, description, is_active) VALUES
    ('exp-rent', 'Rent', 'Pharmacy premises rent', 1),
    ('exp-utilities', 'Electricity & Utilities', 'Power, water, internet, generator fuel', 1),
    ('exp-salaries', 'Staff Salaries', 'Employee payroll and allowances', 1),
    ('exp-packaging', 'Packaging & Supplies', 'Bags, thermal paper rolls, labels', 1),
    ('exp-maintenance', 'Maintenance & Repairs', 'Equipment and store upkeep', 1);

-- Default Walk-In Customer
INSERT OR IGNORE INTO customers (
    id, code, name, phone, address, cnic_or_id, credit_limit_minor,
    opening_balance_minor, is_walk_in, is_active, created_at, updated_at
) VALUES (
    'cust-walk-in', 'CUST-WALKIN', 'Walk-in Customer', NULL, NULL, NULL, 0,
    0, 1, 1, '2026-01-01T00:00:00.000Z', '2026-01-01T00:00:00.000Z'
);
