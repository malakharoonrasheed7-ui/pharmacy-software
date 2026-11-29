# PharmaDesk — Pharmacy Operator User Guide

## 1. Signing In & Session Security
- Sign in with your assigned username and password. Five consecutive failed login attempts temporarily lock the account.
- Use **Lock** (or wait for the configured inactivity timeout) to lock the screen between shifts without closing open POS screens.

## 2. Daily Pharmacy Operations
- **Dashboard:** Review daily/weekly/monthly net sales, actual-cost gross profit (for authorized roles), AR/AP balances, low-stock alerts, and expiry warnings.
- **Medicines & Inventory:** Manage medicines, categories, manufacturers, and stock adjustments. Batches are tracked individually by batch number, cost price, selling price, and expiry date.
- **Expiry Management:** Monitor expired, near-expiry, and quarantined batches. Expired or quarantined batches are automatically blocked from POS sales.
- **Suppliers & Purchasing:** Create Purchase Orders, receive goods via GRN (recording bonus quantities and batch expiries), track supplier invoices, record payments, and process purchase returns.
- **POS & Billing:**
  1. Open a **Cash Session** with your opening float before taking cash sales.
  2. Scan barcodes or search medicines; PharmaDesk automatically selects eligible batches in **FEFO** (First-Expired, First-Out) order.
  3. Hold/resume carts if a customer steps aside, accept split Cash/Card/Bank/Credit payments, and print or preview 58mm/80mm/A4 receipts.
  4. Process **Sales Returns** with explicit restock or quarantine selection.
  5. Close the **Cash Session** at shift end and verify counted cash vs. expected cash.
- **Customers & Prescriptions:** Manage credit limits, collect AR payments, and record/verify prescriptions before dispensing.
- **Accounting & Reports:** Record operating expenses, inspect Trial Balance / P&L / Balance Sheet, run reconciliation checks, and export Sales, Purchase, Inventory, Customer, Supplier, Prescription, or Financial reports to CSV, XLSX, or PDF.
- **Backup & Audit:** Create local or USB backups, verify backup integrity, restore safely if needed, and inspect/export the immutable SHA-256 hash-chained audit log.
