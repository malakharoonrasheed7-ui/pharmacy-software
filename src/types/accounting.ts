export interface Account {
  id: string;
  code: string;
  name: string;
  accountType: "ASSET" | "LIABILITY" | "EQUITY" | "REVENUE" | "EXPENSE";
  isSystem: boolean;
  isActive: boolean;
  debitTotalMinor: number;
  creditTotalMinor: number;
  netBalanceMinor: number;
}

export interface AccountingPeriod {
  id: string;
  name: string;
  fiscalYear: string;
  startDate: string;
  endDate: string;
  status: "OPEN" | "CLOSED";
  closedByUsername: string | null;
  closedAt: string | null;
  reopenedByUsername: string | null;
  reopenedAt: string | null;
  notes: string | null;
}

export interface JournalLine {
  id: string;
  lineNo: number;
  accountId: string;
  accountCode: string;
  accountName: string;
  debitMinor: number;
  creditMinor: number;
  description: string | null;
}

export interface JournalEntry {
  id: string;
  journalNumber: string;
  branchId: string;
  entryDate: string;
  sourceType: string;
  sourceId: string | null;
  description: string;
  status: "DRAFT" | "POSTED" | "REVERSED";
  totalDebitMinor: number;
  totalCreditMinor: number;
  reversalOfId: string | null;
  reversedById: string | null;
  createdByUsername: string;
  postedByUsername: string | null;
  postedAt: string | null;
  createdAt: string;
  lines: JournalLine[];
}

export interface ExpenseCategory {
  id: string;
  name: string;
  description: string | null;
}

export interface Expense {
  id: string;
  expenseNo: string;
  branchId: string;
  categoryId: string;
  categoryName: string;
  accountId: string;
  accountName: string;
  cashSessionId: string | null;
  paymentMethod: "CASH" | "BANK" | "CARD" | "OTHER";
  amountMinor: number;
  expenseDate: string;
  vendorName: string | null;
  referenceNo: string | null;
  notes: string | null;
  status: "POSTED" | "APPROVED" | "REVERSED";
  approvedByUsername: string | null;
  approvedAt: string | null;
  reversalReason: string | null;
  createdByUsername: string;
  createdAt: string;
}

export interface TrialBalanceRow {
  accountId: string;
  accountCode: string;
  accountName: string;
  accountType: string;
  openingDebitMinor: number;
  openingCreditMinor: number;
  periodDebitMinor: number;
  periodCreditMinor: number;
  closingDebitMinor: number;
  closingCreditMinor: number;
}

export interface TrialBalance {
  dateFrom: string | null;
  dateTo: string | null;
  rows: TrialBalanceRow[];
  totalPeriodDebitMinor: number;
  totalPeriodCreditMinor: number;
  totalClosingDebitMinor: number;
  totalClosingCreditMinor: number;
  reconciles: boolean;
}

export interface ProfitAndLoss {
  dateFrom: string | null;
  dateTo: string | null;
  salesRevenueMinor: number;
  salesReturnsMinor: number;
  netRevenueMinor: number;
  cogsMinor: number;
  grossProfitMinor: number;
  operatingExpensesMinor: number;
  otherIncomeMinor: number;
  netProfitMinor: number;
}

export interface BalanceSheetLine {
  accountCode: string;
  accountName: string;
  balanceMinor: number;
}

export interface BalanceSheet {
  asOfDate: string | null;
  assets: BalanceSheetLine[];
  liabilities: BalanceSheetLine[];
  equity: BalanceSheetLine[];
  retainedEarningsMinor: number;
  totalAssetsMinor: number;
  totalLiabilitiesMinor: number;
  totalEquityMinor: number;
  equationBalances: boolean;
}

export interface GeneralLedgerRow {
  id: string;
  txnNumber: string;
  txnDate: string;
  referenceType: string;
  referenceId: string;
  description: string;
  debitMinor: number;
  creditMinor: number;
  runningBalanceMinor: number;
  createdByUsername: string;
}

export interface ArAgingRow {
  customerId: string;
  customerCode: string;
  customerName: string;
  outstandingMinor: number;
  currentMinor: number;
  days1_30Minor: number;
  days31_60Minor: number;
  days61_90Minor: number;
  over90Minor: number;
}

export interface ArAgingReport {
  asOfDate: string;
  rows: ArAgingRow[];
  totalOutstandingMinor: number;
  glArBalanceMinor: number;
  reconcilesWithGl: boolean;
}

export interface ApSummaryRow {
  supplierId: string;
  supplierCode: string;
  supplierName: string;
  outstandingMinor: number;
}

export interface ApSummaryReport {
  rows: ApSummaryRow[];
  totalPayableMinor: number;
  glApBalanceMinor: number;
  reconcilesWithGl: boolean;
}

export interface CashBankSummary {
  cashInflowMinor: number;
  cashOutflowMinor: number;
  cashBalanceMinor: number;
  bankInflowMinor: number;
  bankOutflowMinor: number;
  bankBalanceMinor: number;
  totalLiquidMinor: number;
}
