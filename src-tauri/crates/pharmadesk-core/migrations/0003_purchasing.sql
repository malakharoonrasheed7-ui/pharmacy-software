-- PharmaDesk Phase 4 Suppliers & Purchasing Migration (0003_purchasing.sql)
-- Adds supplier profile fields, immutable supplier ledger, PO/GRN/Invoice/Payment/Return refinements,
-- duplicate prevention indexes, and granular Phase 4 RBAC permissions.

-- 1. Extend suppliers table
ALTER TABLE suppliers ADD COLUMN contact_person TEXT;
ALTER TABLE suppliers ADD COLUMN city TEXT;
ALTER TABLE suppliers ADD COLUMN notes TEXT;

-- 2. Extend purchase_orders & purchase_order_items
ALTER TABLE purchase_orders ADD COLUMN ordered_at TEXT;
ALTER TABLE purchase_orders ADD COLUMN cancelled_by TEXT REFERENCES users(id) ON DELETE RESTRICT;
ALTER TABLE purchase_orders ADD COLUMN cancelled_at TEXT;
ALTER TABLE purchase_orders ADD COLUMN updated_at TEXT;

ALTER TABLE purchase_order_items ADD COLUMN unit_id TEXT REFERENCES medicine_units(id) ON DELETE SET NULL;
ALTER TABLE purchase_order_items ADD COLUMN tax_rate_bps INTEGER NOT NULL DEFAULT 0;

-- 3. Extend goods_receipts & goods_receipt_items
ALTER TABLE goods_receipts ADD COLUMN idempotency_key TEXT;
ALTER TABLE goods_receipt_items ADD COLUMN po_item_id TEXT REFERENCES purchase_order_items(id) ON DELETE SET NULL;

CREATE UNIQUE INDEX IF NOT EXISTS idx_grn_idempotency ON goods_receipts(idempotency_key) WHERE idempotency_key IS NOT NULL;
CREATE UNIQUE INDEX IF NOT EXISTS idx_grn_supplier_invoice ON goods_receipts(supplier_id, lower(supplier_invoice_no))
    WHERE supplier_invoice_no IS NOT NULL;

-- 4. Upgrade purchase_invoices to include OVERDUE/CANCELLED, po_id, subtotal/discount/tax, and prevent duplicate GRN liability
CREATE TABLE purchase_invoices_new (
    id TEXT PRIMARY KEY,
    invoice_number TEXT NOT NULL UNIQUE,
    grn_id TEXT REFERENCES goods_receipts(id) ON DELETE RESTRICT,
    po_id TEXT REFERENCES purchase_orders(id) ON DELETE SET NULL,
    supplier_id TEXT NOT NULL REFERENCES suppliers(id) ON DELETE RESTRICT,
    supplier_invoice_no TEXT,
    invoice_date TEXT NOT NULL,
    due_date TEXT,
    subtotal_minor INTEGER NOT NULL DEFAULT 0,
    discount_minor INTEGER NOT NULL DEFAULT 0,
    tax_minor INTEGER NOT NULL DEFAULT 0,
    total_minor INTEGER NOT NULL DEFAULT 0,
    paid_minor INTEGER NOT NULL DEFAULT 0,
    balance_due_minor INTEGER NOT NULL DEFAULT 0,
    status TEXT NOT NULL DEFAULT 'UNPAID' CHECK (status IN ('UNPAID', 'PARTIAL', 'PAID', 'OVERDUE', 'CANCELLED')),
    notes TEXT,
    created_by TEXT REFERENCES users(id) ON DELETE RESTRICT,
    cancelled_by TEXT REFERENCES users(id) ON DELETE RESTRICT,
    cancelled_at TEXT,
    created_at TEXT NOT NULL
);

INSERT INTO purchase_invoices_new (
    id, invoice_number, grn_id, supplier_id, supplier_invoice_no, invoice_date, due_date,
    subtotal_minor, total_minor, paid_minor, balance_due_minor, status, created_at
)
SELECT
    id, invoice_number, grn_id, supplier_id, supplier_invoice_no, invoice_date, due_date,
    total_minor, total_minor, paid_minor, balance_due_minor, status, created_at
FROM purchase_invoices;

DROP TABLE purchase_invoices;
ALTER TABLE purchase_invoices_new RENAME TO purchase_invoices;

CREATE UNIQUE INDEX IF NOT EXISTS idx_purchase_invoices_active_grn
    ON purchase_invoices(grn_id) WHERE grn_id IS NOT NULL AND status != 'CANCELLED';
CREATE UNIQUE INDEX IF NOT EXISTS idx_purchase_invoices_supplier_ref
    ON purchase_invoices(supplier_id, lower(supplier_invoice_no))
    WHERE supplier_invoice_no IS NOT NULL AND status != 'CANCELLED';
CREATE INDEX IF NOT EXISTS idx_purchase_invoices_supplier_status
    ON purchase_invoices(supplier_id, status, invoice_date);

-- 5. Upgrade supplier_payments for idempotency, advances, and payment reversals
CREATE TABLE supplier_payments_new (
    id TEXT PRIMARY KEY,
    payment_no TEXT NOT NULL UNIQUE,
    idempotency_key TEXT UNIQUE,
    supplier_id TEXT NOT NULL REFERENCES suppliers(id) ON DELETE RESTRICT,
    purchase_invoice_id TEXT REFERENCES purchase_invoices(id) ON DELETE SET NULL,
    payment_date TEXT NOT NULL,
    payment_method TEXT NOT NULL CHECK (payment_method IN ('CASH', 'BANK', 'CARD', 'CHEQUE', 'OTHER')),
    amount_minor INTEGER NOT NULL CHECK (amount_minor > 0),
    is_advance INTEGER NOT NULL DEFAULT 0,
    reference_no TEXT,
    notes TEXT,
    status TEXT NOT NULL DEFAULT 'POSTED' CHECK (status IN ('POSTED', 'REVERSED')),
    reversal_of_id TEXT REFERENCES supplier_payments_new(id) ON DELETE RESTRICT,
    reversed_by TEXT REFERENCES users(id) ON DELETE RESTRICT,
    reversed_at TEXT,
    reversal_reason TEXT,
    created_by TEXT NOT NULL REFERENCES users(id) ON DELETE RESTRICT,
    created_at TEXT NOT NULL
);

INSERT INTO supplier_payments_new (
    id, payment_no, supplier_id, purchase_invoice_id, payment_date, payment_method,
    amount_minor, reference_no, notes, status, created_by, created_at
)
SELECT
    id, payment_no, supplier_id, purchase_invoice_id, payment_date, payment_method,
    amount_minor, reference_no, notes, 'POSTED', created_by, created_at
FROM supplier_payments;

DROP TABLE supplier_payments;
ALTER TABLE supplier_payments_new RENAME TO supplier_payments;

CREATE INDEX IF NOT EXISTS idx_supplier_payments_supplier_date
    ON supplier_payments(supplier_id, payment_date);
CREATE INDEX IF NOT EXISTS idx_supplier_payments_invoice
    ON supplier_payments(purchase_invoice_id);

-- 6. Upgrade purchase_returns & purchase_return_items
ALTER TABLE purchase_returns ADD COLUMN purchase_invoice_id TEXT REFERENCES purchase_invoices(id) ON DELETE SET NULL;
ALTER TABLE purchase_returns ADD COLUMN reason_code TEXT;
ALTER TABLE purchase_returns ADD COLUMN supplier_credit_ref TEXT;
ALTER TABLE purchase_returns ADD COLUMN notes TEXT;
ALTER TABLE purchase_returns ADD COLUMN idempotency_key TEXT;
ALTER TABLE purchase_returns ADD COLUMN status TEXT NOT NULL DEFAULT 'POSTED';
ALTER TABLE purchase_returns ADD COLUMN reversed_by TEXT REFERENCES users(id) ON DELETE RESTRICT;
ALTER TABLE purchase_returns ADD COLUMN reversed_at TEXT;
ALTER TABLE purchase_returns ADD COLUMN reversal_reason TEXT;

CREATE UNIQUE INDEX IF NOT EXISTS idx_purchase_returns_idempotency
    ON purchase_returns(idempotency_key) WHERE idempotency_key IS NOT NULL;

ALTER TABLE purchase_return_items ADD COLUMN goods_receipt_item_id TEXT REFERENCES goods_receipt_items(id) ON DELETE SET NULL;
ALTER TABLE purchase_return_items ADD COLUMN physical_stock_deducted INTEGER NOT NULL DEFAULT 1;

-- 7. Upgrade supplier_ledger with full entry_types & immutability triggers
CREATE TABLE supplier_ledger_new (
    id TEXT PRIMARY KEY,
    supplier_id TEXT NOT NULL REFERENCES suppliers(id) ON DELETE RESTRICT,
    entry_date TEXT NOT NULL,
    entry_type TEXT NOT NULL CHECK (
        entry_type IN (
            'OPENING_BALANCE',
            'PURCHASE_INVOICE',
            'PAYMENT',
            'PAYMENT_REVERSAL',
            'PURCHASE_RETURN',
            'DEBIT_ADJUSTMENT',
            'CREDIT_ADJUSTMENT',
            'ADJUSTMENT'
        )
    ),
    debit_minor INTEGER NOT NULL DEFAULT 0 CHECK (debit_minor >= 0),
    credit_minor INTEGER NOT NULL DEFAULT 0 CHECK (credit_minor >= 0),
    balance_after_minor INTEGER NOT NULL,
    reference_type TEXT NOT NULL,
    reference_id TEXT NOT NULL,
    notes TEXT,
    created_by TEXT NOT NULL REFERENCES users(id) ON DELETE RESTRICT,
    created_at TEXT NOT NULL
);

INSERT INTO supplier_ledger_new
SELECT * FROM supplier_ledger;

DROP TABLE supplier_ledger;
ALTER TABLE supplier_ledger_new RENAME TO supplier_ledger;

CREATE INDEX IF NOT EXISTS idx_supplier_ledger_supp_date ON supplier_ledger(supplier_id, entry_date, created_at);

CREATE TRIGGER IF NOT EXISTS trg_supplier_ledger_no_update
BEFORE UPDATE ON supplier_ledger
BEGIN
    SELECT RAISE(ABORT, 'supplier_ledger entries are immutable; post an adjustment or reversal');
END;

CREATE TRIGGER IF NOT EXISTS trg_supplier_ledger_no_delete
BEFORE DELETE ON supplier_ledger
BEGIN
    SELECT RAISE(ABORT, 'supplier_ledger entries cannot be deleted');
END;

-- 8. Additional indexes for purchase orders & goods receipts
CREATE INDEX IF NOT EXISTS idx_po_supplier_status ON purchase_orders(supplier_id, status, order_date);
CREATE INDEX IF NOT EXISTS idx_grn_supplier_date ON goods_receipts(supplier_id, received_date);

-- 9. Phase 4 Granular Permissions (preserving existing purchase.view / purchase.manage)
INSERT OR IGNORE INTO permissions (id, code, module, description) VALUES
    ('perm-supp-view', 'supplier.view', 'suppliers', 'View suppliers and purchase history'),
    ('perm-supp-manage', 'supplier.manage', 'suppliers', 'Create, edit, and deactivate suppliers'),
    ('perm-supp-ledger', 'supplier.ledger.view', 'suppliers', 'View supplier ledger and reconciliation'),
    ('perm-po-create', 'purchase.create', 'purchases', 'Create draft purchase orders'),
    ('perm-po-update', 'purchase.update', 'purchases', 'Edit or cancel draft/ordered purchase orders'),
    ('perm-po-approve', 'purchase.approve', 'purchases', 'Submit or approve purchase orders'),
    ('perm-po-receive', 'purchase.receive', 'purchases', 'Receive goods into batch inventory'),
    ('perm-pinv-view', 'purchase.invoice.view', 'purchases', 'View purchase invoices'),
    ('perm-spay-create', 'purchase.payment.create', 'purchases', 'Record supplier payments and advances'),
    ('perm-spay-reverse', 'purchase.payment.reverse', 'purchases', 'Reverse posted supplier payments'),
    ('perm-pret-create', 'purchase.return.create', 'purchases', 'Create purchase returns to suppliers');

-- Owner gets all Phase 4 permissions
INSERT OR IGNORE INTO role_permissions (role_id, permission_id)
SELECT 'role-owner', id FROM permissions WHERE id IN (
    'perm-supp-view', 'perm-supp-manage', 'perm-supp-ledger',
    'perm-po-create', 'perm-po-update', 'perm-po-approve', 'perm-po-receive',
    'perm-pinv-view', 'perm-spay-create', 'perm-spay-reverse', 'perm-pret-create'
);

-- Manager gets all Phase 4 permissions
INSERT OR IGNORE INTO role_permissions (role_id, permission_id)
SELECT 'role-manager', id FROM permissions WHERE id IN (
    'perm-supp-view', 'perm-supp-manage', 'perm-supp-ledger',
    'perm-po-create', 'perm-po-update', 'perm-po-approve', 'perm-po-receive',
    'perm-pinv-view', 'perm-spay-create', 'perm-spay-reverse', 'perm-pret-create'
);

-- Inventory Staff: can view suppliers, create/receive goods, and create purchase returns,
-- but CANNOT record/reverse supplier payments or edit supplier financial terms
INSERT OR IGNORE INTO role_permissions (role_id, permission_id) VALUES
    ('role-inventory', 'perm-supp-view'),
    ('role-inventory', 'perm-po-create'),
    ('role-inventory', 'perm-po-receive'),
    ('role-inventory', 'perm-pinv-view'),
    ('role-inventory', 'perm-pret-create');

-- Pharmacist: read-only supplier/invoice visibility
INSERT OR IGNORE INTO role_permissions (role_id, permission_id) VALUES
    ('role-pharmacist', 'perm-supp-view'),
    ('role-pharmacist', 'perm-pinv-view');
