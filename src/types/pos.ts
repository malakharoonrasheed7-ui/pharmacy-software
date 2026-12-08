import type { ExpiryState } from "./inventory";

export interface PosBatchOption {
  batchId: string;
  batchNumber: string;
  expiryDate: string;
  expiryState: ExpiryState;
  daysToExpiry: number;
  availableQty: number;
  purchaseCostMinor: number;
  sellingPriceMinor: number;
  isFefoRecommended: boolean;
}

export interface PosSearchMedicine {
  medicineId: string;
  sku: string;
  name: string;
  brandName: string | null;
  genericName: string | null;
  manufacturerName: string | null;
  strength: string | null;
  dosageForm: string | null;
  barcode: string | null;
  rackLocation?: string | null;
  taxRateBps: number;
  prescriptionType: string;
  packSize?: number;
  stripsPerBox?: number;
  tabletsPerStrip?: number;
  defaultSellingPriceMinor: number;
  totalAvailableQty: number;
  eligibleBatches: PosBatchOption[];
}

export interface PosCustomer {
  id: string;
  code: string;
  name: string;
  phone: string | null;
  creditLimitMinor: number;
  currentBalanceMinor: number;
  isWalkIn: boolean;
}

export interface CashSession {
  id: string;
  registerId: string;
  registerName: string;
  openedByUsername: string;
  closedByUsername: string | null;
  openedAt: string;
  closedAt: string | null;
  openingCashMinor: number;
  cashSalesMinor: number;
  cashRefundsMinor: number;
  expectedCashMinor: number;
  countedCashMinor: number | null;
  varianceMinor: number | null;
  status: "OPEN" | "CLOSED";
  notes: string | null;
}

export interface CheckoutItemPayload {
  medicineId: string;
  batchId: string;
  quantity: number;
  discountMinor?: number;
  discountBps?: number;
  prescriptionItemId?: string;
}

export interface CheckoutPaymentPayload {
  paymentMethod: "CASH" | "CARD" | "BANK" | "CREDIT" | "OTHER";
  amountMinor: number;
  referenceNo?: string;
}

export interface SaleItem {
  id: string;
  medicineId: string;
  medicineName: string;
  sku: string | null;
  barcode: string | null;
  batchId: string;
  batchNumber: string;
  expiryDate: string;
  quantity: number;
  returnedQty: number;
  returnableQty: number;
  originalUnitPriceMinor: number;
  unitPriceMinor: number;
  unitCostMinor: number;
  discountMinor: number;
  taxRateBps: number;
  taxMinor: number;
  lineTotalMinor: number;
}

export interface SalePayment {
  id: string;
  paymentMethod: string;
  amountMinor: number;
  referenceNo: string | null;
  createdAt: string;
}

export interface Sale {
  id: string;
  invoiceNumber: string;
  branchId: string;
  customerId: string | null;
  customerName: string;
  cashSessionId: string | null;
  cashierId: string;
  cashierName: string;
  status: "COMPLETED" | "PARTIAL_RETURN" | "RETURNED" | "VOIDED" | "HELD";
  saleDate: string;
  subtotalMinor: number;
  discountMinor: number;
  invoiceDiscountMinor: number;
  taxMinor: number;
  totalMinor: number;
  paidMinor: number;
  changeMinor: number;
  balanceDueMinor: number;
  totalCostMinor: number;
  notes: string | null;
  createdAt: string;
  completedAt: string | null;
  items: SaleItem[];
  payments: SalePayment[];
}

export interface HeldSale {
  id: string;
  holdNumber: string;
  holdReference: string;
  customerId: string | null;
  customerName: string;
  cashierUsername: string;
  invoiceDiscountMinor: number;
  notes: string | null;
  status: string;
  items: CheckoutItemPayload[];
  createdAt: string;
}

export interface ResumedCartItem {
  medicineId: string;
  medicineName: string;
  batchId: string;
  batchNumber: string;
  expiryDate: string;
  requestedQty: number;
  availableQty: number;
  currentUnitPriceMinor: number;
  taxRateBps: number;
  discountMinor: number;
  stockOk: boolean;
  warning: string | null;
}

export interface ResumedHeldSale {
  heldSale: HeldSale;
  validatedItems: ResumedCartItem[];
}

export interface SalesReturnItem {
  id: string;
  saleItemId: string;
  medicineId: string;
  medicineName: string;
  batchId: string;
  batchNumber: string;
  quantity: number;
  unitRefundMinor: number;
  lineRefundMinor: number;
  restockAction: string;
  restocked: boolean;
}

export interface SalesReturn {
  id: string;
  returnNumber: string;
  originalSaleId: string;
  originalInvoiceNumber: string;
  customerId: string | null;
  customerName: string;
  returnDate: string;
  reasonCode: string | null;
  reason: string;
  refundMethod: string;
  totalRefundMinor: number;
  createdByUsername: string;
  createdAt: string;
  items: SalesReturnItem[];
}

export interface ReceiptLine {
  medicineName: string;
  batchNumber: string;
  expiryDate: string;
  quantity: number;
  unitPriceMinor: number;
  discountMinor: number;
  lineTotalMinor: number;
}

export interface ReceiptPayload {
  format: "58mm" | "80mm" | "A4";
  pharmacyName: string;
  pharmacyPhone: string | null;
  pharmacyAddress: string | null;
  pharmacyLicense: string | null;
  currencySymbol: string;
  invoiceNumber: string;
  saleDate: string;
  completedAt: string;
  cashierName: string;
  customerName: string;
  subtotalMinor: number;
  discountMinor: number;
  taxMinor: number;
  totalMinor: number;
  paidMinor: number;
  changeMinor: number;
  balanceDueMinor: number;
  footerText: string;
  items: ReceiptLine[];
  payments: SalePayment[];
  thermalText: string;
}
