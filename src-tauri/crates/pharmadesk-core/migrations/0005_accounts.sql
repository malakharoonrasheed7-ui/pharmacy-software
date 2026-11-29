-- PharmaDesk Phase 6: Customers, Prescriptions, AR & Double-Entry Accounting (0005_accounts.sql)

-- ---------------------------------------------------------------------------
-- 1. Extend Customers
-- ---------------------------------------------------------------------------
ALTER TABLE customers ADD COLUMN email TEXT;
ALTER TABLE customers ADD COLUMN customer_type TEXT NOT NULL DEFAULT 'REGULAR';
ALTER TABLE customers ADD COLUMN notes TEXT;

CREATE INDEX IF NOT EXISTS idx_customers_name ON customers(name);
CREATE INDEX IF NOT EXISTS idx_customers_phone ON customers(phone);
CREATE INDEX IF NOT EXISTS idx_customers_active ON customers(is_active, is_walk_in);

-- ---------------------------------------------------------------------------
-- 2. Extend Customer Ledger & Customer Payments (AR Collection + Allocation)
-- ---------------------------------------------------------------------------
-- Note: 0001_init.sql has CHECK(entry_type IN ('SALE_CREDIT','PAYMENT','RETURN_CREDIT','ADJUSTMENT'))
-- Preserve existing customer_ledger columns and add richer audit/reversal metadata.
ALTER TABLE customer_ledger ADD COLUMN reversal_of_id TEXT REFERENCES customer_ledger(id) ON DELETE RESTRICT;
ALTER TABLE customer_ledger ADD COLUMN description TEXT;

CREATE TABLE IF NOT EXISTS customer_payments (
    id TEXT PRIMARY KEY,
    payment_no TEXT NOT NULL UNIQUE,
    idempotency_key TEXT NOT NULL UNIQUE,
    customer_id TEXT NOT NULL REFERENCES customers(id) ON DELETE RESTRICT,
    branch_id TEXT NOT NULL REFERENCES branches(id) ON DELETE RESTRICT,
    cash_session_id TEXT REFERENCES cash_sessions(id) ON DELETE RESTRICT,
    payment_date TEXT NOT NULL,
    payment_method TEXT NOT NULL CHECK (payment_method IN ('CASH', 'CARD', 'BANK', 'CHEQUE', 'OTHER')),
    amount_minor INTEGER NOT NULL CHECK (amount_minor > 0),
    allocated_minor INTEGER NOT NULL DEFAULT 0 CHECK (allocated_minor >= 0),
    unallocated_minor INTEGER NOT NULL DEFAULT 0 CHECK (unallocated_minor >= 0),
    reference_no TEXT,
    notes TEXT,
    status TEXT NOT NULL DEFAULT 'POSTED' CHECK (status IN ('POSTED', 'REVERSED')),
    reversal_of_id TEXT REFERENCES customer_payments(id) ON DELETE RESTRICT,
    reversed_by TEXT REFERENCES users(id) ON DELETE RESTRICT,
    reversed_at TEXT,
    reversal_reason TEXT,
    created_by TEXT NOT NULL REFERENCES users(id) ON DELETE RESTRICT,
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS customer_payment_allocations (
    id TEXT PRIMARY KEY,
    customer_payment_id TEXT NOT NULL REFERENCES customer_payments(id) ON DELETE RESTRICT,
    sale_id TEXT NOT NULL REFERENCES sales(id) ON DELETE RESTRICT,
    amount_minor INTEGER NOT NULL CHECK (amount_minor > 0),
    created_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_cust_payments_customer ON customer_payments(customer_id, payment_date);
CREATE INDEX IF NOT EXISTS idx_cust_pay_alloc_sale ON customer_payment_allocations(sale_id);
CREATE INDEX IF NOT EXISTS idx_cust_pay_alloc_pay ON customer_payment_allocations(customer_payment_id);

-- ---------------------------------------------------------------------------
-- 3. Extend Prescriptions, Items, Amendments, Dispensings & Attachments
-- ---------------------------------------------------------------------------
ALTER TABLE prescriptions ADD COLUMN expiry_date TEXT;
ALTER TABLE prescriptions ADD COLUMN status TEXT NOT NULL DEFAULT 'PENDING_REVIEW'
    CHECK (status IN ('PENDING_REVIEW', 'VERIFIED', 'PARTIAL', 'DISPENSED', 'CANCELLED'));
ALTER TABLE prescriptions ADD COLUMN requires_review INTEGER NOT NULL DEFAULT 1;
ALTER TABLE prescriptions ADD COLUMN verified_by TEXT REFERENCES users(id) ON DELETE RESTRICT;
ALTER TABLE prescriptions ADD COLUMN verified_at TEXT;
ALTER TABLE prescriptions ADD COLUMN updated_at TEXT;

ALTER TABLE prescription_items ADD COLUMN medicine_name_written TEXT NOT NULL DEFAULT '';
ALTER TABLE prescription_items ADD COLUMN strength TEXT;
ALTER TABLE prescription_items ADD COLUMN frequency TEXT;
ALTER TABLE prescription_items ADD COLUMN duration TEXT;
ALTER TABLE prescription_items ADD COLUMN item_notes TEXT;

CREATE TABLE IF NOT EXISTS prescription_amendments (
    id TEXT PRIMARY KEY,
    prescription_id TEXT NOT NULL REFERENCES prescriptions(id) ON DELETE RESTRICT,
    amendment_type TEXT NOT NULL,
    summary TEXT NOT NULL,
    previous_json TEXT NOT NULL,
    new_json TEXT NOT NULL,
    reason TEXT NOT NULL,
    amended_by TEXT NOT NULL REFERENCES users(id) ON DELETE RESTRICT,
    amended_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS prescription_dispensings (
    id TEXT PRIMARY KEY,
    prescription_id TEXT NOT NULL REFERENCES prescriptions(id) ON DELETE RESTRICT,
    prescription_item_id TEXT NOT NULL REFERENCES prescription_items(id) ON DELETE RESTRICT,
    sale_id TEXT NOT NULL REFERENCES sales(id) ON DELETE RESTRICT,
    sale_item_id TEXT NOT NULL REFERENCES sale_items(id) ON DELETE RESTRICT,
    batch_id TEXT NOT NULL REFERENCES medicine_batches(id) ON DELETE RESTRICT,
    quantity INTEGER NOT NULL CHECK (quantity > 0),
    dispensed_by TEXT NOT NULL REFERENCES users(id) ON DELETE RESTRICT,
    dispensed_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS prescription_attachments (
    id TEXT PRIMARY KEY,
    prescription_id TEXT NOT NULL REFERENCES prescriptions(id) ON DELETE RESTRICT,
    stored_filename TEXT NOT NULL UNIQUE,
    original_filename TEXT NOT NULL,
    mime_type TEXT NOT NULL,
    size_bytes INTEGER NOT NULL CHECK (size_bytes > 0),
    sha256_checksum TEXT NOT NULL,
    uploaded_by TEXT NOT NULL REFERENCES users(id) ON DELETE RESTRICT,
    uploaded_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_prescriptions_customer ON prescriptions(customer_id, prescription_date);
CREATE INDEX IF NOT EXISTS idx_prescriptions_status ON prescriptions(status, prescription_date);
CREATE INDEX IF NOT EXISTS idx_rx_dispensing_rx ON prescription_dispensings(prescription_id);
CREATE INDEX IF NOT EXISTS idx_rx_dispensing_sale ON prescription_dispensings(sale_id);

-- ---------------------------------------------------------------------------
-- 4. Chart of Accounts Additions (preserving all existing IDs)
-- ---------------------------------------------------------------------------
INSERT OR IGNORE INTO accounts (id, code, name, account_type, is_system, is_active) VALUES
    ('acct-equity', '3010', 'Owner Capital & Opening Equity', 'EQUITY', 1, 1),
    ('acct-other-inc', '4090', 'Other Income', 'REVENUE', 1, 1);

-- ---------------------------------------------------------------------------
-- 5. Accounting Periods, Journal Entries & Expense Extensions
-- ---------------------------------------------------------------------------
CREATE TABLE IF NOT EXISTS accounting_periods (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL UNIQUE,
    fiscal_year TEXT NOT NULL,
    start_date TEXT NOT NULL,
    end_date TEXT NOT NULL,
    status TEXT NOT NULL DEFAULT 'OPEN' CHECK (status IN ('OPEN', 'CLOSED')),
    closed_by TEXT REFERENCES users(id) ON DELETE RESTRICT,
    closed_at TEXT,
    reopened_by TEXT REFERENCES users(id) ON DELETE RESTRICT,
    reopened_at TEXT,
    notes TEXT,
    created_by TEXT NOT NULL REFERENCES users(id) ON DELETE RESTRICT,
    created_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_acct_periods_dates ON accounting_periods(start_date, end_date, status);

CREATE TABLE IF NOT EXISTS journal_entries (
    id TEXT PRIMARY KEY,
    journal_number TEXT NOT NULL UNIQUE,
    idempotency_key TEXT UNIQUE,
    branch_id TEXT NOT NULL REFERENCES branches(id) ON DELETE RESTRICT,
    entry_date TEXT NOT NULL,
    source_type TEXT NOT NULL DEFAULT 'MANUAL',
    source_id TEXT,
    description TEXT NOT NULL,
    status TEXT NOT NULL DEFAULT 'DRAFT' CHECK (status IN ('DRAFT', 'POSTED', 'REVERSED')),
    total_debit_minor INTEGER NOT NULL DEFAULT 0,
    total_credit_minor INTEGER NOT NULL DEFAULT 0,
    reversal_of_id TEXT REFERENCES journal_entries(id) ON DELETE RESTRICT,
    reversed_by_id TEXT REFERENCES journal_entries(id) ON DELETE RESTRICT,
    created_by TEXT NOT NULL REFERENCES users(id) ON DELETE RESTRICT,
    posted_by TEXT REFERENCES users(id) ON DELETE RESTRICT,
    posted_at TEXT,
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS journal_entry_lines (
    id TEXT PRIMARY KEY,
    journal_entry_id TEXT NOT NULL REFERENCES journal_entries(id) ON DELETE CASCADE,
    line_no INTEGER NOT NULL,
    account_id TEXT NOT NULL REFERENCES accounts(id) ON DELETE RESTRICT,
    debit_minor INTEGER NOT NULL DEFAULT 0 CHECK (debit_minor >= 0),
    credit_minor INTEGER NOT NULL DEFAULT 0 CHECK (credit_minor >= 0),
    description TEXT
);

CREATE UNIQUE INDEX IF NOT EXISTS idx_journal_source_unique
    ON journal_entries(source_type, source_id)
    WHERE source_id IS NOT NULL AND status != 'REVERSED';

CREATE INDEX IF NOT EXISTS idx_journal_lines_entry ON journal_entry_lines(journal_entry_id, line_no);
CREATE INDEX IF NOT EXISTS idx_fin_txns_account_date ON financial_transactions(account_id, txn_date);
CREATE INDEX IF NOT EXISTS idx_fin_txns_ref ON financial_transactions(reference_type, reference_id);

-- Protect posted journal entries and their lines against silent modification or deletion
CREATE TRIGGER IF NOT EXISTS trg_journal_posted_no_delete
BEFORE DELETE ON journal_entries
WHEN OLD.status != 'DRAFT'
BEGIN
    SELECT RAISE(ABORT, 'Posted or reversed journal entries cannot be deleted');
END;

CREATE TRIGGER IF NOT EXISTS trg_journal_posted_no_mutation
BEFORE UPDATE ON journal_entries
WHEN OLD.status != 'DRAFT'
  AND NOT (
    OLD.status = 'POSTED'
    AND NEW.status = 'REVERSED'
    AND NEW.entry_date = OLD.entry_date
    AND NEW.total_debit_minor = OLD.total_debit_minor
    AND NEW.total_credit_minor = OLD.total_credit_minor
    AND NEW.description = OLD.description
  )
BEGIN
    SELECT RAISE(ABORT, 'Posted journal entries are immutable; post a reversal instead');
END;

-- Extend expenses for approval, reversal & attachment
ALTER TABLE expenses ADD COLUMN account_id TEXT NOT NULL DEFAULT 'acct-opex' REFERENCES accounts(id) ON DELETE RESTRICT;
ALTER TABLE expenses ADD COLUMN status TEXT NOT NULL DEFAULT 'POSTED' CHECK (status IN ('POSTED', 'APPROVED', 'REVERSED'));
ALTER TABLE expenses ADD COLUMN approved_by TEXT REFERENCES users(id) ON DELETE RESTRICT;
ALTER TABLE expenses ADD COLUMN approved_at TEXT;
ALTER TABLE expenses ADD COLUMN reversal_of_id TEXT REFERENCES expenses(id) ON DELETE RESTRICT;
ALTER TABLE expenses ADD COLUMN reversed_by TEXT REFERENCES users(id) ON DELETE RESTRICT;
ALTER TABLE expenses ADD COLUMN reversed_at TEXT;
ALTER TABLE expenses ADD COLUMN reversal_reason TEXT;
ALTER TABLE expenses ADD COLUMN attachment_filename TEXT;

-- ---------------------------------------------------------------------------
-- 6. Phase 6 Granular RBAC Permissions
-- ---------------------------------------------------------------------------
INSERT OR IGNORE INTO permissions (id, code, module, description) VALUES
    ('perm-cust-view', 'customer.view', 'customers', 'View customer directory, profile, and history'),
    ('perm-cust-create', 'customer.create', 'customers', 'Create customer records'),
    ('perm-cust-update', 'customer.update', 'customers', 'Edit and activate/deactivate customer records'),
    ('perm-cust-ledger', 'customer.ledger.view', 'customers', 'View customer ledger and statements'),
    ('perm-cust-pay', 'customer.payment.create', 'customers', 'Collect customer payments and allocate to invoices'),
    ('perm-cust-pay-rev', 'customer.payment.reverse', 'customers', 'Reverse posted customer payments'),
    ('perm-cust-credit', 'customer.credit.authorize', 'customers', 'Set or override customer credit limits and exceptions'),
    ('perm-rx-view', 'prescription.view', 'prescriptions', 'View prescription records and history'),
    ('perm-rx-create', 'prescription.create', 'prescriptions', 'Create prescription records'),
    ('perm-rx-update', 'prescription.update', 'prescriptions', 'Amend prescription records with audit trail'),
    ('perm-rx-verify', 'prescription.verify', 'prescriptions', 'Verify prescription accuracy and safety'),
    ('perm-rx-dispense', 'prescription.dispense', 'prescriptions', 'Dispense prescription items through POS'),
    ('perm-acct-j-create', 'accounting.journal.create', 'accounting', 'Create draft journal entries'),
    ('perm-acct-j-post', 'accounting.journal.post', 'accounting', 'Post balanced manual journal entries'),
    ('perm-acct-j-rev', 'accounting.journal.reverse', 'accounting', 'Reverse posted journal entries'),
    ('perm-acct-rep', 'accounting.reports.view', 'accounting', 'View Trial Balance, P&L, Balance Sheet, GL, AR/AP Aging'),
    ('perm-acct-exp-create', 'accounting.expense.create', 'accounting', 'Record operating expenses'),
    ('perm-acct-exp-approve', 'accounting.expense.approve', 'accounting', 'Approve or reverse operating expenses'),
    ('perm-acct-per-close', 'accounting.period.close', 'accounting', 'Close accounting periods'),
    ('perm-acct-per-reopen', 'accounting.period.reopen', 'accounting', 'Reopen closed accounting periods');

-- Owner gets all new permissions
INSERT OR IGNORE INTO role_permissions (role_id, permission_id)
SELECT 'role-owner', id FROM permissions WHERE id IN (
    'perm-cust-view', 'perm-cust-create', 'perm-cust-update', 'perm-cust-ledger',
    'perm-cust-pay', 'perm-cust-pay-rev', 'perm-cust-credit',
    'perm-rx-view', 'perm-rx-create', 'perm-rx-update', 'perm-rx-verify', 'perm-rx-dispense',
    'perm-acct-j-create', 'perm-acct-j-post', 'perm-acct-j-rev', 'perm-acct-rep',
    'perm-acct-exp-create', 'perm-acct-exp-approve', 'perm-acct-per-close', 'perm-acct-per-reopen'
);

-- Pharmacist: customer view/create, full prescription verification & dispensing (no general accounting)
INSERT OR IGNORE INTO role_permissions (role_id, permission_id)
SELECT 'role-pharmacist', id FROM permissions WHERE id IN (
    'perm-cust-view', 'perm-cust-create', 'perm-cust-update', 'perm-cust-ledger',
    'perm-rx-view', 'perm-rx-create', 'perm-rx-update', 'perm-rx-verify', 'perm-rx-dispense'
);

-- Manager: customer management & payments, prescription view/create/dispense (not verify), accounting view/reports/expenses/journals (not period reopen)
INSERT OR IGNORE INTO role_permissions (role_id, permission_id)
SELECT 'role-manager', id FROM permissions WHERE id IN (
    'perm-cust-view', 'perm-cust-create', 'perm-cust-update', 'perm-cust-ledger',
    'perm-cust-pay', 'perm-cust-pay-rev', 'perm-cust-credit',
    'perm-rx-view', 'perm-rx-create', 'perm-rx-dispense',
    'perm-acct-j-create', 'perm-acct-j-post', 'perm-acct-j-rev', 'perm-acct-rep',
    'perm-acct-exp-create', 'perm-acct-exp-approve', 'perm-acct-per-close'
);

-- Cashier: customer view/create/payment collection only (no credit override, no prescription verify, no general accounting reports/journals)
INSERT OR IGNORE INTO role_permissions (role_id, permission_id)
SELECT 'role-cashier', id FROM permissions WHERE id IN (
    'perm-cust-view', 'perm-cust-create', 'perm-cust-ledger', 'perm-cust-pay',
    'perm-rx-view', 'perm-rx-dispense'
);
