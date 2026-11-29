-- PharmaDesk Phase 7: Dashboard Indexes, Centralized Settings, Tax History & Report Permissions (0006_dashboard_settings.sql)

-- ---------------------------------------------------------------------------
-- 1. Extend pharmacy_settings (avoiding duplicate settings tables)
-- ---------------------------------------------------------------------------
ALTER TABLE pharmacy_settings ADD COLUMN currency_display_format TEXT NOT NULL DEFAULT 'SYMBOL_BEFORE';
ALTER TABLE pharmacy_settings ADD COLUMN date_format TEXT NOT NULL DEFAULT 'YYYY-MM-DD';
ALTER TABLE pharmacy_settings ADD COLUMN time_format TEXT NOT NULL DEFAULT '24h';
ALTER TABLE pharmacy_settings ADD COLUMN low_stock_threshold INTEGER NOT NULL DEFAULT 10;
ALTER TABLE pharmacy_settings ADD COLUMN default_payment_method TEXT NOT NULL DEFAULT 'CASH';
ALTER TABLE pharmacy_settings ADD COLUMN max_discount_bps INTEGER NOT NULL DEFAULT 10000;
ALTER TABLE pharmacy_settings ADD COLUMN require_cash_session INTEGER NOT NULL DEFAULT 1;
ALTER TABLE pharmacy_settings ADD COLUMN receipt_copies INTEGER NOT NULL DEFAULT 1;
ALTER TABLE pharmacy_settings ADD COLUMN show_batch_expiry_on_receipt INTEGER NOT NULL DEFAULT 1;
ALTER TABLE pharmacy_settings ADD COLUMN return_policy_text TEXT;
ALTER TABLE pharmacy_settings ADD COLUMN failed_login_max_attempts INTEGER NOT NULL DEFAULT 5;
ALTER TABLE pharmacy_settings ADD COLUMN failed_login_lockout_minutes INTEGER NOT NULL DEFAULT 5;
ALTER TABLE pharmacy_settings ADD COLUMN backup_directory TEXT;
ALTER TABLE pharmacy_settings ADD COLUMN backup_retention_count INTEGER NOT NULL DEFAULT 10;
ALTER TABLE pharmacy_settings ADD COLUMN backup_auto_on_close INTEGER NOT NULL DEFAULT 0;

-- ---------------------------------------------------------------------------
-- 2. Extend tax_rates & track immutable tax configuration history
-- ---------------------------------------------------------------------------
ALTER TABLE tax_rates ADD COLUMN is_inclusive INTEGER NOT NULL DEFAULT 0;
ALTER TABLE tax_rates ADD COLUMN effective_from TEXT;
ALTER TABLE tax_rates ADD COLUMN effective_to TEXT;
ALTER TABLE tax_rates ADD COLUMN updated_at TEXT;

CREATE TABLE IF NOT EXISTS tax_rate_history (
    id TEXT PRIMARY KEY,
    tax_rate_id TEXT NOT NULL REFERENCES tax_rates(id) ON DELETE RESTRICT,
    name TEXT NOT NULL,
    rate_bps INTEGER NOT NULL,
    is_inclusive INTEGER NOT NULL DEFAULT 0,
    is_active INTEGER NOT NULL DEFAULT 1,
    effective_from TEXT,
    effective_to TEXT,
    changed_by TEXT NOT NULL REFERENCES users(id) ON DELETE RESTRICT,
    changed_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_tax_rate_history_rate ON tax_rate_history(tax_rate_id, changed_at);

-- ---------------------------------------------------------------------------
-- 3. Performance Indexes for Dashboard & Operational Reports
-- ---------------------------------------------------------------------------
CREATE INDEX IF NOT EXISTS idx_sales_branch_date ON sales(branch_id, sale_date, status);
CREATE INDEX IF NOT EXISTS idx_purchase_invoices_status_due ON purchase_invoices(status, due_date);
CREATE INDEX IF NOT EXISTS idx_expenses_date_status ON expenses(expense_date, status);
CREATE INDEX IF NOT EXISTS idx_cust_payments_date_status ON customer_payments(payment_date, status);

-- ---------------------------------------------------------------------------
-- 4. Phase 7 Granular Report & Settings RBAC Permissions
-- ---------------------------------------------------------------------------
INSERT OR IGNORE INTO permissions (id, code, module, description) VALUES
    ('perm-rep-sales', 'reports.sales.view', 'reports', 'View operational sales reports'),
    ('perm-rep-purchase', 'reports.purchase.view', 'reports', 'View operational purchase reports'),
    ('perm-rep-inv', 'reports.inventory.view', 'reports', 'View operational inventory and expiry reports'),
    ('perm-rep-cust', 'reports.customer.view', 'reports', 'View customer balance and AR reports'),
    ('perm-rep-supp', 'reports.supplier.view', 'reports', 'View supplier balance and AP reports'),
    ('perm-rep-rx', 'reports.prescription.view', 'reports', 'View prescription register and dispensing reports'),
    ('perm-rep-acct', 'reports.accounting.view', 'reports', 'View financial reports inside Reports workspace'),
    ('perm-rep-export', 'reports.export', 'reports', 'Export operational and financial reports to CSV, XLSX, and PDF'),
    ('perm-set-view', 'settings.view', 'settings', 'View application settings'),
    ('perm-set-pharm', 'settings.pharmacy.manage', 'settings', 'Manage pharmacy profile and localization settings'),
    ('perm-set-tax', 'settings.tax.manage', 'settings', 'Manage tax rates and configuration history'),
    ('perm-set-inv', 'settings.inventory.manage', 'settings', 'Manage inventory and expiry thresholds'),
    ('perm-set-pos', 'settings.pos.manage', 'settings', 'Manage POS discount and payment rules'),
    ('perm-set-print', 'settings.printer.manage', 'settings', 'Manage printer and receipt formatting settings'),
    ('perm-set-sec', 'settings.security.manage', 'settings', 'Manage inactivity lock and login security policies');

-- Owner gets all new permissions
INSERT OR IGNORE INTO role_permissions (role_id, permission_id)
SELECT 'role-owner', id FROM permissions WHERE id IN (
    'perm-rep-sales', 'perm-rep-purchase', 'perm-rep-inv', 'perm-rep-cust',
    'perm-rep-supp', 'perm-rep-rx', 'perm-rep-acct', 'perm-rep-export',
    'perm-set-view', 'perm-set-pharm', 'perm-set-tax', 'perm-set-inv',
    'perm-set-pos', 'perm-set-print', 'perm-set-sec'
);

-- Manager gets operational/financial reports, export, and operational settings (not security policy)
INSERT OR IGNORE INTO role_permissions (role_id, permission_id)
SELECT 'role-manager', id FROM permissions WHERE id IN (
    'perm-rep-sales', 'perm-rep-purchase', 'perm-rep-inv', 'perm-rep-cust',
    'perm-rep-supp', 'perm-rep-rx', 'perm-rep-acct', 'perm-rep-export',
    'perm-set-view', 'perm-set-pharm', 'perm-set-inv', 'perm-set-pos', 'perm-set-print'
);

-- Pharmacist gets inventory & prescription reports (no general accounting reports or security settings)
INSERT OR IGNORE INTO role_permissions (role_id, permission_id)
SELECT 'role-pharmacist', id FROM permissions WHERE id IN (
    'perm-rep-inv', 'perm-rep-rx', 'perm-set-view'
);

-- Inventory staff gets inventory & purchase reports only
INSERT OR IGNORE INTO role_permissions (role_id, permission_id)
SELECT 'role-inventory', id FROM permissions WHERE id IN (
    'perm-rep-inv', 'perm-rep-purchase'
);
