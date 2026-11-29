-- PharmaDesk Phase 5 POS, Billing, Held Sales, Returns & Cash Sessions Migration (0004_pos.sql)

-- 1. Extend sales for invoice-level discount tracking & receipt sequence clarity
ALTER TABLE sales ADD COLUMN invoice_discount_minor INTEGER NOT NULL DEFAULT 0;
ALTER TABLE sales ADD COLUMN customer_name_snapshot TEXT;
ALTER TABLE sales ADD COLUMN cashier_name_snapshot TEXT;

-- 2. Extend sale_items with immutable historical snapshots (medicine, SKU/barcode, batch, expiry, original price)
ALTER TABLE sale_items ADD COLUMN medicine_name_snapshot TEXT NOT NULL DEFAULT '';
ALTER TABLE sale_items ADD COLUMN sku_snapshot TEXT;
ALTER TABLE sale_items ADD COLUMN barcode_snapshot TEXT;
ALTER TABLE sale_items ADD COLUMN batch_number_snapshot TEXT NOT NULL DEFAULT '';
ALTER TABLE sale_items ADD COLUMN expiry_date_snapshot TEXT NOT NULL DEFAULT '';
ALTER TABLE sale_items ADD COLUMN original_unit_price_minor INTEGER NOT NULL DEFAULT 0;

-- 3. Extend sale_payments for reversal tracking
ALTER TABLE sale_payments ADD COLUMN status TEXT NOT NULL DEFAULT 'POSTED';
ALTER TABLE sale_payments ADD COLUMN reversal_of_id TEXT REFERENCES sale_payments(id) ON DELETE RESTRICT;

-- 4. Dedicated held_sales table (never deducts stock or posts financial/invoice records)
CREATE TABLE IF NOT EXISTS held_sales (
    id TEXT PRIMARY KEY,
    hold_number TEXT NOT NULL UNIQUE,
    hold_reference TEXT NOT NULL,
    branch_id TEXT NOT NULL REFERENCES branches(id) ON DELETE RESTRICT,
    customer_id TEXT REFERENCES customers(id) ON DELETE SET NULL,
    cashier_id TEXT NOT NULL REFERENCES users(id) ON DELETE RESTRICT,
    items_json TEXT NOT NULL,
    invoice_discount_minor INTEGER NOT NULL DEFAULT 0,
    notes TEXT,
    status TEXT NOT NULL DEFAULT 'HELD' CHECK (status IN ('HELD', 'RESUMED', 'CANCELLED')),
    resumed_sale_id TEXT REFERENCES sales(id) ON DELETE SET NULL,
    cancelled_by TEXT REFERENCES users(id) ON DELETE RESTRICT,
    cancelled_at TEXT,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_held_sales_status ON held_sales(branch_id, status, created_at);

-- 5. Extend sales_returns & sales_return_items for idempotency & restock/quarantine policies
ALTER TABLE sales_returns ADD COLUMN idempotency_key TEXT;
ALTER TABLE sales_returns ADD COLUMN reason_code TEXT;
ALTER TABLE sales_returns ADD COLUMN status TEXT NOT NULL DEFAULT 'POSTED';

CREATE UNIQUE INDEX IF NOT EXISTS idx_sales_returns_idempotency
    ON sales_returns(idempotency_key) WHERE idempotency_key IS NOT NULL;
CREATE INDEX IF NOT EXISTS idx_sales_returns_orig_sale
    ON sales_returns(original_sale_id, return_date);

ALTER TABLE sales_return_items ADD COLUMN restock_action TEXT NOT NULL DEFAULT 'RESTOCK';
ALTER TABLE sales_return_items ADD COLUMN medicine_name_snapshot TEXT;
ALTER TABLE sales_return_items ADD COLUMN batch_number_snapshot TEXT;

-- 6. Protect completed sales & customer_ledger against silent deletion or mutation
CREATE TRIGGER IF NOT EXISTS trg_sales_completed_no_delete
BEFORE DELETE ON sales
WHEN OLD.status != 'HELD'
BEGIN
    SELECT RAISE(ABORT, 'Posted sales cannot be deleted');
END;

CREATE TRIGGER IF NOT EXISTS trg_customer_ledger_no_update
BEFORE UPDATE ON customer_ledger
BEGIN
    SELECT RAISE(ABORT, 'customer_ledger entries are immutable; post an adjustment');
END;

CREATE TRIGGER IF NOT EXISTS trg_customer_ledger_no_delete
BEFORE DELETE ON customer_ledger
BEGIN
    SELECT RAISE(ABORT, 'customer_ledger entries cannot be deleted');
END;

-- 7. Useful POS & Sales History indexes
CREATE INDEX IF NOT EXISTS idx_sales_cash_session ON sales(cash_session_id, status);
CREATE INDEX IF NOT EXISTS idx_sales_cashier ON sales(cashier_id, sale_date);
CREATE INDEX IF NOT EXISTS idx_sale_payments_sale ON sale_payments(sale_id, payment_method);
CREATE INDEX IF NOT EXISTS idx_cash_sessions_status ON cash_sessions(register_id, status, opened_at);

-- 8. Phase 5 Granular POS Permissions (preserving existing pos.sale.create, pos.discount.apply, pos.credit.authorize, pos.return.create)
INSERT OR IGNORE INTO permissions (id, code, module, description) VALUES
    ('perm-pos-access', 'pos.access', 'pos', 'Access Point of Sale workspace'),
    ('perm-pos-view', 'pos.sale.view', 'pos', 'View sales history and receipts'),
    ('perm-pos-hold', 'pos.sale.hold', 'pos', 'Hold, resume, and cancel held POS carts'),
    ('perm-pos-refund', 'pos.refund.create', 'pos', 'Issue customer refunds on returned items'),
    ('perm-cs-open', 'pos.cash_session.open', 'pos', 'Open a cash register shift session'),
    ('perm-cs-close', 'pos.cash_session.close', 'pos', 'Close and reconcile a cash register session'),
    ('perm-cs-view', 'pos.cash_session.view', 'pos', 'View cash register sessions and shift history'),
    ('perm-pos-reprint', 'pos.receipt.reprint', 'pos', 'Reprint historical POS receipts');

INSERT OR IGNORE INTO role_permissions (role_id, permission_id)
SELECT 'role-owner', id FROM permissions WHERE id IN (
    'perm-pos-access', 'perm-pos-view', 'perm-pos-hold', 'perm-pos-refund',
    'perm-cs-open', 'perm-cs-close', 'perm-cs-view', 'perm-pos-reprint'
);

INSERT OR IGNORE INTO role_permissions (role_id, permission_id)
SELECT 'role-manager', id FROM permissions WHERE id IN (
    'perm-pos-access', 'perm-pos-view', 'perm-pos-hold', 'perm-pos-refund',
    'perm-cs-open', 'perm-cs-close', 'perm-cs-view', 'perm-pos-reprint'
);

INSERT OR IGNORE INTO role_permissions (role_id, permission_id) VALUES
    ('role-pharmacist', 'perm-pos-access'),
    ('role-pharmacist', 'perm-pos-view'),
    ('role-pharmacist', 'perm-pos-hold'),
    ('role-pharmacist', 'perm-pos-refund'),
    ('role-pharmacist', 'perm-cs-view'),
    ('role-pharmacist', 'perm-pos-reprint');

-- Cashier gets POS access, hold, cash session open/close/view, reprint, but NOT discounts, credit authorization, or refunds
INSERT OR IGNORE INTO role_permissions (role_id, permission_id) VALUES
    ('role-cashier', 'perm-pos-access'),
    ('role-cashier', 'perm-pos-view'),
    ('role-cashier', 'perm-pos-hold'),
    ('role-cashier', 'perm-cs-open'),
    ('role-cashier', 'perm-cs-close'),
    ('role-cashier', 'perm-cs-view'),
    ('role-cashier', 'perm-pos-reprint');
