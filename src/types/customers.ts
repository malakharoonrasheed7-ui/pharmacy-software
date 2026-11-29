export interface Customer {
  id: string;
  code: string;
  name: string;
  phone: string | null;
  email: string | null;
  address: string | null;
  cnicOrId: string | null;
  customerType: string;
  creditLimitMinor: number;
  openingBalanceMinor: number;
  outstandingBalanceMinor: number;
  availableCreditMinor: number;
  totalSalesMinor: number;
  totalPaidMinor: number;
  totalReturnedMinor: number;
  saleCount: number;
  notes: string | null;
  isWalkIn: boolean;
  isActive: boolean;
  createdAt: string;
  updatedAt: string;
}

export interface CustomerLedgerEntry {
  id: string;
  customerId: string;
  entryDate: string;
  entryType: string;
  debitMinor: number;
  creditMinor: number;
  balanceAfterMinor: number;
  referenceType: string;
  referenceId: string;
  description: string | null;
  notes: string | null;
  reversalOfId: string | null;
  createdByUsername: string;
  createdAt: string;
}

export interface CustomerPaymentAllocation {
  id: string;
  saleId: string;
  invoiceNumber: string;
  amountMinor: number;
}

export interface CustomerPayment {
  id: string;
  paymentNo: string;
  customerId: string;
  customerName: string;
  paymentDate: string;
  paymentMethod: "CASH" | "CARD" | "BANK" | "CHEQUE" | "OTHER";
  amountMinor: number;
  allocatedMinor: number;
  unallocatedMinor: number;
  referenceNo: string | null;
  notes: string | null;
  status: "POSTED" | "REVERSED";
  reversalOfId: string | null;
  reversalReason: string | null;
  createdByUsername: string;
  createdAt: string;
  allocations: CustomerPaymentAllocation[];
}

export interface CustomerSaleSummary {
  id: string;
  invoiceNumber: string;
  saleDate: string;
  status: string;
  totalMinor: number;
  paidMinor: number;
  balanceDueMinor: number;
}

export interface CustomerReturnSummary {
  id: string;
  returnNumber: string;
  originalInvoiceNumber: string;
  returnDate: string;
  refundMethod: string;
  totalRefundMinor: number;
  reason: string;
}

export interface CustomerPrescriptionSummary {
  id: string;
  prescriptionNo: string;
  prescriptionDate: string;
  expiryDate: string | null;
  prescriberName: string;
  status: string;
  itemCount: number;
}

export interface CustomerLedgerReconciliation {
  customerId: string;
  ledgerNetBalanceMinor: number;
  latestEntryBalanceMinor: number;
  unpaidSalesBalanceMinor: number;
  reconciles: boolean;
}

export interface CustomerDetail {
  customer: Customer;
  sales: CustomerSaleSummary[];
  returns: CustomerReturnSummary[];
  payments: CustomerPayment[];
  prescriptions: CustomerPrescriptionSummary[];
  ledger: CustomerLedgerEntry[];
  reconciliation: CustomerLedgerReconciliation;
}

export interface CustomerStatement {
  customer: Customer;
  dateFrom: string | null;
  dateTo: string | null;
  openingBalanceMinor: number;
  closingBalanceMinor: number;
  entries: CustomerLedgerEntry[];
  reconciles: boolean;
  arAccountBalanceMinor: number;
}
