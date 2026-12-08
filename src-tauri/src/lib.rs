use pharmadesk_core::commands::accounting::{
    approve_expense, close_accounting_period, create_account, create_accounting_period,
    create_expense, create_journal_entry, get_ap_summary, get_ar_aging, get_balance_sheet,
    get_cash_and_bank_summary, get_general_ledger, get_profit_and_loss, get_trial_balance,
    list_accounting_periods, list_accounts, list_expense_categories, list_expenses,
    list_journal_entries, post_journal_entry, reopen_accounting_period, reverse_expense,
    reverse_journal_entry, AccountDto, AccountingPeriodDto, ApSummaryReportDto, ArAgingReportDto,
    BalanceSheetDto, CashBankSummaryDto, CreateAccountInput, CreateAccountingPeriodInput,
    CreateExpenseInput, CreateJournalEntryInput, ExpenseCategoryDto, ExpenseDto,
    GeneralLedgerRowDto, JournalEntryDto, ProfitAndLossDto, TrialBalanceDto,
};
use pharmadesk_core::commands::audit_logs::{
    export_audit_logs_csv, list_audit_logs, verify_audit_chain, AuditChainVerificationDto,
    AuditExportResultDto, AuditLogFilter, AuditLogPageDto,
};
use pharmadesk_core::commands::auth::{
    get_bootstrap_state, get_system_health, initialize_pharmacy_and_admin, lock_session, login,
    logout, unlock_session, BootstrapStateDto, InitializeSetupInput, LoginInput, SystemHealthDto,
};
use pharmadesk_core::commands::backup::{
    create_backup, delete_backup, get_backup_overview, preview_retention_prune, prune_backups,
    restore_backup, run_auto_backup_on_close, verify_backup_file, BackupOverviewDto,
    BackupRecordDto, BackupVerificationDto, CreateBackupInput, RestoreBackupInput,
    RestoreResultDto, RetentionPrunePreviewDto,
};
use pharmadesk_core::commands::employees::{
    list_employees, reset_employee_password, unlock_employee, upsert_employee, EmployeeDto,
    EmployeesDirectoryDto, UpsertEmployeeInput,
};
use pharmadesk_core::commands::email::{
    auto_send_daily_email_if_due, get_daily_email_settings, save_daily_email_settings,
    send_daily_sales_email, DailyEmailSettingsDto, SaveDailyEmailSettingsInput,
};
use pharmadesk_core::commands::hardware::{
    detect_hardware_devices, print_receipt_escpos, EscPosPrintResultDto, HardwareDetectionDto,
};
use pharmadesk_core::commands::license::{
    activate_license_key, get_license_status, LicenseStatusDto,
};
use pharmadesk_core::commands::reference_catalog::{
    auto_import_bundled_reference_csv_if_empty, clear_reference_catalog,
    get_reference_catalog_stats, import_reference_csv, search_reference_medicines,
    ReferenceCatalogStatsDto, ReferenceImportSummaryDto, ReferenceMedicineDto,
};
use pharmadesk_core::commands::customers::{
    adjust_customer_ledger, collect_customer_payment, delete_customer, get_customer_detail,
    get_customer_statement, list_customers, reconcile_customer_ledger, reverse_customer_payment,
    set_customer_active, upsert_customer, CollectCustomerPaymentInput, CustomerDetailDto,
    CustomerDto, CustomerFilter, CustomerLedgerAdjustmentInput, CustomerLedgerEntryDto,
    CustomerLedgerReconciliationDto, CustomerPaymentDto, CustomerStatementDto, UpsertCustomerInput,
};
use pharmadesk_core::commands::dashboard::{
    get_dashboard_summary, DashboardFilter, DashboardSummaryDto,
};
use pharmadesk_core::commands::reports::{
    export_report, get_accounting_reconciliation, run_report, AccountingReconciliationDto,
    ExportFileResultDto, ReportQuery, ReportResultDto,
};
use pharmadesk_core::commands::settings::{
    get_all_settings, get_record_retention_years, save_record_retention_years,
    update_inventory_settings, update_localization_settings,
    update_pharmacy_profile, update_pos_settings, update_printer_settings,
    update_security_and_backup_settings, upsert_tax_rate, FullSettingsDto,
    UpdateInventorySettingsInput, UpdateLocalizationInput, UpdatePharmacyProfileInput,
    UpdatePosSettingsInput, UpdatePrinterSettingsInput, UpdateSecurityBackupInput,
    UpsertTaxRateInput,
};
use pharmadesk_core::commands::prescriptions::{
    amend_prescription, attach_prescription_file, cancel_prescription, create_prescription,
    get_prescription_detail, list_prescriptions, read_prescription_attachment, verify_prescription,
    AmendPrescriptionInput, CreatePrescriptionInput, PrescriptionAttachmentDto,
    PrescriptionDetailDto, PrescriptionDto, PrescriptionFilter,
};
use pharmadesk_core::commands::inventory::{
    create_batch, create_stock_adjustment, create_stock_transfer, get_fefo_suggestions,
    get_inventory_valuation, list_batches, list_stock_adjustments, list_stock_movements,
    list_stock_transfers, quarantine_batch, restore_quarantined_batch, transition_stock_transfer,
    update_batch, write_off_batch, BatchDto, BatchFilter, CreateBatchInput,
    CreateStockAdjustmentInput, CreateStockTransferInput, InventoryValuationDto, MovementFilter,
    StockAdjustmentDto, StockMovementDto, StockTransferDto, UpdateBatchInput,
};
use pharmadesk_core::commands::medicines::{
    commit_medicine_csv, export_medicines_csv, get_medicine, list_medicines, preview_medicine_csv,
    set_medicine_active, upsert_medicine, CommitCsvImportInput, CsvImportPreview, CsvImportSummary,
    MedicineDto, MedicineFilter, UpsertMedicineInput,
};
use pharmadesk_core::commands::pos::{
    cancel_held_sale, checkout_sale, close_cash_session, create_quick_customer,
    get_active_cash_session, hold_sale, list_cash_registers, list_cash_sessions, list_held_sales,
    list_pos_customers, lookup_pos_barcode, open_cash_session, resume_held_sale,
    search_pos_medicines, CashRegisterDto, CashSessionDto, CheckoutSaleInput, HeldSaleDto,
    HoldSaleInput, PosCustomerDto, PosSearchMedicineDto, ResumedHeldSaleDto, SaleDto,
};
use pharmadesk_core::commands::purchasing::{
    cancel_purchase_order, create_invoice_from_grn, create_purchase_return, list_goods_receipts,
    list_purchase_invoices, list_purchase_orders, list_purchase_returns, list_supplier_payments,
    receive_goods, record_supplier_payment, reverse_supplier_payment, submit_purchase_order,
    upsert_purchase_order, CreatePurchaseReturnInput, GoodsReceiptDto, PurchaseInvoiceDto,
    PurchaseOrderDto, PurchaseReturnDto, ReceiveGoodsInput, RecordSupplierPaymentInput,
    SupplierPaymentDto, UpsertPurchaseOrderInput,
};
use pharmadesk_core::commands::sales_returns::{
    create_sales_return, get_sale_detail, get_sale_receipt, list_sales, list_sales_returns,
    reprint_sale_receipt, CreateSalesReturnInput, ReceiptPayloadDto, SalesHistoryFilter,
    SalesReturnDto,
};
use pharmadesk_core::commands::suppliers::{
    create_supplier_ledger_adjustment, delete_supplier, list_supplier_ledger, list_suppliers,
    reconcile_supplier_ledger, set_supplier_active, upsert_supplier, SupplierDto, SupplierFilter,
    SupplierLedgerAdjustmentInput, SupplierLedgerEntryDto, SupplierLedgerReconciliationDto,
    UpsertSupplierInput,
};
use pharmadesk_core::commands::taxonomy::{
    delete_taxonomy_record, list_branches, list_categories, list_generics, list_manufacturers,
    list_tax_rates, list_units, upsert_category, upsert_generic, upsert_manufacturer, upsert_unit,
    BranchDto, CategoryDto, GenericDto, ManufacturerDto, TaxRateDto, UnitDto, UpsertCategoryInput,
    UpsertGenericInput, UpsertManufacturerInput, UpsertUnitInput,
};
use pharmadesk_core::domain::inventory::FefoSuggestion;
use pharmadesk_core::error::{ApiError, CoreError};
use pharmadesk_core::security::SessionUser;
use pharmadesk_core::AppContext;
use tauri::Manager;

fn map_err(err: CoreError) -> ApiError {
    ApiError::from(&err)
}

#[tauri::command]
fn cmd_get_bootstrap_state(state: tauri::State<'_, AppContext>) -> Result<BootstrapStateDto, ApiError> {
    get_bootstrap_state(&state).map_err(map_err)
}

#[tauri::command]
fn cmd_initialize_setup(
    state: tauri::State<'_, AppContext>,
    input: InitializeSetupInput,
) -> Result<BootstrapStateDto, ApiError> {
    initialize_pharmacy_and_admin(&state, input).map_err(map_err)
}

#[tauri::command]
fn cmd_login(
    state: tauri::State<'_, AppContext>,
    input: LoginInput,
) -> Result<SessionUser, ApiError> {
    login(&state, input).map_err(map_err)
}

#[tauri::command]
fn cmd_logout(state: tauri::State<'_, AppContext>) -> Result<(), ApiError> {
    logout(&state).map_err(map_err)
}

#[tauri::command]
fn cmd_lock_session(state: tauri::State<'_, AppContext>) -> Result<SessionUser, ApiError> {
    lock_session(&state).map_err(map_err)
}

#[tauri::command]
fn cmd_unlock_session(
    state: tauri::State<'_, AppContext>,
    password: String,
) -> Result<SessionUser, ApiError> {
    unlock_session(&state, &password).map_err(map_err)
}

#[tauri::command]
fn cmd_get_system_health(state: tauri::State<'_, AppContext>) -> Result<SystemHealthDto, ApiError> {
    state.session.require_authenticated().map_err(map_err)?;
    get_system_health(&state).map_err(map_err)
}

// --- Taxonomy ---
#[tauri::command]
fn cmd_list_categories(state: tauri::State<'_, AppContext>) -> Result<Vec<CategoryDto>, ApiError> {
    list_categories(&state).map_err(map_err)
}

#[tauri::command]
fn cmd_upsert_category(
    state: tauri::State<'_, AppContext>,
    input: UpsertCategoryInput,
) -> Result<CategoryDto, ApiError> {
    upsert_category(&state, input).map_err(map_err)
}

#[tauri::command]
fn cmd_list_manufacturers(
    state: tauri::State<'_, AppContext>,
) -> Result<Vec<ManufacturerDto>, ApiError> {
    list_manufacturers(&state).map_err(map_err)
}

#[tauri::command]
fn cmd_upsert_manufacturer(
    state: tauri::State<'_, AppContext>,
    input: UpsertManufacturerInput,
) -> Result<ManufacturerDto, ApiError> {
    upsert_manufacturer(&state, input).map_err(map_err)
}

#[tauri::command]
fn cmd_list_generics(state: tauri::State<'_, AppContext>) -> Result<Vec<GenericDto>, ApiError> {
    list_generics(&state).map_err(map_err)
}

#[tauri::command]
fn cmd_upsert_generic(
    state: tauri::State<'_, AppContext>,
    input: UpsertGenericInput,
) -> Result<GenericDto, ApiError> {
    upsert_generic(&state, input).map_err(map_err)
}

#[tauri::command]
fn cmd_list_units(state: tauri::State<'_, AppContext>) -> Result<Vec<UnitDto>, ApiError> {
    list_units(&state).map_err(map_err)
}

#[tauri::command]
fn cmd_upsert_unit(
    state: tauri::State<'_, AppContext>,
    input: UpsertUnitInput,
) -> Result<UnitDto, ApiError> {
    upsert_unit(&state, input).map_err(map_err)
}

#[tauri::command]
fn cmd_delete_taxonomy_record(
    state: tauri::State<'_, AppContext>,
    kind: String,
    id: String,
) -> Result<(), ApiError> {
    delete_taxonomy_record(&state, &kind, &id).map_err(map_err)
}

#[tauri::command]
fn cmd_list_tax_rates(state: tauri::State<'_, AppContext>) -> Result<Vec<TaxRateDto>, ApiError> {
    list_tax_rates(&state).map_err(map_err)
}

#[tauri::command]
fn cmd_list_branches(state: tauri::State<'_, AppContext>) -> Result<Vec<BranchDto>, ApiError> {
    list_branches(&state).map_err(map_err)
}

// --- Medicines & CSV ---
#[tauri::command]
fn cmd_list_medicines(
    state: tauri::State<'_, AppContext>,
    filter: Option<MedicineFilter>,
) -> Result<Vec<MedicineDto>, ApiError> {
    list_medicines(&state, filter.unwrap_or_default()).map_err(map_err)
}

#[tauri::command]
fn cmd_get_medicine(
    state: tauri::State<'_, AppContext>,
    id: String,
) -> Result<MedicineDto, ApiError> {
    get_medicine(&state, &id).map_err(map_err)
}

#[tauri::command]
fn cmd_upsert_medicine(
    state: tauri::State<'_, AppContext>,
    input: UpsertMedicineInput,
) -> Result<MedicineDto, ApiError> {
    upsert_medicine(&state, input).map_err(map_err)
}

#[tauri::command]
fn cmd_set_medicine_active(
    state: tauri::State<'_, AppContext>,
    id: String,
    is_active: bool,
) -> Result<MedicineDto, ApiError> {
    set_medicine_active(&state, &id, is_active).map_err(map_err)
}

#[tauri::command]
fn cmd_export_medicines_csv(
    state: tauri::State<'_, AppContext>,
    filter: Option<MedicineFilter>,
) -> Result<String, ApiError> {
    export_medicines_csv(&state, filter.unwrap_or_default()).map_err(map_err)
}

#[tauri::command]
fn cmd_preview_medicine_csv(
    state: tauri::State<'_, AppContext>,
    csv_content: String,
) -> Result<CsvImportPreview, ApiError> {
    preview_medicine_csv(&state, &csv_content).map_err(map_err)
}

#[tauri::command]
fn cmd_commit_medicine_csv(
    state: tauri::State<'_, AppContext>,
    input: CommitCsvImportInput,
) -> Result<CsvImportSummary, ApiError> {
    commit_medicine_csv(&state, input).map_err(map_err)
}

// --- Batch Inventory, Adjustments, Transfers, Expiry & Valuation ---
#[tauri::command]
fn cmd_list_batches(
    state: tauri::State<'_, AppContext>,
    filter: Option<BatchFilter>,
) -> Result<Vec<BatchDto>, ApiError> {
    list_batches(&state, filter.unwrap_or_default()).map_err(map_err)
}

#[tauri::command]
fn cmd_create_batch(
    state: tauri::State<'_, AppContext>,
    input: CreateBatchInput,
) -> Result<BatchDto, ApiError> {
    create_batch(&state, input).map_err(map_err)
}

#[tauri::command]
fn cmd_update_batch(
    state: tauri::State<'_, AppContext>,
    input: UpdateBatchInput,
) -> Result<BatchDto, ApiError> {
    update_batch(&state, input).map_err(map_err)
}

#[tauri::command]
fn cmd_get_fefo_suggestions(
    state: tauri::State<'_, AppContext>,
    medicine_id: String,
    branch_id: Option<String>,
    requested_qty: i64,
) -> Result<Vec<FefoSuggestion>, ApiError> {
    get_fefo_suggestions(&state, &medicine_id, branch_id.as_deref(), requested_qty, None)
        .map_err(map_err)
}

#[tauri::command]
fn cmd_create_stock_adjustment(
    state: tauri::State<'_, AppContext>,
    input: CreateStockAdjustmentInput,
) -> Result<StockAdjustmentDto, ApiError> {
    create_stock_adjustment(&state, input).map_err(map_err)
}

#[tauri::command]
fn cmd_list_stock_adjustments(
    state: tauri::State<'_, AppContext>,
) -> Result<Vec<StockAdjustmentDto>, ApiError> {
    list_stock_adjustments(&state).map_err(map_err)
}

#[tauri::command]
fn cmd_list_stock_movements(
    state: tauri::State<'_, AppContext>,
    filter: Option<MovementFilter>,
) -> Result<Vec<StockMovementDto>, ApiError> {
    list_stock_movements(&state, filter.unwrap_or_default()).map_err(map_err)
}

#[tauri::command]
fn cmd_create_stock_transfer(
    state: tauri::State<'_, AppContext>,
    input: CreateStockTransferInput,
) -> Result<StockTransferDto, ApiError> {
    create_stock_transfer(&state, input).map_err(map_err)
}

#[tauri::command]
fn cmd_transition_stock_transfer(
    state: tauri::State<'_, AppContext>,
    transfer_id: String,
    action: String,
) -> Result<StockTransferDto, ApiError> {
    transition_stock_transfer(&state, &transfer_id, &action).map_err(map_err)
}

#[tauri::command]
fn cmd_list_stock_transfers(
    state: tauri::State<'_, AppContext>,
) -> Result<Vec<StockTransferDto>, ApiError> {
    list_stock_transfers(&state).map_err(map_err)
}

#[tauri::command]
fn cmd_quarantine_batch(
    state: tauri::State<'_, AppContext>,
    batch_id: String,
    reason: String,
) -> Result<BatchDto, ApiError> {
    quarantine_batch(&state, &batch_id, &reason).map_err(map_err)
}

#[tauri::command]
fn cmd_restore_quarantined_batch(
    state: tauri::State<'_, AppContext>,
    batch_id: String,
    reason: String,
) -> Result<BatchDto, ApiError> {
    restore_quarantined_batch(&state, &batch_id, &reason).map_err(map_err)
}

#[tauri::command]
fn cmd_write_off_batch(
    state: tauri::State<'_, AppContext>,
    batch_id: String,
    branch_id: Option<String>,
    reason: String,
) -> Result<BatchDto, ApiError> {
    write_off_batch(&state, &batch_id, branch_id.as_deref(), &reason).map_err(map_err)
}

#[tauri::command]
fn cmd_get_inventory_valuation(
    state: tauri::State<'_, AppContext>,
    warning_days: Option<i64>,
) -> Result<InventoryValuationDto, ApiError> {
    get_inventory_valuation(&state, warning_days).map_err(map_err)
}

// --- Suppliers & Ledger ---
#[tauri::command]
fn cmd_list_suppliers(
    state: tauri::State<'_, AppContext>,
    filter: Option<SupplierFilter>,
) -> Result<Vec<SupplierDto>, ApiError> {
    list_suppliers(&state, filter.unwrap_or_default()).map_err(map_err)
}

#[tauri::command]
fn cmd_upsert_supplier(
    state: tauri::State<'_, AppContext>,
    input: UpsertSupplierInput,
) -> Result<SupplierDto, ApiError> {
    upsert_supplier(&state, input).map_err(map_err)
}

#[tauri::command]
fn cmd_set_supplier_active(
    state: tauri::State<'_, AppContext>,
    supplier_id: String,
    is_active: bool,
) -> Result<SupplierDto, ApiError> {
    set_supplier_active(&state, &supplier_id, is_active).map_err(map_err)
}

#[tauri::command]
fn cmd_delete_supplier(
    state: tauri::State<'_, AppContext>,
    supplier_id: String,
) -> Result<(), ApiError> {
    delete_supplier(&state, &supplier_id).map_err(map_err)
}

#[tauri::command]
fn cmd_list_supplier_ledger(
    state: tauri::State<'_, AppContext>,
    supplier_id: String,
) -> Result<Vec<SupplierLedgerEntryDto>, ApiError> {
    list_supplier_ledger(&state, &supplier_id).map_err(map_err)
}

#[tauri::command]
fn cmd_reconcile_supplier_ledger(
    state: tauri::State<'_, AppContext>,
    supplier_id: String,
) -> Result<SupplierLedgerReconciliationDto, ApiError> {
    reconcile_supplier_ledger(&state, &supplier_id).map_err(map_err)
}

#[tauri::command]
fn cmd_create_supplier_ledger_adjustment(
    state: tauri::State<'_, AppContext>,
    input: SupplierLedgerAdjustmentInput,
) -> Result<SupplierLedgerEntryDto, ApiError> {
    create_supplier_ledger_adjustment(&state, input).map_err(map_err)
}

// --- Purchasing: PO, GRN, Invoices, Payments, Returns ---
#[tauri::command]
fn cmd_list_purchase_orders(
    state: tauri::State<'_, AppContext>,
) -> Result<Vec<PurchaseOrderDto>, ApiError> {
    list_purchase_orders(&state).map_err(map_err)
}

#[tauri::command]
fn cmd_upsert_purchase_order(
    state: tauri::State<'_, AppContext>,
    input: UpsertPurchaseOrderInput,
) -> Result<PurchaseOrderDto, ApiError> {
    upsert_purchase_order(&state, input).map_err(map_err)
}

#[tauri::command]
fn cmd_submit_purchase_order(
    state: tauri::State<'_, AppContext>,
    po_id: String,
) -> Result<PurchaseOrderDto, ApiError> {
    submit_purchase_order(&state, &po_id).map_err(map_err)
}

#[tauri::command]
fn cmd_cancel_purchase_order(
    state: tauri::State<'_, AppContext>,
    po_id: String,
) -> Result<PurchaseOrderDto, ApiError> {
    cancel_purchase_order(&state, &po_id).map_err(map_err)
}

#[tauri::command]
fn cmd_receive_goods(
    state: tauri::State<'_, AppContext>,
    input: ReceiveGoodsInput,
) -> Result<GoodsReceiptDto, ApiError> {
    receive_goods(&state, input).map_err(map_err)
}

#[tauri::command]
fn cmd_list_goods_receipts(
    state: tauri::State<'_, AppContext>,
) -> Result<Vec<GoodsReceiptDto>, ApiError> {
    list_goods_receipts(&state).map_err(map_err)
}

#[tauri::command]
fn cmd_list_purchase_invoices(
    state: tauri::State<'_, AppContext>,
    supplier_id: Option<String>,
) -> Result<Vec<PurchaseInvoiceDto>, ApiError> {
    list_purchase_invoices(&state, supplier_id.as_deref()).map_err(map_err)
}

#[tauri::command]
fn cmd_create_invoice_from_grn(
    state: tauri::State<'_, AppContext>,
    grn_id: String,
    due_date: Option<String>,
) -> Result<PurchaseInvoiceDto, ApiError> {
    create_invoice_from_grn(&state, &grn_id, due_date.as_deref()).map_err(map_err)
}

#[tauri::command]
fn cmd_list_supplier_payments(
    state: tauri::State<'_, AppContext>,
    supplier_id: Option<String>,
) -> Result<Vec<SupplierPaymentDto>, ApiError> {
    list_supplier_payments(&state, supplier_id.as_deref()).map_err(map_err)
}

#[tauri::command]
fn cmd_record_supplier_payment(
    state: tauri::State<'_, AppContext>,
    input: RecordSupplierPaymentInput,
) -> Result<SupplierPaymentDto, ApiError> {
    record_supplier_payment(&state, input).map_err(map_err)
}

#[tauri::command]
fn cmd_reverse_supplier_payment(
    state: tauri::State<'_, AppContext>,
    payment_id: String,
    reason: String,
) -> Result<SupplierPaymentDto, ApiError> {
    reverse_supplier_payment(&state, &payment_id, &reason).map_err(map_err)
}

#[tauri::command]
fn cmd_list_purchase_returns(
    state: tauri::State<'_, AppContext>,
    supplier_id: Option<String>,
) -> Result<Vec<PurchaseReturnDto>, ApiError> {
    list_purchase_returns(&state, supplier_id.as_deref()).map_err(map_err)
}

#[tauri::command]
fn cmd_create_purchase_return(
    state: tauri::State<'_, AppContext>,
    input: CreatePurchaseReturnInput,
) -> Result<PurchaseReturnDto, ApiError> {
    create_purchase_return(&state, input).map_err(map_err)
}

// --- POS, Cash Sessions, Held Sales, Sales History, Returns & Receipts ---
#[tauri::command]
fn cmd_search_pos_medicines(
    state: tauri::State<'_, AppContext>,
    query: String,
    branch_id: Option<String>,
) -> Result<Vec<PosSearchMedicineDto>, ApiError> {
    search_pos_medicines(&state, &query, branch_id.as_deref()).map_err(map_err)
}

#[tauri::command]
fn cmd_lookup_pos_barcode(
    state: tauri::State<'_, AppContext>,
    barcode: String,
    branch_id: Option<String>,
) -> Result<PosSearchMedicineDto, ApiError> {
    lookup_pos_barcode(&state, &barcode, branch_id.as_deref()).map_err(map_err)
}

#[tauri::command]
fn cmd_list_pos_customers(
    state: tauri::State<'_, AppContext>,
) -> Result<Vec<PosCustomerDto>, ApiError> {
    list_pos_customers(&state).map_err(map_err)
}

#[tauri::command]
fn cmd_create_quick_customer(
    state: tauri::State<'_, AppContext>,
    name: String,
    phone: Option<String>,
    credit_limit_minor: i64,
) -> Result<PosCustomerDto, ApiError> {
    create_quick_customer(&state, &name, phone.as_deref(), credit_limit_minor).map_err(map_err)
}

#[tauri::command]
fn cmd_list_cash_registers(
    state: tauri::State<'_, AppContext>,
) -> Result<Vec<CashRegisterDto>, ApiError> {
    list_cash_registers(&state).map_err(map_err)
}

#[tauri::command]
fn cmd_list_cash_sessions(
    state: tauri::State<'_, AppContext>,
) -> Result<Vec<CashSessionDto>, ApiError> {
    list_cash_sessions(&state).map_err(map_err)
}

#[tauri::command]
fn cmd_get_active_cash_session(
    state: tauri::State<'_, AppContext>,
) -> Result<Option<CashSessionDto>, ApiError> {
    get_active_cash_session(&state).map_err(map_err)
}

#[tauri::command]
fn cmd_open_cash_session(
    state: tauri::State<'_, AppContext>,
    register_id: Option<String>,
    opening_cash_minor: i64,
    notes: Option<String>,
) -> Result<CashSessionDto, ApiError> {
    open_cash_session(&state, register_id.as_deref(), opening_cash_minor, notes.as_deref())
        .map_err(map_err)
}

#[tauri::command]
fn cmd_close_cash_session(
    state: tauri::State<'_, AppContext>,
    session_id: String,
    counted_cash_minor: i64,
    notes: Option<String>,
) -> Result<CashSessionDto, ApiError> {
    close_cash_session(&state, &session_id, counted_cash_minor, notes.as_deref()).map_err(map_err)
}

#[tauri::command]
fn cmd_hold_sale(
    state: tauri::State<'_, AppContext>,
    input: HoldSaleInput,
) -> Result<HeldSaleDto, ApiError> {
    hold_sale(&state, input).map_err(map_err)
}

#[tauri::command]
fn cmd_list_held_sales(state: tauri::State<'_, AppContext>) -> Result<Vec<HeldSaleDto>, ApiError> {
    list_held_sales(&state).map_err(map_err)
}

#[tauri::command]
fn cmd_resume_held_sale(
    state: tauri::State<'_, AppContext>,
    held_id: String,
) -> Result<ResumedHeldSaleDto, ApiError> {
    resume_held_sale(&state, &held_id).map_err(map_err)
}

#[tauri::command]
fn cmd_cancel_held_sale(
    state: tauri::State<'_, AppContext>,
    held_id: String,
    reason: String,
) -> Result<(), ApiError> {
    cancel_held_sale(&state, &held_id, &reason).map_err(map_err)
}

#[tauri::command]
fn cmd_checkout_sale(
    state: tauri::State<'_, AppContext>,
    input: CheckoutSaleInput,
) -> Result<SaleDto, ApiError> {
    checkout_sale(&state, input).map_err(map_err)
}

#[tauri::command]
fn cmd_list_sales(
    state: tauri::State<'_, AppContext>,
    filter: Option<SalesHistoryFilter>,
) -> Result<Vec<SaleDto>, ApiError> {
    list_sales(&state, filter.unwrap_or_default()).map_err(map_err)
}

#[tauri::command]
fn cmd_get_sale_detail(
    state: tauri::State<'_, AppContext>,
    sale_id: String,
) -> Result<SaleDto, ApiError> {
    get_sale_detail(&state, &sale_id).map_err(map_err)
}

#[tauri::command]
fn cmd_create_sales_return(
    state: tauri::State<'_, AppContext>,
    input: CreateSalesReturnInput,
) -> Result<SalesReturnDto, ApiError> {
    create_sales_return(&state, input).map_err(map_err)
}

#[tauri::command]
fn cmd_list_sales_returns(
    state: tauri::State<'_, AppContext>,
    original_sale_id: Option<String>,
) -> Result<Vec<SalesReturnDto>, ApiError> {
    list_sales_returns(&state, original_sale_id.as_deref()).map_err(map_err)
}

#[tauri::command]
fn cmd_get_sale_receipt(
    state: tauri::State<'_, AppContext>,
    sale_id: String,
    format_override: Option<String>,
) -> Result<ReceiptPayloadDto, ApiError> {
    get_sale_receipt(&state, &sale_id, format_override.as_deref()).map_err(map_err)
}

#[tauri::command]
fn cmd_reprint_sale_receipt(
    state: tauri::State<'_, AppContext>,
    sale_id: String,
    format_override: Option<String>,
) -> Result<ReceiptPayloadDto, ApiError> {
    reprint_sale_receipt(&state, &sale_id, format_override.as_deref()).map_err(map_err)
}

#[tauri::command]
fn cmd_list_customers(
    state: tauri::State<'_, AppContext>,
    filter: Option<CustomerFilter>,
) -> Result<Vec<CustomerDto>, ApiError> {
    list_customers(&state, filter).map_err(map_err)
}

#[tauri::command]
fn cmd_upsert_customer(
    state: tauri::State<'_, AppContext>,
    input: UpsertCustomerInput,
) -> Result<CustomerDto, ApiError> {
    upsert_customer(&state, input).map_err(map_err)
}

#[tauri::command]
fn cmd_set_customer_active(
    state: tauri::State<'_, AppContext>,
    customer_id: String,
    is_active: bool,
) -> Result<CustomerDto, ApiError> {
    set_customer_active(&state, &customer_id, is_active).map_err(map_err)
}

#[tauri::command]
fn cmd_delete_customer(
    state: tauri::State<'_, AppContext>,
    customer_id: String,
) -> Result<(), ApiError> {
    delete_customer(&state, &customer_id).map_err(map_err)
}

#[tauri::command]
fn cmd_get_customer_detail(
    state: tauri::State<'_, AppContext>,
    customer_id: String,
) -> Result<CustomerDetailDto, ApiError> {
    get_customer_detail(&state, &customer_id).map_err(map_err)
}

#[tauri::command]
fn cmd_collect_customer_payment(
    state: tauri::State<'_, AppContext>,
    input: CollectCustomerPaymentInput,
) -> Result<CustomerPaymentDto, ApiError> {
    collect_customer_payment(&state, input).map_err(map_err)
}

#[tauri::command]
fn cmd_reverse_customer_payment(
    state: tauri::State<'_, AppContext>,
    payment_id: String,
    reason: String,
) -> Result<CustomerPaymentDto, ApiError> {
    reverse_customer_payment(&state, &payment_id, &reason).map_err(map_err)
}

#[tauri::command]
fn cmd_adjust_customer_ledger(
    state: tauri::State<'_, AppContext>,
    input: CustomerLedgerAdjustmentInput,
) -> Result<CustomerLedgerEntryDto, ApiError> {
    adjust_customer_ledger(&state, input).map_err(map_err)
}

#[tauri::command]
fn cmd_get_customer_statement(
    state: tauri::State<'_, AppContext>,
    customer_id: String,
    date_from: Option<String>,
    date_to: Option<String>,
) -> Result<CustomerStatementDto, ApiError> {
    get_customer_statement(&state, &customer_id, date_from.as_deref(), date_to.as_deref())
        .map_err(map_err)
}

#[tauri::command]
fn cmd_reconcile_customer_ledger(
    state: tauri::State<'_, AppContext>,
    customer_id: String,
) -> Result<CustomerLedgerReconciliationDto, ApiError> {
    reconcile_customer_ledger(&state, &customer_id).map_err(map_err)
}

#[tauri::command]
fn cmd_list_prescriptions(
    state: tauri::State<'_, AppContext>,
    filter: Option<PrescriptionFilter>,
) -> Result<Vec<PrescriptionDto>, ApiError> {
    list_prescriptions(&state, filter).map_err(map_err)
}

#[tauri::command]
fn cmd_get_prescription_detail(
    state: tauri::State<'_, AppContext>,
    id: String,
) -> Result<PrescriptionDetailDto, ApiError> {
    get_prescription_detail(&state, &id).map_err(map_err)
}

#[tauri::command]
fn cmd_create_prescription(
    state: tauri::State<'_, AppContext>,
    input: CreatePrescriptionInput,
) -> Result<PrescriptionDto, ApiError> {
    create_prescription(&state, input).map_err(map_err)
}

#[tauri::command]
fn cmd_amend_prescription(
    state: tauri::State<'_, AppContext>,
    input: AmendPrescriptionInput,
) -> Result<PrescriptionDto, ApiError> {
    amend_prescription(&state, input).map_err(map_err)
}

#[tauri::command]
fn cmd_verify_prescription(
    state: tauri::State<'_, AppContext>,
    prescription_id: String,
    notes: Option<String>,
) -> Result<PrescriptionDto, ApiError> {
    verify_prescription(&state, &prescription_id, notes.as_deref()).map_err(map_err)
}

#[tauri::command]
fn cmd_cancel_prescription(
    state: tauri::State<'_, AppContext>,
    prescription_id: String,
    reason: String,
) -> Result<PrescriptionDto, ApiError> {
    cancel_prescription(&state, &prescription_id, &reason).map_err(map_err)
}

#[tauri::command]
fn cmd_attach_prescription_file(
    state: tauri::State<'_, AppContext>,
    prescription_id: String,
    original_filename: String,
    mime_type: String,
    bytes: Vec<u8>,
) -> Result<PrescriptionAttachmentDto, ApiError> {
    attach_prescription_file(&state, &prescription_id, &original_filename, &mime_type, bytes)
        .map_err(map_err)
}

#[tauri::command]
fn cmd_read_prescription_attachment(
    state: tauri::State<'_, AppContext>,
    attachment_id: String,
) -> Result<(PrescriptionAttachmentDto, Vec<u8>), ApiError> {
    read_prescription_attachment(&state, &attachment_id).map_err(map_err)
}

#[tauri::command]
fn cmd_list_accounts(state: tauri::State<'_, AppContext>) -> Result<Vec<AccountDto>, ApiError> {
    list_accounts(&state).map_err(map_err)
}

#[tauri::command]
fn cmd_create_account(
    state: tauri::State<'_, AppContext>,
    input: CreateAccountInput,
) -> Result<AccountDto, ApiError> {
    create_account(&state, input).map_err(map_err)
}

#[tauri::command]
fn cmd_list_accounting_periods(
    state: tauri::State<'_, AppContext>,
) -> Result<Vec<AccountingPeriodDto>, ApiError> {
    list_accounting_periods(&state).map_err(map_err)
}

#[tauri::command]
fn cmd_create_accounting_period(
    state: tauri::State<'_, AppContext>,
    input: CreateAccountingPeriodInput,
) -> Result<AccountingPeriodDto, ApiError> {
    create_accounting_period(&state, input).map_err(map_err)
}

#[tauri::command]
fn cmd_close_accounting_period(
    state: tauri::State<'_, AppContext>,
    period_id: String,
    notes: Option<String>,
) -> Result<AccountingPeriodDto, ApiError> {
    close_accounting_period(&state, &period_id, notes.as_deref()).map_err(map_err)
}

#[tauri::command]
fn cmd_reopen_accounting_period(
    state: tauri::State<'_, AppContext>,
    period_id: String,
    reason: String,
) -> Result<AccountingPeriodDto, ApiError> {
    reopen_accounting_period(&state, &period_id, &reason).map_err(map_err)
}

#[tauri::command]
fn cmd_list_journal_entries(
    state: tauri::State<'_, AppContext>,
) -> Result<Vec<JournalEntryDto>, ApiError> {
    list_journal_entries(&state).map_err(map_err)
}

#[tauri::command]
fn cmd_create_journal_entry(
    state: tauri::State<'_, AppContext>,
    input: CreateJournalEntryInput,
) -> Result<JournalEntryDto, ApiError> {
    create_journal_entry(&state, input).map_err(map_err)
}

#[tauri::command]
fn cmd_post_journal_entry(
    state: tauri::State<'_, AppContext>,
    journal_id: String,
) -> Result<JournalEntryDto, ApiError> {
    post_journal_entry(&state, &journal_id).map_err(map_err)
}

#[tauri::command]
fn cmd_reverse_journal_entry(
    state: tauri::State<'_, AppContext>,
    journal_id: String,
    reason: String,
) -> Result<JournalEntryDto, ApiError> {
    reverse_journal_entry(&state, &journal_id, &reason).map_err(map_err)
}

#[tauri::command]
fn cmd_list_expense_categories(
    state: tauri::State<'_, AppContext>,
) -> Result<Vec<ExpenseCategoryDto>, ApiError> {
    list_expense_categories(&state).map_err(map_err)
}

#[tauri::command]
fn cmd_list_expenses(state: tauri::State<'_, AppContext>) -> Result<Vec<ExpenseDto>, ApiError> {
    list_expenses(&state).map_err(map_err)
}

#[tauri::command]
fn cmd_create_expense(
    state: tauri::State<'_, AppContext>,
    input: CreateExpenseInput,
) -> Result<ExpenseDto, ApiError> {
    create_expense(&state, input).map_err(map_err)
}

#[tauri::command]
fn cmd_approve_expense(
    state: tauri::State<'_, AppContext>,
    expense_id: String,
) -> Result<ExpenseDto, ApiError> {
    approve_expense(&state, &expense_id).map_err(map_err)
}

#[tauri::command]
fn cmd_reverse_expense(
    state: tauri::State<'_, AppContext>,
    expense_id: String,
    reason: String,
) -> Result<ExpenseDto, ApiError> {
    reverse_expense(&state, &expense_id, &reason).map_err(map_err)
}

#[tauri::command]
fn cmd_get_trial_balance(
    state: tauri::State<'_, AppContext>,
    date_from: Option<String>,
    date_to: Option<String>,
) -> Result<TrialBalanceDto, ApiError> {
    get_trial_balance(&state, date_from.as_deref(), date_to.as_deref()).map_err(map_err)
}

#[tauri::command]
fn cmd_get_profit_and_loss(
    state: tauri::State<'_, AppContext>,
    date_from: Option<String>,
    date_to: Option<String>,
) -> Result<ProfitAndLossDto, ApiError> {
    get_profit_and_loss(&state, date_from.as_deref(), date_to.as_deref()).map_err(map_err)
}

#[tauri::command]
fn cmd_get_balance_sheet(
    state: tauri::State<'_, AppContext>,
    as_of_date: Option<String>,
) -> Result<BalanceSheetDto, ApiError> {
    get_balance_sheet(&state, as_of_date.as_deref()).map_err(map_err)
}

#[tauri::command]
fn cmd_get_general_ledger(
    state: tauri::State<'_, AppContext>,
    account_id: String,
    date_from: Option<String>,
    date_to: Option<String>,
) -> Result<Vec<GeneralLedgerRowDto>, ApiError> {
    get_general_ledger(&state, &account_id, date_from.as_deref(), date_to.as_deref())
        .map_err(map_err)
}

#[tauri::command]
fn cmd_get_ar_aging(
    state: tauri::State<'_, AppContext>,
    as_of_date: Option<String>,
) -> Result<ArAgingReportDto, ApiError> {
    get_ar_aging(&state, as_of_date.as_deref()).map_err(map_err)
}

#[tauri::command]
fn cmd_get_ap_summary(
    state: tauri::State<'_, AppContext>,
) -> Result<ApSummaryReportDto, ApiError> {
    get_ap_summary(&state).map_err(map_err)
}

#[tauri::command]
fn cmd_get_cash_and_bank_summary(
    state: tauri::State<'_, AppContext>,
    date_from: Option<String>,
    date_to: Option<String>,
) -> Result<CashBankSummaryDto, ApiError> {
    get_cash_and_bank_summary(&state, date_from.as_deref(), date_to.as_deref()).map_err(map_err)
}

#[tauri::command]
fn cmd_get_dashboard_summary(
    state: tauri::State<'_, AppContext>,
    filter: Option<DashboardFilter>,
) -> Result<DashboardSummaryDto, ApiError> {
    get_dashboard_summary(&state, filter).map_err(map_err)
}

#[tauri::command]
fn cmd_run_report(
    state: tauri::State<'_, AppContext>,
    query: ReportQuery,
) -> Result<ReportResultDto, ApiError> {
    run_report(&state, query).map_err(map_err)
}

#[tauri::command]
fn cmd_export_report(
    state: tauri::State<'_, AppContext>,
    query: ReportQuery,
    format: String,
) -> Result<ExportFileResultDto, ApiError> {
    export_report(&state, query, &format).map_err(map_err)
}

#[tauri::command]
fn cmd_get_accounting_reconciliation(
    state: tauri::State<'_, AppContext>,
) -> Result<AccountingReconciliationDto, ApiError> {
    get_accounting_reconciliation(&state).map_err(map_err)
}

#[tauri::command]
fn cmd_get_all_settings(state: tauri::State<'_, AppContext>) -> Result<FullSettingsDto, ApiError> {
    get_all_settings(&state).map_err(map_err)
}

#[tauri::command]
fn cmd_update_pharmacy_profile(
    state: tauri::State<'_, AppContext>,
    input: UpdatePharmacyProfileInput,
) -> Result<FullSettingsDto, ApiError> {
    update_pharmacy_profile(&state, input).map_err(map_err)
}

#[tauri::command]
fn cmd_update_localization_settings(
    state: tauri::State<'_, AppContext>,
    input: UpdateLocalizationInput,
) -> Result<FullSettingsDto, ApiError> {
    update_localization_settings(&state, input).map_err(map_err)
}

#[tauri::command]
fn cmd_upsert_tax_rate(
    state: tauri::State<'_, AppContext>,
    input: UpsertTaxRateInput,
) -> Result<FullSettingsDto, ApiError> {
    upsert_tax_rate(&state, input).map_err(map_err)
}

#[tauri::command]
fn cmd_update_inventory_settings(
    state: tauri::State<'_, AppContext>,
    input: UpdateInventorySettingsInput,
) -> Result<FullSettingsDto, ApiError> {
    update_inventory_settings(&state, input).map_err(map_err)
}

#[tauri::command]
fn cmd_update_pos_settings(
    state: tauri::State<'_, AppContext>,
    input: UpdatePosSettingsInput,
) -> Result<FullSettingsDto, ApiError> {
    update_pos_settings(&state, input).map_err(map_err)
}

#[tauri::command]
fn cmd_update_printer_settings(
    state: tauri::State<'_, AppContext>,
    input: UpdatePrinterSettingsInput,
) -> Result<FullSettingsDto, ApiError> {
    update_printer_settings(&state, input).map_err(map_err)
}

#[tauri::command]
fn cmd_update_security_and_backup_settings(
    state: tauri::State<'_, AppContext>,
    input: UpdateSecurityBackupInput,
) -> Result<FullSettingsDto, ApiError> {
    update_security_and_backup_settings(&state, input).map_err(map_err)
}

#[tauri::command]
fn cmd_list_audit_logs(
    state: tauri::State<'_, AppContext>,
    filter: Option<AuditLogFilter>,
) -> Result<AuditLogPageDto, ApiError> {
    list_audit_logs(&state, filter).map_err(map_err)
}

#[tauri::command]
fn cmd_verify_audit_chain(
    state: tauri::State<'_, AppContext>,
) -> Result<AuditChainVerificationDto, ApiError> {
    verify_audit_chain(&state).map_err(map_err)
}

#[tauri::command]
fn cmd_export_audit_logs_csv(
    state: tauri::State<'_, AppContext>,
    filter: Option<AuditLogFilter>,
) -> Result<AuditExportResultDto, ApiError> {
    export_audit_logs_csv(&state, filter.unwrap_or_default()).map_err(map_err)
}

#[tauri::command]
fn cmd_get_backup_overview(
    state: tauri::State<'_, AppContext>,
) -> Result<BackupOverviewDto, ApiError> {
    get_backup_overview(&state).map_err(map_err)
}

#[tauri::command]
fn cmd_create_backup(
    state: tauri::State<'_, AppContext>,
    input: Option<CreateBackupInput>,
) -> Result<BackupRecordDto, ApiError> {
    create_backup(&state, input).map_err(map_err)
}

#[tauri::command]
fn cmd_verify_backup_file(
    state: tauri::State<'_, AppContext>,
    backup_path: String,
    manifest_path: Option<String>,
) -> Result<BackupVerificationDto, ApiError> {
    verify_backup_file(&state, &backup_path, manifest_path.as_deref()).map_err(map_err)
}

#[tauri::command]
fn cmd_restore_backup(
    state: tauri::State<'_, AppContext>,
    input: RestoreBackupInput,
) -> Result<RestoreResultDto, ApiError> {
    restore_backup(&state, input).map_err(map_err)
}

#[tauri::command]
fn cmd_preview_retention_prune(
    state: tauri::State<'_, AppContext>,
) -> Result<RetentionPrunePreviewDto, ApiError> {
    preview_retention_prune(&state).map_err(map_err)
}

#[tauri::command]
fn cmd_prune_backups(state: tauri::State<'_, AppContext>) -> Result<usize, ApiError> {
    prune_backups(&state).map_err(map_err)
}

#[tauri::command]
fn cmd_delete_backup(
    state: tauri::State<'_, AppContext>,
    backup_id: String,
) -> Result<(), ApiError> {
    delete_backup(&state, &backup_id).map_err(map_err)
}

#[tauri::command]
fn cmd_run_auto_backup_on_close(
    state: tauri::State<'_, AppContext>,
) -> Result<Option<BackupRecordDto>, ApiError> {
    run_auto_backup_on_close(&state).map_err(map_err)
}

#[tauri::command]
fn cmd_list_employees(
    state: tauri::State<'_, AppContext>,
) -> Result<EmployeesDirectoryDto, ApiError> {
    list_employees(&state).map_err(map_err)
}

#[tauri::command]
fn cmd_upsert_employee(
    state: tauri::State<'_, AppContext>,
    input: UpsertEmployeeInput,
) -> Result<EmployeeDto, ApiError> {
    upsert_employee(&state, input).map_err(map_err)
}

#[tauri::command]
fn cmd_reset_employee_password(
    state: tauri::State<'_, AppContext>,
    user_id: String,
    new_password: String,
) -> Result<(), ApiError> {
    reset_employee_password(&state, &user_id, &new_password).map_err(map_err)
}

#[tauri::command]
fn cmd_unlock_employee(
    state: tauri::State<'_, AppContext>,
    user_id: String,
) -> Result<EmployeeDto, ApiError> {
    unlock_employee(&state, &user_id).map_err(map_err)
}

#[tauri::command]
fn cmd_get_record_retention_years(state: tauri::State<'_, AppContext>) -> Result<i64, ApiError> {
    get_record_retention_years(&state).map_err(map_err)
}

#[tauri::command]
fn cmd_save_record_retention_years(
    state: tauri::State<'_, AppContext>,
    years: i64,
) -> Result<i64, ApiError> {
    save_record_retention_years(&state, years).map_err(map_err)
}

#[tauri::command]
fn cmd_detect_hardware_devices(
    state: tauri::State<'_, AppContext>,
) -> Result<HardwareDetectionDto, ApiError> {
    detect_hardware_devices(&state).map_err(map_err)
}

#[tauri::command]
fn cmd_get_daily_email_settings(
    state: tauri::State<'_, AppContext>,
) -> Result<DailyEmailSettingsDto, ApiError> {
    get_daily_email_settings(&state).map_err(map_err)
}

#[tauri::command]
fn cmd_save_daily_email_settings(
    state: tauri::State<'_, AppContext>,
    payload: SaveDailyEmailSettingsInput,
) -> Result<DailyEmailSettingsDto, ApiError> {
    save_daily_email_settings(&state, payload).map_err(map_err)
}

#[tauri::command]
fn cmd_send_daily_sales_email(
    state: tauri::State<'_, AppContext>,
    target_date: Option<String>,
) -> Result<String, ApiError> {
    send_daily_sales_email(&state, target_date).map_err(map_err)
}

#[tauri::command]
fn cmd_auto_send_daily_email_if_due(
    state: tauri::State<'_, AppContext>,
) -> Result<Option<String>, ApiError> {
    auto_send_daily_email_if_due(&state).map_err(map_err)
}

#[tauri::command]
fn cmd_print_receipt_escpos(
    state: tauri::State<'_, AppContext>,
    sale_id: String,
    printer_name: Option<String>,
    open_drawer: Option<bool>,
) -> Result<EscPosPrintResultDto, ApiError> {
    print_receipt_escpos(
        &state,
        &sale_id,
        printer_name.as_deref(),
        open_drawer.unwrap_or(false),
    )
    .map_err(map_err)
}

#[tauri::command]
fn cmd_get_license_status(
    state: tauri::State<'_, AppContext>,
) -> Result<LicenseStatusDto, ApiError> {
    get_license_status(&state).map_err(map_err)
}

#[tauri::command]
fn cmd_activate_license_key(
    state: tauri::State<'_, AppContext>,
    license_key: String,
) -> Result<LicenseStatusDto, ApiError> {
    activate_license_key(&state, &license_key).map_err(map_err)
}

#[tauri::command]
fn cmd_get_reference_catalog_stats(
    state: tauri::State<'_, AppContext>,
) -> Result<ReferenceCatalogStatsDto, ApiError> {
    get_reference_catalog_stats(&state).map_err(map_err)
}

#[tauri::command]
fn cmd_import_reference_csv(
    state: tauri::State<'_, AppContext>,
    csv_content: String,
    replace_existing: bool,
) -> Result<ReferenceImportSummaryDto, ApiError> {
    import_reference_csv(&state, &csv_content, replace_existing).map_err(map_err)
}

#[tauri::command]
fn cmd_search_reference_medicines(
    state: tauri::State<'_, AppContext>,
    query: String,
) -> Result<Vec<ReferenceMedicineDto>, ApiError> {
    search_reference_medicines(&state, &query).map_err(map_err)
}

#[tauri::command]
fn cmd_clear_reference_catalog(
    state: tauri::State<'_, AppContext>,
) -> Result<usize, ApiError> {
    clear_reference_catalog(&state).map_err(map_err)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(|app| {
            let data_dir = app
                .path()
                .app_local_data_dir()
                .map_err(|e| Box::<dyn std::error::Error>::from(e.to_string()))?;
            let ctx = AppContext::open(data_dir)
                .map_err(|e| Box::<dyn std::error::Error>::from(e.to_string()))?;
            app.manage(ctx);
            let handle = app.handle().clone();
            std::thread::spawn(move || {
                let state = handle.state::<AppContext>();
                let _ = auto_import_bundled_reference_csv_if_empty(&state);
            });
            Ok(())
        })
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { .. } = event {
                let state = window.app_handle().state::<AppContext>();
                let _ = run_auto_backup_on_close(&state);
            }
        })
        .invoke_handler(tauri::generate_handler![
            cmd_get_bootstrap_state,
            cmd_initialize_setup,
            cmd_login,
            cmd_logout,
            cmd_lock_session,
            cmd_unlock_session,
            cmd_get_system_health,
            cmd_list_categories,
            cmd_upsert_category,
            cmd_list_manufacturers,
            cmd_upsert_manufacturer,
            cmd_list_generics,
            cmd_upsert_generic,
            cmd_list_units,
            cmd_upsert_unit,
            cmd_delete_taxonomy_record,
            cmd_list_tax_rates,
            cmd_list_branches,
            cmd_list_medicines,
            cmd_get_medicine,
            cmd_upsert_medicine,
            cmd_set_medicine_active,
            cmd_export_medicines_csv,
            cmd_preview_medicine_csv,
            cmd_commit_medicine_csv,
            cmd_list_batches,
            cmd_create_batch,
            cmd_update_batch,
            cmd_get_fefo_suggestions,
            cmd_create_stock_adjustment,
            cmd_list_stock_adjustments,
            cmd_list_stock_movements,
            cmd_create_stock_transfer,
            cmd_transition_stock_transfer,
            cmd_list_stock_transfers,
            cmd_quarantine_batch,
            cmd_restore_quarantined_batch,
            cmd_write_off_batch,
            cmd_get_inventory_valuation,
            cmd_list_suppliers,
            cmd_upsert_supplier,
            cmd_set_supplier_active,
            cmd_delete_supplier,
            cmd_list_supplier_ledger,
            cmd_reconcile_supplier_ledger,
            cmd_create_supplier_ledger_adjustment,
            cmd_list_purchase_orders,
            cmd_upsert_purchase_order,
            cmd_submit_purchase_order,
            cmd_cancel_purchase_order,
            cmd_receive_goods,
            cmd_list_goods_receipts,
            cmd_list_purchase_invoices,
            cmd_create_invoice_from_grn,
            cmd_list_supplier_payments,
            cmd_record_supplier_payment,
            cmd_reverse_supplier_payment,
            cmd_list_purchase_returns,
            cmd_create_purchase_return,
            cmd_search_pos_medicines,
            cmd_lookup_pos_barcode,
            cmd_list_pos_customers,
            cmd_create_quick_customer,
            cmd_list_cash_registers,
            cmd_list_cash_sessions,
            cmd_get_active_cash_session,
            cmd_open_cash_session,
            cmd_close_cash_session,
            cmd_hold_sale,
            cmd_list_held_sales,
            cmd_resume_held_sale,
            cmd_cancel_held_sale,
            cmd_checkout_sale,
            cmd_list_sales,
            cmd_get_sale_detail,
            cmd_create_sales_return,
            cmd_list_sales_returns,
            cmd_get_sale_receipt,
            cmd_reprint_sale_receipt,
            cmd_list_customers,
            cmd_upsert_customer,
            cmd_set_customer_active,
            cmd_delete_customer,
            cmd_get_customer_detail,
            cmd_collect_customer_payment,
            cmd_reverse_customer_payment,
            cmd_adjust_customer_ledger,
            cmd_get_customer_statement,
            cmd_reconcile_customer_ledger,
            cmd_list_prescriptions,
            cmd_get_prescription_detail,
            cmd_create_prescription,
            cmd_amend_prescription,
            cmd_verify_prescription,
            cmd_cancel_prescription,
            cmd_attach_prescription_file,
            cmd_read_prescription_attachment,
            cmd_list_accounts,
            cmd_create_account,
            cmd_list_accounting_periods,
            cmd_create_accounting_period,
            cmd_close_accounting_period,
            cmd_reopen_accounting_period,
            cmd_list_journal_entries,
            cmd_create_journal_entry,
            cmd_post_journal_entry,
            cmd_reverse_journal_entry,
            cmd_list_expense_categories,
            cmd_list_expenses,
            cmd_create_expense,
            cmd_approve_expense,
            cmd_reverse_expense,
            cmd_get_trial_balance,
            cmd_get_profit_and_loss,
            cmd_get_balance_sheet,
            cmd_get_general_ledger,
            cmd_get_ar_aging,
            cmd_get_ap_summary,
            cmd_get_cash_and_bank_summary,
            cmd_get_dashboard_summary,
            cmd_run_report,
            cmd_export_report,
            cmd_get_accounting_reconciliation,
            cmd_get_all_settings,
            cmd_update_pharmacy_profile,
            cmd_update_localization_settings,
            cmd_upsert_tax_rate,
            cmd_update_inventory_settings,
            cmd_update_pos_settings,
            cmd_update_printer_settings,
            cmd_update_security_and_backup_settings,
            cmd_list_audit_logs,
            cmd_verify_audit_chain,
            cmd_export_audit_logs_csv,
            cmd_get_backup_overview,
            cmd_create_backup,
            cmd_verify_backup_file,
            cmd_restore_backup,
            cmd_preview_retention_prune,
            cmd_prune_backups,
            cmd_delete_backup,
            cmd_run_auto_backup_on_close,
            cmd_list_employees,
            cmd_upsert_employee,
            cmd_reset_employee_password,
            cmd_unlock_employee,
            cmd_get_record_retention_years,
            cmd_save_record_retention_years,
            cmd_detect_hardware_devices,
            cmd_get_daily_email_settings,
            cmd_save_daily_email_settings,
            cmd_send_daily_sales_email,
            cmd_auto_send_daily_email_if_due,
            cmd_print_receipt_escpos,
            cmd_get_license_status,
            cmd_activate_license_key,
            cmd_get_reference_catalog_stats,
            cmd_import_reference_csv,
            cmd_search_reference_medicines,
            cmd_clear_reference_catalog,
        ])
        .run(tauri::generate_context!())
        .expect("error while running PharmaDesk application");
}
