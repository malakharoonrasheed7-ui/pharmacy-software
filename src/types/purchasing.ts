export interface Supplier {
  id: string;
  code: string;
  name: string;
  companyName: string | null;
  contactPerson: string | null;
  phone: string | null;
  email: string | null;
  address: string | null;
  city: string | null;
  taxNo: string | null;
  openingBalanceMinor: number;
  outstandingBalanceMinor: number;
  totalInvoicedMinor: number;
  totalPaidMinor: number;
  totalReturnedMinor: number;
  invoiceCount: number;
  notes: string | null;
  isActive: boolean;
  createdAt: string;
  updatedAt: string;
}

export interface SupplierLedgerEntry {
  id: string;
  supplierId: string;
  entryDate: string;
  entryType: string;
  debitMinor: number;
  creditMinor: number;
  balanceAfterMinor: number;
  referenceType: string;
  referenceId: string;
  notes: string | null;
  createdByUsername: string;
  createdAt: string;
}

export interface SupplierLedgerReconciliation {
  ledgerNetBalanceMinor: number;
  latestEntryBalanceMinor: number;
  reconciles: boolean;
}

export interface PurchaseOrderItem {
  id: string;
  medicineId: string;
  medicineName: string;
  medicineSku: string;
  unitId: string | null;
  unitName: string | null;
  orderedQty: number;
  receivedQty: number;
  remainingQty: number;
  unitCostMinor: number;
  discountMinor: number;
  taxRateBps: number;
  taxMinor: number;
  lineTotalMinor: number;
}

export interface PurchaseOrder {
  id: string;
  poNumber: string;
  branchId: string;
  branchName: string;
  supplierId: string;
  supplierName: string;
  orderDate: string;
  expectedDate: string | null;
  status: "DRAFT" | "ORDERED" | "PARTIAL" | "RECEIVED" | "CANCELLED";
  subtotalMinor: number;
  discountMinor: number;
  taxMinor: number;
  totalMinor: number;
  notes: string | null;
  createdByUsername: string;
  createdAt: string;
  items: PurchaseOrderItem[];
}

export interface GoodsReceiptItem {
  id: string;
  poItemId: string | null;
  medicineId: string;
  medicineName: string;
  batchId: string;
  batchNumber: string;
  manufacturingDate: string | null;
  expiryDate: string;
  quantityReceived: number;
  bonusQuantity: number;
  returnedQty: number;
  returnableQty: number;
  batchAvailableQty: number;
  unitCostMinor: number;
  sellingPriceMinor: number;
  discountMinor: number;
  taxMinor: number;
  lineTotalMinor: number;
}

export interface GoodsReceipt {
  id: string;
  grnNumber: string;
  poId: string | null;
  poNumber: string | null;
  branchId: string;
  branchName: string;
  supplierId: string;
  supplierName: string;
  supplierInvoiceNo: string | null;
  receivedDate: string;
  subtotalMinor: number;
  discountMinor: number;
  taxMinor: number;
  totalMinor: number;
  invoiceId: string | null;
  invoiceNumber: string | null;
  notes: string | null;
  receivedByUsername: string;
  createdAt: string;
  items: GoodsReceiptItem[];
}

export interface PurchaseInvoice {
  id: string;
  invoiceNumber: string;
  grnId: string | null;
  grnNumber: string | null;
  poId: string | null;
  supplierId: string;
  supplierName: string;
  supplierInvoiceNo: string | null;
  invoiceDate: string;
  dueDate: string | null;
  subtotalMinor: number;
  discountMinor: number;
  taxMinor: number;
  totalMinor: number;
  paidMinor: number;
  balanceDueMinor: number;
  status: "UNPAID" | "PARTIAL" | "PAID" | "OVERDUE" | "CANCELLED";
  notes: string | null;
  createdAt: string;
}

export interface SupplierPayment {
  id: string;
  paymentNo: string;
  supplierId: string;
  supplierName: string;
  purchaseInvoiceId: string | null;
  invoiceNumber: string | null;
  paymentDate: string;
  paymentMethod: "CASH" | "BANK" | "CARD" | "CHEQUE" | "OTHER";
  amountMinor: number;
  isAdvance: boolean;
  referenceNo: string | null;
  notes: string | null;
  status: "POSTED" | "REVERSED";
  reversalReason: string | null;
  createdByUsername: string;
  createdAt: string;
}

export interface PurchaseReturnItem {
  id: string;
  medicineId: string;
  medicineName: string;
  batchId: string;
  batchNumber: string;
  quantity: number;
  unitCostMinor: number;
  lineTotalMinor: number;
}

export interface PurchaseReturn {
  id: string;
  returnNumber: string;
  grnId: string | null;
  grnNumber: string | null;
  purchaseInvoiceId: string | null;
  supplierId: string;
  supplierName: string;
  returnDate: string;
  reasonCode: string | null;
  reason: string;
  supplierCreditRef: string | null;
  totalMinor: number;
  status: string;
  createdByUsername: string;
  createdAt: string;
  items: PurchaseReturnItem[];
}
