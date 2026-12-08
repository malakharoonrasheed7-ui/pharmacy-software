import { invoke } from "@tauri-apps/api/core";
import type {
  ApiErrorPayload,
  BootstrapState,
  InitializeSetupInput,
  LoginInput,
  SessionUser,
  SystemHealth,
} from "@/types/core";
import type {
  EmployeeRecord,
  EmployeesDirectory,
  UpsertEmployeeInput,
} from "@/types/employees";
import type {
  EscPosPrintResult,
  HardwareDetection,
  LicenseStatus,
} from "@/types/hardware";
import type {
  ReferenceCatalogStats,
  ReferenceImportSummary,
  ReferenceMedicine,
} from "@/types/reference";
import type {
  Account,
  AccountingPeriod,
  ApSummaryReport,
  ArAgingReport,
  BalanceSheet,
  CashBankSummary,
  Expense,
  ExpenseCategory,
  GeneralLedgerRow,
  JournalEntry,
  ProfitAndLoss,
  TrialBalance,
} from "@/types/accounting";
import type {
  Customer,
  CustomerDetail,
  CustomerLedgerEntry,
  CustomerLedgerReconciliation,
  CustomerPayment,
  CustomerStatement,
} from "@/types/customers";
import type {
  Prescription,
  PrescriptionAttachment,
  PrescriptionDetail,
  PrescriptionItemInput,
} from "@/types/prescriptions";
import type {
  AccountingReconciliation,
  DashboardSummary,
  ExportFileResult,
  FullSettings,
  ReportResult,
} from "@/types/phase7";
import type {
  AuditChainVerification,
  AuditExportResult,
  AuditLogPage,
  BackupOverview,
  BackupRecord,
  BackupVerification,
  RestoreResult,
  RetentionPrunePreview,
} from "@/types/phase8";
import type {
  Batch,
  BatchFilter,
  Branch,
  Category,
  CreateBatchInput,
  CsvImportPreview,
  CsvImportSummary,
  CsvMedicineRow,
  GenericMedicine,
  InventoryValuation,
  Manufacturer,
  Medicine,
  MedicineFilter,
  MedicineUnit,
  StockAdjustment,
  StockMovement,
  StockTransfer,
  TaxRate,
  UpsertMedicineInput,
} from "@/types/inventory";
import type {
  GoodsReceipt,
  PurchaseInvoice,
  PurchaseOrder,
  PurchaseReturn,
  Supplier,
  SupplierLedgerEntry,
  SupplierLedgerReconciliation,
  SupplierPayment,
} from "@/types/purchasing";
import type {
  CashSession,
  CheckoutItemPayload,
  CheckoutPaymentPayload,
  HeldSale,
  PosCustomer,
  PosSearchMedicine,
  ReceiptPayload,
  ResumedHeldSale,
  Sale,
  SalesReturn,
} from "@/types/pos";

export class IpcError extends Error {
  readonly code: string;

  constructor(code: string, message: string) {
    super(message);
    this.code = code;
    this.name = "IpcError";
  }
}

function normalizeError(err: unknown): IpcError {
  if (err && typeof err === "object" && "message" in err) {
    const payload = err as Partial<ApiErrorPayload>;
    return new IpcError(
      payload.code ?? "UNKNOWN_ERROR",
      payload.message ?? "Unexpected backend error"
    );
  }
  if (typeof err === "string") {
    return new IpcError("BACKEND_ERROR", err);
  }
  return new IpcError("UNKNOWN_ERROR", "Unexpected error communicating with local database");
}

async function callIpc<T>(command: string, args?: Record<string, unknown>): Promise<T> {
  try {
    return await invoke<T>(command, args);
  } catch (err) {
    throw normalizeError(err);
  }
}

export const authApi = {
  getBootstrapState: () => callIpc<BootstrapState>("cmd_get_bootstrap_state"),
  initializeSetup: (input: InitializeSetupInput) =>
    callIpc<BootstrapState>("cmd_initialize_setup", { input }),
  login: (input: LoginInput) => callIpc<SessionUser>("cmd_login", { input }),
  logout: () => callIpc<void>("cmd_logout"),
  lockSession: () => callIpc<SessionUser>("cmd_lock_session"),
  unlockSession: (password: string) =>
    callIpc<SessionUser>("cmd_unlock_session", { password }),
  getSystemHealth: () => callIpc<SystemHealth>("cmd_get_system_health"),
};

export const taxonomyApi = {
  listCategories: () => callIpc<Category[]>("cmd_list_categories"),
  upsertCategory: (input: {
    id?: string;
    name: string;
    description?: string;
    isActive?: boolean;
  }) => callIpc<Category>("cmd_upsert_category", { input }),

  listManufacturers: () => callIpc<Manufacturer[]>("cmd_list_manufacturers"),
  upsertManufacturer: (input: {
    id?: string;
    name: string;
    country?: string;
    contactInfo?: string;
    address?: string;
    isActive?: boolean;
  }) => callIpc<Manufacturer>("cmd_upsert_manufacturer", { input }),

  listGenerics: () => callIpc<GenericMedicine[]>("cmd_list_generics"),
  upsertGeneric: (input: {
    id?: string;
    name: string;
    therapeuticClass?: string;
    description?: string;
    isActive?: boolean;
  }) => callIpc<GenericMedicine>("cmd_upsert_generic", { input }),

  listUnits: () => callIpc<MedicineUnit[]>("cmd_list_units"),
  upsertUnit: (input: {
    id?: string;
    name: string;
    abbreviation: string;
    conversionFactor: number;
    isActive?: boolean;
  }) => callIpc<MedicineUnit>("cmd_upsert_unit", { input }),

  deleteRecord: (kind: "category" | "manufacturer" | "generic" | "unit", id: string) =>
    callIpc<void>("cmd_delete_taxonomy_record", { kind, id }),

  listTaxRates: () => callIpc<TaxRate[]>("cmd_list_tax_rates"),
  listBranches: () => callIpc<Branch[]>("cmd_list_branches"),
};

export const medicineApi = {
  list: (filter?: MedicineFilter) =>
    callIpc<Medicine[]>("cmd_list_medicines", { filter }),
  get: (id: string) => callIpc<Medicine>("cmd_get_medicine", { id }),
  upsert: (input: UpsertMedicineInput) =>
    callIpc<Medicine>("cmd_upsert_medicine", { input }),
  setActive: (id: string, isActive: boolean) =>
    callIpc<Medicine>("cmd_set_medicine_active", { id, isActive }),
  exportCsv: (filter?: MedicineFilter) =>
    callIpc<string>("cmd_export_medicines_csv", { filter }),
  previewCsv: (csvContent: string) =>
    callIpc<CsvImportPreview>("cmd_preview_medicine_csv", { csvContent }),
  commitCsv: (rows: CsvMedicineRow[], skipDuplicates: boolean) =>
    callIpc<CsvImportSummary>("cmd_commit_medicine_csv", {
      input: { rows, skipDuplicates },
    }),
};

export const inventoryApi = {
  listBatches: (filter?: BatchFilter) =>
    callIpc<Batch[]>("cmd_list_batches", { filter }),
  createBatch: (input: CreateBatchInput) =>
    callIpc<Batch>("cmd_create_batch", { input }),
  updateBatch: (input: {
    batchId: string;
    manufacturingDate?: string;
    sellingPriceMinor: number;
  }) => callIpc<Batch>("cmd_update_batch", { input }),
  createAdjustment: (input: {
    branchId?: string;
    medicineId: string;
    batchId: string;
    quantityDelta: number;
    reasonCode: string;
    notes: string;
  }) => callIpc<StockAdjustment>("cmd_create_stock_adjustment", { input }),
  listAdjustments: () => callIpc<StockAdjustment[]>("cmd_list_stock_adjustments"),
  listMovements: (filter?: {
    medicineId?: string;
    batchId?: string;
    movementType?: string;
    limit?: number;
  }) => callIpc<StockMovement[]>("cmd_list_stock_movements", { filter }),
  listTransfers: () => callIpc<StockTransfer[]>("cmd_list_stock_transfers"),
  createTransfer: (input: {
    fromBranchId: string;
    toBranchId: string;
    notes?: string;
    items: { medicineId: string; batchId: string; quantity: number }[];
  }) => callIpc<StockTransfer>("cmd_create_stock_transfer", { input }),
  transitionTransfer: (transferId: string, action: string) =>
    callIpc<StockTransfer>("cmd_transition_stock_transfer", {
      transferId,
      action,
    }),
  quarantineBatch: (batchId: string, reason: string) =>
    callIpc<Batch>("cmd_quarantine_batch", { batchId, reason }),
  restoreQuarantinedBatch: (batchId: string, reason: string) =>
    callIpc<Batch>("cmd_restore_quarantined_batch", { batchId, reason }),
  writeOffBatch: (batchId: string, reason: string, branchId?: string) =>
    callIpc<Batch>("cmd_write_off_batch", { batchId, branchId, reason }),
  getValuation: (warningDays?: number) =>
    callIpc<InventoryValuation>("cmd_get_inventory_valuation", { warningDays }),
};

export const suppliersApi = {
  list: (filter?: { search?: string; isActive?: boolean }) =>
    callIpc<Supplier[]>("cmd_list_suppliers", { filter }),
  upsert: (input: {
    id?: string;
    code?: string;
    name: string;
    companyName?: string;
    contactPerson?: string;
    phone?: string;
    email?: string;
    address?: string;
    city?: string;
    taxNo?: string;
    openingBalanceMinor?: number;
    notes?: string;
    isActive?: boolean;
  }) => callIpc<Supplier>("cmd_upsert_supplier", { input }),
  setActive: (supplierId: string, isActive: boolean) =>
    callIpc<Supplier>("cmd_set_supplier_active", { supplierId, isActive }),
  delete: (supplierId: string) =>
    callIpc<void>("cmd_delete_supplier", { supplierId }),
  listLedger: (supplierId: string) =>
    callIpc<SupplierLedgerEntry[]>("cmd_list_supplier_ledger", { supplierId }),
  reconcileLedger: (supplierId: string) =>
    callIpc<SupplierLedgerReconciliation>("cmd_reconcile_supplier_ledger", {
      supplierId,
    }),
  createLedgerAdjustment: (input: {
    supplierId: string;
    adjustmentType: "DEBIT_ADJUSTMENT" | "CREDIT_ADJUSTMENT";
    amountMinor: number;
    entryDate?: string;
    notes: string;
  }) => callIpc<SupplierLedgerEntry>("cmd_create_supplier_ledger_adjustment", { input }),
};

export const purchasingApi = {
  listPurchaseOrders: () =>
    callIpc<PurchaseOrder[]>("cmd_list_purchase_orders"),
  upsertPurchaseOrder: (input: {
    id?: string;
    supplierId: string;
    branchId?: string;
    orderDate: string;
    expectedDate?: string;
    notes?: string;
    items: {
      medicineId: string;
      unitId?: string;
      orderedQty: number;
      unitCostMinor: number;
      discountMinor?: number;
      taxRateBps?: number;
    }[];
  }) => callIpc<PurchaseOrder>("cmd_upsert_purchase_order", { input }),
  submitPurchaseOrder: (poId: string) =>
    callIpc<PurchaseOrder>("cmd_submit_purchase_order", { poId }),
  cancelPurchaseOrder: (poId: string) =>
    callIpc<PurchaseOrder>("cmd_cancel_purchase_order", { poId }),
  receiveGoods: (input: {
    idempotencyKey: string;
    supplierId: string;
    poId?: string;
    branchId?: string;
    supplierInvoiceNo?: string;
    receivedDate: string;
    dueDate?: string;
    createInvoice?: boolean;
    notes?: string;
    items: {
      poItemId?: string;
      medicineId: string;
      batchNumber: string;
      manufacturingDate?: string;
      expiryDate: string;
      quantityReceived: number;
      bonusQuantity?: number;
      unitCostMinor: number;
      sellingPriceMinor: number;
      discountMinor?: number;
      taxRateBps?: number;
      allowExpiredQuarantine?: boolean;
    }[];
  }) => callIpc<GoodsReceipt>("cmd_receive_goods", { input }),
  listGoodsReceipts: () =>
    callIpc<GoodsReceipt[]>("cmd_list_goods_receipts"),
  listPurchaseInvoices: (supplierId?: string) =>
    callIpc<PurchaseInvoice[]>("cmd_list_purchase_invoices", { supplierId }),
  createInvoiceFromGrn: (grnId: string, dueDate?: string) =>
    callIpc<PurchaseInvoice>("cmd_create_invoice_from_grn", { grnId, dueDate }),
  listSupplierPayments: (supplierId?: string) =>
    callIpc<SupplierPayment[]>("cmd_list_supplier_payments", { supplierId }),
  recordSupplierPayment: (input: {
    idempotencyKey: string;
    supplierId: string;
    purchaseInvoiceId?: string;
    paymentDate: string;
    paymentMethod: string;
    amountMinor: number;
    isAdvance?: boolean;
    referenceNo?: string;
    notes?: string;
  }) => callIpc<SupplierPayment>("cmd_record_supplier_payment", { input }),
  reverseSupplierPayment: (paymentId: string, reason: string) =>
    callIpc<SupplierPayment>("cmd_reverse_supplier_payment", {
      paymentId,
      reason,
    }),
  listPurchaseReturns: (supplierId?: string) =>
    callIpc<PurchaseReturn[]>("cmd_list_purchase_returns", { supplierId }),
  createPurchaseReturn: (input: {
    idempotencyKey: string;
    supplierId: string;
    grnId: string;
    purchaseInvoiceId?: string;
    returnDate: string;
    reasonCode: string;
    reason: string;
    supplierCreditRef?: string;
    notes?: string;
    items: { goodsReceiptItemId: string; quantity: number }[];
  }) => callIpc<PurchaseReturn>("cmd_create_purchase_return", { input }),
};

export const posApi = {
  searchMedicines: (query: string, branchId?: string) =>
    callIpc<PosSearchMedicine[]>("cmd_search_pos_medicines", { query, branchId }),
  lookupBarcode: (barcode: string, branchId?: string) =>
    callIpc<PosSearchMedicine>("cmd_lookup_pos_barcode", { barcode, branchId }),
  listCustomers: () => callIpc<PosCustomer[]>("cmd_list_pos_customers"),
  createQuickCustomer: (name: string, phone: string | undefined, creditLimitMinor: number) =>
    callIpc<PosCustomer>("cmd_create_quick_customer", {
      name,
      phone,
      creditLimitMinor,
    }),
  listCashSessions: () => callIpc<CashSession[]>("cmd_list_cash_sessions"),
  getActiveCashSession: () =>
    callIpc<CashSession | null>("cmd_get_active_cash_session"),
  openCashSession: (openingCashMinor: number, notes?: string, registerId?: string) =>
    callIpc<CashSession>("cmd_open_cash_session", {
      registerId,
      openingCashMinor,
      notes,
    }),
  closeCashSession: (sessionId: string, countedCashMinor: number, notes?: string) =>
    callIpc<CashSession>("cmd_close_cash_session", {
      sessionId,
      countedCashMinor,
      notes,
    }),
  holdSale: (input: {
    holdReference: string;
    customerId?: string;
    invoiceDiscountMinor?: number;
    notes?: string;
    items: CheckoutItemPayload[];
  }) => callIpc<HeldSale>("cmd_hold_sale", { input }),
  listHeldSales: () => callIpc<HeldSale[]>("cmd_list_held_sales"),
  resumeHeldSale: (heldId: string) =>
    callIpc<ResumedHeldSale>("cmd_resume_held_sale", { heldId }),
  cancelHeldSale: (heldId: string, reason: string) =>
    callIpc<void>("cmd_cancel_held_sale", { heldId, reason }),
  checkoutSale: (input: {
    idempotencyKey: string;
    branchId?: string;
    customerId?: string;
    prescriptionId?: string;
    cashSessionId?: string;
    heldSaleId?: string;
    invoiceDiscountMinor?: number;
    invoiceDiscountBps?: number;
    notes?: string;
    items: CheckoutItemPayload[];
    payments: CheckoutPaymentPayload[];
  }) => callIpc<Sale>("cmd_checkout_sale", { input }),
  listSales: (filter?: {
    search?: string;
    dateFrom?: string;
    dateTo?: string;
    customerId?: string;
    cashierId?: string;
    paymentMethod?: string;
    status?: string;
    limit?: number;
  }) => callIpc<Sale[]>("cmd_list_sales", { filter }),
  getSaleDetail: (saleId: string) =>
    callIpc<Sale>("cmd_get_sale_detail", { saleId }),
  createSalesReturn: (input: {
    idempotencyKey: string;
    originalSaleId: string;
    cashSessionId?: string;
    refundMethod: string;
    reasonCode?: string;
    reason: string;
    items: {
      saleItemId: string;
      quantity: number;
      restockAction?: "RESTOCK" | "QUARANTINE" | "DAMAGED";
    }[];
  }) => callIpc<SalesReturn>("cmd_create_sales_return", { input }),
  listSalesReturns: (originalSaleId?: string) =>
    callIpc<SalesReturn[]>("cmd_list_sales_returns", { originalSaleId }),
  getReceipt: (saleId: string, formatOverride?: "58mm" | "80mm" | "A4") =>
    callIpc<ReceiptPayload>("cmd_get_sale_receipt", { saleId, formatOverride }),
  reprintReceipt: (saleId: string, formatOverride?: "58mm" | "80mm" | "A4") =>
    callIpc<ReceiptPayload>("cmd_reprint_sale_receipt", {
      saleId,
      formatOverride,
    }),
};

export const customersApi = {
  list: (filter?: { search?: string; isActive?: boolean; hasBalance?: boolean }) =>
    callIpc<Customer[]>("cmd_list_customers", { filter }),
  upsert: (input: {
    id?: string;
    code?: string;
    name: string;
    phone?: string;
    email?: string;
    address?: string;
    cnicOrId?: string;
    customerType?: string;
    creditLimitMinor?: number;
    openingBalanceMinor?: number;
    notes?: string;
    isActive?: boolean;
  }) => callIpc<Customer>("cmd_upsert_customer", { input }),
  setActive: (customerId: string, isActive: boolean) =>
    callIpc<Customer>("cmd_set_customer_active", { customerId, isActive }),
  remove: (customerId: string) =>
    callIpc<void>("cmd_delete_customer", { customerId }),
  getDetail: (customerId: string) =>
    callIpc<CustomerDetail>("cmd_get_customer_detail", { customerId }),
  collectPayment: (input: {
    idempotencyKey: string;
    customerId: string;
    paymentDate?: string;
    paymentMethod: "CASH" | "CARD" | "BANK" | "CHEQUE" | "OTHER";
    amountMinor: number;
    referenceNo?: string;
    notes?: string;
    autoAllocate?: boolean;
    allocations?: { saleId: string; amountMinor: number }[];
  }) => callIpc<CustomerPayment>("cmd_collect_customer_payment", { input }),
  reversePayment: (paymentId: string, reason: string) =>
    callIpc<CustomerPayment>("cmd_reverse_customer_payment", { paymentId, reason }),
  adjustLedger: (input: {
    customerId: string;
    adjustmentType: "DEBIT_ADJUSTMENT" | "CREDIT_ADJUSTMENT";
    amountMinor: number;
    notes: string;
  }) => callIpc<CustomerLedgerEntry>("cmd_adjust_customer_ledger", { input }),
  getStatement: (customerId: string, dateFrom?: string, dateTo?: string) =>
    callIpc<CustomerStatement>("cmd_get_customer_statement", {
      customerId,
      dateFrom,
      dateTo,
    }),
  reconcileLedger: (customerId: string) =>
    callIpc<CustomerLedgerReconciliation>("cmd_reconcile_customer_ledger", {
      customerId,
    }),
};

export const prescriptionsApi = {
  list: (filter?: {
    search?: string;
    customerId?: string;
    status?: string;
    includeExpired?: boolean;
  }) => callIpc<Prescription[]>("cmd_list_prescriptions", { filter }),
  getDetail: (id: string) =>
    callIpc<PrescriptionDetail>("cmd_get_prescription_detail", { id }),
  create: (input: {
    prescriptionNo?: string;
    customerId?: string;
    patientName: string;
    patientAge?: string;
    prescriberName: string;
    prescriberLicense?: string;
    prescriptionDate?: string;
    expiryDate?: string;
    notes?: string;
    items: PrescriptionItemInput[];
  }) => callIpc<Prescription>("cmd_create_prescription", { input }),
  amend: (input: {
    prescriptionId: string;
    customerId?: string;
    patientName: string;
    patientAge?: string;
    prescriberName: string;
    prescriberLicense?: string;
    expiryDate?: string;
    notes?: string;
    reason: string;
    items: PrescriptionItemInput[];
  }) => callIpc<Prescription>("cmd_amend_prescription", { input }),
  verify: (prescriptionId: string, notes?: string) =>
    callIpc<Prescription>("cmd_verify_prescription", { prescriptionId, notes }),
  cancel: (prescriptionId: string, reason: string) =>
    callIpc<Prescription>("cmd_cancel_prescription", { prescriptionId, reason }),
  attachFile: (
    prescriptionId: string,
    originalFilename: string,
    mimeType: string,
    bytes: number[]
  ) =>
    callIpc<PrescriptionAttachment>("cmd_attach_prescription_file", {
      prescriptionId,
      originalFilename,
      mimeType,
      bytes,
    }),
  readAttachment: (attachmentId: string) =>
    callIpc<[PrescriptionAttachment, number[]]>("cmd_read_prescription_attachment", {
      attachmentId,
    }),
};

export const accountingApi = {
  listAccounts: () => callIpc<Account[]>("cmd_list_accounts"),
  createAccount: (input: { code: string; name: string; accountType: string }) =>
    callIpc<Account>("cmd_create_account", { input }),
  listPeriods: () => callIpc<AccountingPeriod[]>("cmd_list_accounting_periods"),
  createPeriod: (input: {
    name: string;
    fiscalYear: string;
    startDate: string;
    endDate: string;
    notes?: string;
  }) => callIpc<AccountingPeriod>("cmd_create_accounting_period", { input }),
  closePeriod: (periodId: string, notes?: string) =>
    callIpc<AccountingPeriod>("cmd_close_accounting_period", { periodId, notes }),
  reopenPeriod: (periodId: string, reason: string) =>
    callIpc<AccountingPeriod>("cmd_reopen_accounting_period", { periodId, reason }),
  listJournals: () => callIpc<JournalEntry[]>("cmd_list_journal_entries"),
  createJournal: (input: {
    idempotencyKey?: string;
    entryDate?: string;
    sourceType?: string;
    sourceId?: string;
    description: string;
    postImmediately?: boolean;
    lines: {
      accountId: string;
      debitMinor: number;
      creditMinor: number;
      description?: string;
    }[];
  }) => callIpc<JournalEntry>("cmd_create_journal_entry", { input }),
  postJournal: (journalId: string) =>
    callIpc<JournalEntry>("cmd_post_journal_entry", { journalId }),
  reverseJournal: (journalId: string, reason: string) =>
    callIpc<JournalEntry>("cmd_reverse_journal_entry", { journalId, reason }),
  listExpenseCategories: () =>
    callIpc<ExpenseCategory[]>("cmd_list_expense_categories"),
  listExpenses: () => callIpc<Expense[]>("cmd_list_expenses"),
  createExpense: (input: {
    categoryId: string;
    accountId?: string;
    paymentMethod: "CASH" | "BANK" | "CARD" | "OTHER";
    amountMinor: number;
    expenseDate?: string;
    vendorName?: string;
    referenceNo?: string;
    notes?: string;
  }) => callIpc<Expense>("cmd_create_expense", { input }),
  approveExpense: (expenseId: string) =>
    callIpc<Expense>("cmd_approve_expense", { expenseId }),
  reverseExpense: (expenseId: string, reason: string) =>
    callIpc<Expense>("cmd_reverse_expense", { expenseId, reason }),
  getTrialBalance: (dateFrom?: string, dateTo?: string) =>
    callIpc<TrialBalance>("cmd_get_trial_balance", { dateFrom, dateTo }),
  getProfitAndLoss: (dateFrom?: string, dateTo?: string) =>
    callIpc<ProfitAndLoss>("cmd_get_profit_and_loss", { dateFrom, dateTo }),
  getBalanceSheet: (asOfDate?: string) =>
    callIpc<BalanceSheet>("cmd_get_balance_sheet", { asOfDate }),
  getGeneralLedger: (accountId: string, dateFrom?: string, dateTo?: string) =>
    callIpc<GeneralLedgerRow[]>("cmd_get_general_ledger", {
      accountId,
      dateFrom,
      dateTo,
    }),
  getArAging: (asOfDate?: string) =>
    callIpc<ArAgingReport>("cmd_get_ar_aging", { asOfDate }),
  getApSummary: () => callIpc<ApSummaryReport>("cmd_get_ap_summary"),
  getCashBankSummary: (dateFrom?: string, dateTo?: string) =>
    callIpc<CashBankSummary>("cmd_get_cash_and_bank_summary", {
      dateFrom,
      dateTo,
    }),
};

export const dashboardApi = {
  getSummary: (filter?: { dateFrom?: string; dateTo?: string; branchId?: string }) =>
    callIpc<DashboardSummary>("cmd_get_dashboard_summary", { filter }),
};

export const reportsApi = {
  run: (query: {
    reportKey: string;
    dateFrom?: string;
    dateTo?: string;
    branchId?: string;
    search?: string;
    limit?: number;
    offset?: number;
  }) => callIpc<ReportResult>("cmd_run_report", { query }),
  exportFile: (
    query: {
      reportKey: string;
      dateFrom?: string;
      dateTo?: string;
      branchId?: string;
      search?: string;
    },
    format: "csv" | "xlsx" | "pdf"
  ) => callIpc<ExportFileResult>("cmd_export_report", { query, format }),
  getReconciliation: () =>
    callIpc<AccountingReconciliation>("cmd_get_accounting_reconciliation"),
};

export const settingsApi = {
  getAll: () => callIpc<FullSettings>("cmd_get_all_settings"),
  updateProfile: (input: {
    pharmacyName: string;
    ownerName?: string;
    legalName?: string;
    licenseNo?: string;
    ntnNo?: string;
    phone?: string;
    email?: string;
    address?: string;
    receiptFooter?: string;
    returnPolicyText?: string;
  }) => callIpc<FullSettings>("cmd_update_pharmacy_profile", { input }),
  updateLocalization: (input: {
    currencyCode: string;
    currencySymbol: string;
    currencyDisplayFormat: string;
    dateFormat: string;
    timeFormat: string;
    timezone: string;
  }) => callIpc<FullSettings>("cmd_update_localization_settings", { input }),
  upsertTaxRate: (input: {
    id?: string;
    name: string;
    rateBps: number;
    isInclusive: boolean;
    isDefault: boolean;
    isActive: boolean;
    effectiveFrom?: string;
    effectiveTo?: string;
  }) => callIpc<FullSettings>("cmd_upsert_tax_rate", { input }),
  updateInventory: (input: {
    lowStockThreshold: number;
    expiryWarningDays: number;
    allowNegativeStock: boolean;
    allowRestockOnReturn: boolean;
  }) => callIpc<FullSettings>("cmd_update_inventory_settings", { input }),
  updatePos: (input: {
    defaultPaymentMethod: string;
    maxDiscountBps: number;
    requireCashSession: boolean;
    invoicePrefix: string;
  }) => callIpc<FullSettings>("cmd_update_pos_settings", { input }),
  updatePrinter: (input: {
    receiptFormat: string;
    printerName?: string;
    receiptCopies: number;
    autoPrintReceipt: boolean;
    showBatchExpiryOnReceipt: boolean;
  }) => callIpc<FullSettings>("cmd_update_printer_settings", { input }),
  updateSecurityAndBackup: (input: {
    inactivityLockMinutes: number;
    failedLoginMaxAttempts: number;
    failedLoginLockoutMinutes: number;
    backupDirectory?: string;
    backupRetentionCount: number;
    backupAutoOnClose: boolean;
  }) => callIpc<FullSettings>("cmd_update_security_and_backup_settings", { input }),
  getRecordRetentionYears: () => callIpc<number>("cmd_get_record_retention_years"),
  saveRecordRetentionYears: (years: number) =>
    callIpc<number>("cmd_save_record_retention_years", { years }),
};

export const auditApi = {
  list: (filter?: {
    dateFrom?: string;
    dateTo?: string;
    username?: string;
    action?: string;
    module?: string;
    recordType?: string;
    branchId?: string;
    search?: string;
    limit?: number;
    offset?: number;
  }) => callIpc<AuditLogPage>("cmd_list_audit_logs", { filter }),
  verifyChain: () => callIpc<AuditChainVerification>("cmd_verify_audit_chain"),
  exportCsv: (filter?: {
    dateFrom?: string;
    dateTo?: string;
    username?: string;
    action?: string;
    module?: string;
    search?: string;
  }) => callIpc<AuditExportResult>("cmd_export_audit_logs_csv", { filter }),
};

export const backupApi = {
  getOverview: () => callIpc<BackupOverview>("cmd_get_backup_overview"),
  create: (input?: {
    destinationDir?: string;
    fileName?: string;
    triggerLabel?: string;
    notes?: string;
  }) => callIpc<BackupRecord>("cmd_create_backup", { input }),
  verifyFile: (backupPath: string, manifestPath?: string) =>
    callIpc<BackupVerification>("cmd_verify_backup_file", {
      backupPath,
      manifestPath,
    }),
  restore: (input: {
    backupPath: string;
    manifestPath?: string;
    confirm: boolean;
  }) => callIpc<RestoreResult>("cmd_restore_backup", { input }),
  previewPrune: () =>
    callIpc<RetentionPrunePreview>("cmd_preview_retention_prune"),
  prune: () => callIpc<number>("cmd_prune_backups"),
  deleteBackup: (backupId: string) =>
    callIpc<void>("cmd_delete_backup", { backupId }),
};

export const employeesApi = {
  list: () => callIpc<EmployeesDirectory>("cmd_list_employees"),
  upsert: (input: UpsertEmployeeInput) =>
    callIpc<EmployeeRecord>("cmd_upsert_employee", { input }),
  resetPassword: (userId: string, newPassword: string) =>
    callIpc<void>("cmd_reset_employee_password", { userId, newPassword }),
  unlock: (userId: string) =>
    callIpc<EmployeeRecord>("cmd_unlock_employee", { userId }),
};

export const hardwareApi = {
  detect: () => callIpc<HardwareDetection>("cmd_detect_hardware_devices"),
  printEscPos: (saleId: string, printerName?: string, openDrawer?: boolean) =>
    callIpc<EscPosPrintResult>("cmd_print_receipt_escpos", {
      saleId,
      printerName,
      openDrawer,
    }),
};

export const licenseApi = {
  getStatus: () => callIpc<LicenseStatus>("cmd_get_license_status"),
  activate: (licenseKey: string) =>
    callIpc<LicenseStatus>("cmd_activate_license_key", { licenseKey }),
};

export const referenceApi = {
  getStats: () => callIpc<ReferenceCatalogStats>("cmd_get_reference_catalog_stats"),
  importCsv: (csvContent: string, replaceExisting: boolean) =>
    callIpc<ReferenceImportSummary>("cmd_import_reference_csv", {
      csvContent,
      replaceExisting,
    }),
  search: (query: string) =>
    callIpc<ReferenceMedicine[]>("cmd_search_reference_medicines", { query }),
  clear: () => callIpc<number>("cmd_clear_reference_catalog"),
};

export interface DailyEmailSettings {
  enabled: boolean;
  recipientEmail: string;
  smtpHost: string;
  smtpPort: number;
  smtpUsername: string;
  smtpPassword: string;
  lastSentDate: string | null;
}

export const emailApi = {
  getSettings: () => callIpc<DailyEmailSettings>("cmd_get_daily_email_settings"),
  saveSettings: (payload: Omit<DailyEmailSettings, "lastSentDate">) =>
    callIpc<DailyEmailSettings>("cmd_save_daily_email_settings", { payload }),
  sendDailyReport: (targetDate?: string) =>
    callIpc<string>("cmd_send_daily_sales_email", { targetDate }),
  autoSendIfDue: () => callIpc<string | null>("cmd_auto_send_daily_email_if_due"),
};
