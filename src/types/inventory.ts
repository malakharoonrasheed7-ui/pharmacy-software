export type ExpiryState =
  | "SELLABLE"
  | "NEAR_EXPIRY"
  | "EXPIRED"
  | "QUARANTINED"
  | "WRITTEN_OFF"
  | "DEPLETED";

export interface Category {
  id: string;
  name: string;
  description: string | null;
  isActive: boolean;
  medicineCount: number;
}

export interface Manufacturer {
  id: string;
  name: string;
  country: string | null;
  contactInfo: string | null;
  address: string | null;
  isActive: boolean;
  medicineCount: number;
}

export interface GenericMedicine {
  id: string;
  name: string;
  therapeuticClass: string | null;
  description: string | null;
  isActive: boolean;
  medicineCount: number;
}

export interface MedicineUnit {
  id: string;
  name: string;
  abbreviation: string;
  conversionFactor: number;
  isActive: boolean;
  medicineCount: number;
}

export interface TaxRate {
  id: string;
  name: string;
  rateBps: number;
  isDefault: boolean;
  isActive: boolean;
}

export interface Branch {
  id: string;
  code: string;
  name: string;
  address: string | null;
  phone: string | null;
  isDefault: boolean;
  isActive: boolean;
}

export interface Medicine {
  id: string;
  sku: string;
  name: string;
  brandName: string | null;
  genericId: string | null;
  genericName: string | null;
  manufacturerId: string | null;
  manufacturerName: string | null;
  categoryId: string | null;
  categoryName: string | null;
  dosageForm: string | null;
  strength: string | null;
  packaging: string | null;
  baseUnitId: string | null;
  unitName: string | null;
  unitAbbr: string | null;
  packSize: number;
  stripsPerBox?: number;
  tabletsPerStrip?: number;
  barcode: string | null;
  defaultPurchasePriceMinor: number;
  defaultSellingPriceMinor: number;
  taxRateId: string | null;
  taxRateName: string | null;
  taxRateBps: number;
  reorderLevel: number;
  prescriptionType: "OTC" | "RX" | "CONTROLLED";
  isActive: boolean;
  description: string | null;
  rackLocation?: string | null;
  sellableStock: number;
  expiredStock: number;
  quarantinedStock: number;
  batchCount: number;
  createdAt: string;
  updatedAt: string;
}

export interface MedicineFilter {
  search?: string;
  categoryId?: string;
  manufacturerId?: string;
  genericId?: string;
  dosageForm?: string;
  isActive?: boolean;
}

export interface UpsertMedicineInput {
  id?: string;
  sku?: string;
  name: string;
  brandName?: string;
  genericId?: string;
  manufacturerId?: string;
  categoryId?: string;
  dosageForm?: string;
  strength?: string;
  packaging?: string;
  baseUnitId?: string;
  packSize?: number;
  stripsPerBox?: number;
  tabletsPerStrip?: number;
  barcode?: string;
  defaultPurchasePriceMinor: number;
  defaultSellingPriceMinor: number;
  taxRateId?: string;
  reorderLevel: number;
  prescriptionType: "OTC" | "RX" | "CONTROLLED";
  isActive?: boolean;
  description?: string;
  rackLocation?: string;
}

export interface CsvMedicineRow {
  rowNumber: number;
  name: string;
  brandName: string | null;
  genericName: string | null;
  manufacturerName: string | null;
  categoryName: string | null;
  dosageForm: string | null;
  strength: string | null;
  packaging: string | null;
  unitName: string | null;
  packSize: number;
  stripsPerBox?: number;
  tabletsPerStrip?: number;
  barcode: string | null;
  defaultPurchasePriceMinor: number;
  defaultSellingPriceMinor: number;
  reorderLevel: number;
  prescriptionType: string;
  isActive: boolean;
  description: string | null;
}

export interface CsvIssueRow {
  rowNumber: number;
  name: string;
  barcode: string | null;
  reason: string;
}

export interface CsvImportPreview {
  totalRows: number;
  validRows: CsvMedicineRow[];
  invalidRows: CsvIssueRow[];
  duplicateRows: CsvIssueRow[];
}

export interface CsvImportSummary {
  importedCount: number;
  skippedDuplicates: number;
}

export interface Batch {
  id: string;
  medicineId: string;
  medicineName: string;
  medicineSku: string;
  categoryName: string | null;
  branchId: string;
  branchName: string;
  batchNumber: string;
  manufacturingDate: string | null;
  expiryDate: string;
  purchaseCostMinor: number;
  sellingPriceMinor: number;
  supplierId: string | null;
  supplierName: string | null;
  goodsReceiptItemId: string | null;
  status: string;
  expiryState: ExpiryState;
  daysToExpiry: number;
  quantityOnHand: number;
  reservedQuantity: number;
  availableQuantity: number;
  costValueMinor: number;
  quarantineReason: string | null;
  writtenOffReason: string | null;
  createdAt: string;
  updatedAt: string;
}

export interface BatchFilter {
  medicineId?: string;
  branchId?: string;
  expiryFilter?: string;
  search?: string;
  warningDays?: number;
}

export interface CreateBatchInput {
  medicineId: string;
  branchId?: string;
  batchNumber: string;
  manufacturingDate?: string;
  expiryDate: string;
  purchaseCostMinor: number;
  sellingPriceMinor: number;
  initialQuantity: number;
  supplierId?: string;
  notes?: string;
}

export interface StockMovement {
  id: string;
  branchId: string;
  branchName: string;
  medicineId: string;
  medicineName: string;
  batchId: string;
  batchNumber: string;
  movementType: string;
  quantityDelta: number;
  previousQuantity: number;
  balanceAfter: number;
  unitCostMinor: number;
  referenceType: string;
  referenceId: string;
  reason: string;
  createdByUsername: string;
  createdAt: string;
}

export interface StockAdjustment {
  id: string;
  adjustmentNo: string;
  branchName: string;
  medicineId: string;
  medicineName: string;
  batchId: string;
  batchNumber: string;
  quantityDelta: number;
  reasonCode: string;
  notes: string | null;
  createdByUsername: string;
  createdAt: string;
}

export interface StockTransferItem {
  id: string;
  medicineId: string;
  medicineName: string;
  batchId: string;
  batchNumber: string;
  expiryDate: string;
  quantity: number;
}

export interface StockTransfer {
  id: string;
  transferNo: string;
  fromBranchId: string;
  fromBranchName: string;
  toBranchId: string;
  toBranchName: string;
  status: "DRAFT" | "APPROVED" | "IN_TRANSIT" | "RECEIVED" | "CANCELLED";
  notes: string | null;
  createdByUsername: string;
  approvedAt: string | null;
  dispatchedAt: string | null;
  receivedAt: string | null;
  cancelledAt: string | null;
  createdAt: string;
  items: StockTransferItem[];
}

export interface MedicineValuationRow {
  medicineId: string;
  medicineName: string;
  categoryName: string | null;
  sellableQty: number;
  sellableCostMinor: number;
  expiredQty: number;
  expiredCostMinor: number;
  quarantinedQty: number;
  quarantinedCostMinor: number;
}

export interface CategoryValuationRow {
  categoryName: string;
  sellableQty: number;
  sellableCostMinor: number;
  expiredCostMinor: number;
  quarantinedCostMinor: number;
}

export interface InventoryValuation {
  businessDate: string;
  warningDays: number;
  totalSellableQty: number;
  totalSellableCostMinor: number;
  nearExpiryQty: number;
  nearExpiryCostMinor: number;
  expiredQty: number;
  expiredCostMinor: number;
  quarantinedQty: number;
  quarantinedCostMinor: number;
  writtenOffQty: number;
  medicineBreakdown: MedicineValuationRow[];
  categoryBreakdown: CategoryValuationRow[];
}
