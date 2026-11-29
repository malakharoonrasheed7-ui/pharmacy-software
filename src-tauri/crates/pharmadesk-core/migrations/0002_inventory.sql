-- PharmaDesk Phase 3 Inventory & Catalog Migration (0002_inventory.sql)
-- Documents & applies schema refinements without altering applied 0001_init.sql.

-- 1. Extend taxonomy tables for complete CRUD + deactivation
ALTER TABLE manufacturers ADD COLUMN address TEXT;
ALTER TABLE generic_medicines ADD COLUMN description TEXT;
ALTER TABLE generic_medicines ADD COLUMN is_active INTEGER NOT NULL DEFAULT 1;
ALTER TABLE medicine_units ADD COLUMN is_active INTEGER NOT NULL DEFAULT 1;

-- 2. Upgrade medicine_batches to support WRITTEN_OFF status and quarantine/write-off metadata
CREATE TABLE medicine_batches_new (
    id TEXT PRIMARY KEY,
    medicine_id TEXT NOT NULL REFERENCES medicines(id) ON DELETE RESTRICT,
    batch_number TEXT NOT NULL,
    manufacturing_date TEXT,
    expiry_date TEXT NOT NULL,
    purchase_cost_minor INTEGER NOT NULL CHECK (purchase_cost_minor >= 0),
    selling_price_minor INTEGER NOT NULL CHECK (selling_price_minor >= 0),
    supplier_id TEXT REFERENCES suppliers(id) ON DELETE SET NULL,
    goods_receipt_item_id TEXT,
    status TEXT NOT NULL DEFAULT 'ACTIVE' CHECK (
        status IN ('ACTIVE', 'QUARANTINED', 'EXPIRED', 'WRITTEN_OFF', 'DEPLETED')
    ),
    quarantine_reason TEXT,
    quarantined_at TEXT,
    quarantined_by TEXT REFERENCES users(id) ON DELETE RESTRICT,
    written_off_reason TEXT,
    written_off_at TEXT,
    written_off_by TEXT REFERENCES users(id) ON DELETE RESTRICT,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    UNIQUE (medicine_id, batch_number, expiry_date)
);

INSERT INTO medicine_batches_new (
    id, medicine_id, batch_number, manufacturing_date, expiry_date,
    purchase_cost_minor, selling_price_minor, supplier_id, goods_receipt_item_id,
    status, created_at, updated_at
)
SELECT
    id, medicine_id, batch_number, manufacturing_date, expiry_date,
    purchase_cost_minor, selling_price_minor, supplier_id, goods_receipt_item_id,
    status, created_at, created_at
FROM medicine_batches;

DROP TABLE medicine_batches;
ALTER TABLE medicine_batches_new RENAME TO medicine_batches;

CREATE INDEX IF NOT EXISTS idx_batches_medicine_expiry ON medicine_batches(medicine_id, expiry_date, status);
CREATE INDEX IF NOT EXISTS idx_batches_number ON medicine_batches(batch_number);
CREATE INDEX IF NOT EXISTS idx_batches_expiry_status ON medicine_batches(expiry_date, status);

-- 2b. Upgrade batch_inventory to UNIQUE (batch_id, branch_id) so inter-branch transfers
-- can split a physical batch across multiple branches cleanly.
CREATE TABLE batch_inventory_new (
    id TEXT PRIMARY KEY,
    batch_id TEXT NOT NULL REFERENCES medicine_batches(id) ON DELETE RESTRICT,
    branch_id TEXT NOT NULL REFERENCES branches(id) ON DELETE RESTRICT,
    quantity_on_hand INTEGER NOT NULL DEFAULT 0,
    reserved_quantity INTEGER NOT NULL DEFAULT 0 CHECK (reserved_quantity >= 0),
    updated_at TEXT NOT NULL,
    UNIQUE (batch_id, branch_id)
);

INSERT INTO batch_inventory_new (
    id, batch_id, branch_id, quantity_on_hand, reserved_quantity, updated_at
)
SELECT id, batch_id, branch_id, quantity_on_hand, reserved_quantity, updated_at
FROM batch_inventory;

DROP TABLE batch_inventory;
ALTER TABLE batch_inventory_new RENAME TO batch_inventory;
CREATE INDEX IF NOT EXISTS idx_batch_inventory_branch ON batch_inventory(branch_id, batch_id);

-- 3. Upgrade stock_movements to include OPENING_STOCK and explicit previous_quantity
DROP TRIGGER IF EXISTS trg_stock_movements_no_update;
DROP TRIGGER IF EXISTS trg_stock_movements_no_delete;

CREATE TABLE stock_movements_new (
    id TEXT PRIMARY KEY,
    branch_id TEXT NOT NULL REFERENCES branches(id) ON DELETE RESTRICT,
    medicine_id TEXT NOT NULL REFERENCES medicines(id) ON DELETE RESTRICT,
    batch_id TEXT NOT NULL REFERENCES medicine_batches(id) ON DELETE RESTRICT,
    movement_type TEXT NOT NULL CHECK (
        movement_type IN (
            'OPENING_STOCK', 'PURCHASE_RECEIPT', 'SALE', 'SALE_RETURN', 'PURCHASE_RETURN',
            'ADJUSTMENT_IN', 'ADJUSTMENT_OUT', 'TRANSFER_IN', 'TRANSFER_OUT',
            'EXPIRED_WRITEOFF'
        )
    ),
    quantity_delta INTEGER NOT NULL CHECK (quantity_delta != 0),
    previous_quantity INTEGER NOT NULL DEFAULT 0,
    balance_after INTEGER NOT NULL,
    unit_cost_minor INTEGER NOT NULL DEFAULT 0,
    reference_type TEXT NOT NULL,
    reference_id TEXT NOT NULL,
    reason TEXT NOT NULL,
    created_by TEXT NOT NULL REFERENCES users(id) ON DELETE RESTRICT,
    created_at TEXT NOT NULL
);

INSERT INTO stock_movements_new (
    id, branch_id, medicine_id, batch_id, movement_type,
    quantity_delta, previous_quantity, balance_after, unit_cost_minor,
    reference_type, reference_id, reason, created_by, created_at
)
SELECT
    id, branch_id, medicine_id, batch_id, movement_type,
    quantity_delta, balance_after - quantity_delta, balance_after, unit_cost_minor,
    reference_type, reference_id, reason, created_by, created_at
FROM stock_movements;

DROP TABLE stock_movements;
ALTER TABLE stock_movements_new RENAME TO stock_movements;

CREATE INDEX IF NOT EXISTS idx_stock_movements_med_date ON stock_movements(medicine_id, created_at);
CREATE INDEX IF NOT EXISTS idx_stock_movements_batch_date ON stock_movements(batch_id, created_at);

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

-- 4. Upgrade stock_transfers for Draft -> Approved -> In Transit -> Received / Cancelled lifecycle
CREATE TABLE stock_transfers_new (
    id TEXT PRIMARY KEY,
    transfer_no TEXT NOT NULL UNIQUE,
    from_branch_id TEXT NOT NULL REFERENCES branches(id) ON DELETE RESTRICT,
    to_branch_id TEXT NOT NULL REFERENCES branches(id) ON DELETE RESTRICT,
    status TEXT NOT NULL DEFAULT 'DRAFT' CHECK (
        status IN ('DRAFT', 'APPROVED', 'IN_TRANSIT', 'RECEIVED', 'CANCELLED')
    ),
    notes TEXT,
    created_by TEXT NOT NULL REFERENCES users(id) ON DELETE RESTRICT,
    approved_by TEXT REFERENCES users(id) ON DELETE RESTRICT,
    approved_at TEXT,
    dispatched_at TEXT,
    received_by TEXT REFERENCES users(id) ON DELETE RESTRICT,
    received_at TEXT,
    cancelled_by TEXT REFERENCES users(id) ON DELETE RESTRICT,
    cancelled_at TEXT,
    created_at TEXT NOT NULL
);

INSERT INTO stock_transfers_new (
    id, transfer_no, from_branch_id, to_branch_id, status, notes, created_by, created_at
)
SELECT
    id,
    transfer_no,
    from_branch_id,
    to_branch_id,
    CASE WHEN status = 'COMPLETED' THEN 'RECEIVED' ELSE status END,
    notes,
    created_by,
    created_at
FROM stock_transfers;

DROP TABLE stock_transfers;
ALTER TABLE stock_transfers_new RENAME TO stock_transfers;

-- 5. Catalog & inventory filter indexes
CREATE INDEX IF NOT EXISTS idx_medicines_generic ON medicines(generic_id);
CREATE INDEX IF NOT EXISTS idx_medicines_manufacturer ON medicines(manufacturer_id);
CREATE INDEX IF NOT EXISTS idx_medicines_category ON medicines(category_id);
CREATE INDEX IF NOT EXISTS idx_medicines_active ON medicines(is_active, name);
CREATE INDEX IF NOT EXISTS idx_stock_adjustments_med_date ON stock_adjustments(medicine_id, created_at);
CREATE INDEX IF NOT EXISTS idx_stock_transfers_status ON stock_transfers(status, created_at);

-- 6. Phase 3 Granular Permissions (preserving Phase 2 permissions without duplication)
INSERT OR IGNORE INTO permissions (id, code, module, description) VALUES
    ('perm-med-import', 'medicine.import', 'medicines', 'Import medicines from CSV files'),
    ('perm-med-export', 'medicine.export', 'medicines', 'Export medicine catalog to CSV'),
    ('perm-inv-transfer', 'inventory.transfer', 'inventory', 'Create and manage inter-branch stock transfers'),
    ('perm-exp-quarantine', 'inventory.expiry.quarantine', 'expiry', 'Quarantine or restore near-expiry/expired batches'),
    ('perm-exp-writeoff', 'inventory.expiry.writeoff', 'expiry', 'Write off expired or damaged inventory batches');

INSERT OR IGNORE INTO role_permissions (role_id, permission_id)
SELECT 'role-owner', id FROM permissions WHERE id IN (
    'perm-med-import', 'perm-med-export', 'perm-inv-transfer', 'perm-exp-quarantine', 'perm-exp-writeoff'
);

INSERT OR IGNORE INTO role_permissions (role_id, permission_id) VALUES
    ('role-manager', 'perm-med-import'),
    ('role-manager', 'perm-med-export'),
    ('role-manager', 'perm-inv-transfer'),
    ('role-manager', 'perm-exp-quarantine'),
    ('role-manager', 'perm-exp-writeoff'),
    ('role-pharmacist', 'perm-med-export'),
    ('role-pharmacist', 'perm-exp-quarantine'),
    ('role-pharmacist', 'perm-exp-writeoff'),
    ('role-inventory', 'perm-med-import'),
    ('role-inventory', 'perm-med-export'),
    ('role-inventory', 'perm-inv-transfer'),
    ('role-inventory', 'perm-exp-quarantine');
