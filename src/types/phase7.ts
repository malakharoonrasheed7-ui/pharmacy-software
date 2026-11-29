export interface DashboardAlert {
  code: string;
  severity: "INFO" | "WARN" | "CRITICAL";
  title: string;
  message: string;
  count: number;
  targetSection: string | null;
}

export interface DashboardActivityItem {
  kind: string;
  reference: string;
  date: string;
  party: string;
  amountMinor: number;
  status: string;
}

export interface DailySalesPoint {
  date: string;
  netSalesMinor: number;
  saleCount: number;
}

export interface DashboardSummary {
  dateFrom: string;
  dateTo: string;
  branchId: string | null;
  grossSalesMinor: number;
  returnsMinor: number;
  netSalesMinor: number;
  saleCount: number;
  purchaseValueMinor: number;
  grossProfitMinor: number | null;
  inventoryValuationMinor: number | null;
  totalMedicines: number;
  lowStockCount: number;
  expiredBatchCount: number;
  nearExpiryBatchCount: number;
  outstandingArMinor: number | null;
  outstandingApMinor: number | null;
  cashCollectionsMinor: number;
  refundsMinor: number;
  dailyTrend: DailySalesPoint[];
  alerts: DashboardAlert[];
  recentActivity: DashboardActivityItem[];
}

export interface ReportColumn {
  key: string;
  header: string;
  kind: "TEXT" | "MONEY" | "INTEGER" | "DATE";
}

export type ReportCell =
  | { type: "Text"; value: string }
  | { type: "Money"; value: number }
  | { type: "Integer"; value: number }
  | { type: "Date"; value: string };

export interface ReportResult {
  reportKey: string;
  title: string;
  dateRange: string;
  columns: ReportColumn[];
  rows: ReportCell[][];
  totals: ReportCell[] | null;
  totalRows: number;
}

export interface ExportFileResult {
  filePath: string;
  fileName: string;
  format: string;
  rowCount: number;
  bytes: number[];
}

export interface AccountingReconciliation {
  trialBalanceReconciles: boolean;
  balanceSheetBalances: boolean;
  arReconciles: boolean;
  arLedgerMinor: number;
  arGlMinor: number;
  apReconciles: boolean;
  apLedgerMinor: number;
  apGlMinor: number;
  inventoryStockMinor: number;
  inventoryGlMinor: number;
  inventoryVarianceMinor: number;
  cashSessionsOpenCount: number;
  sourceOfTruthNote: string;
}

export interface TaxRateDetail {
  id: string;
  name: string;
  rateBps: number;
  isInclusive: boolean;
  isDefault: boolean;
  isActive: boolean;
  effectiveFrom: string | null;
  effectiveTo: string | null;
}

export interface TaxRateHistory {
  id: string;
  taxRateId: string;
  name: string;
  rateBps: number;
  isInclusive: boolean;
  isActive: boolean;
  effectiveFrom: string | null;
  effectiveTo: string | null;
  changedByUsername: string;
  changedAt: string;
}

export interface FullSettings {
  pharmacyId: string;
  pharmacyName: string;
  ownerName: string | null;
  legalName: string | null;
  licenseNo: string | null;
  ntnNo: string | null;
  phone: string | null;
  email: string | null;
  address: string | null;
  logoPath: string | null;
  currencyCode: string;
  currencySymbol: string;
  currencyMinorUnit: number;
  currencyDisplayFormat: "SYMBOL_BEFORE" | "SYMBOL_AFTER" | "CODE_BEFORE";
  dateFormat: string;
  timeFormat: string;
  timezone: string;
  lowStockThreshold: number;
  expiryWarningDays: number;
  allowNegativeStock: boolean;
  allowRestockOnReturn: boolean;
  defaultPaymentMethod: "CASH" | "CARD" | "BANK" | "OTHER";
  maxDiscountBps: number;
  requireCashSession: boolean;
  invoicePrefix: string;
  receiptFormat: "58mm" | "80mm" | "A4";
  receiptFooter: string;
  returnPolicyText: string | null;
  printerName: string | null;
  receiptCopies: number;
  autoPrintReceipt: boolean;
  showBatchExpiryOnReceipt: boolean;
  inactivityLockMinutes: number;
  failedLoginMaxAttempts: number;
  failedLoginLockoutMinutes: number;
  backupDirectory: string | null;
  backupRetentionCount: number;
  backupAutoOnClose: boolean;
  taxRates: TaxRateDetail[];
  taxHistory: TaxRateHistory[];
}
