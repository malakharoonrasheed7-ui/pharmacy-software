export interface ReferenceMedicine {
  id: string;
  sku: string | null;
  barcode: string | null;
  name: string;
  brandName: string | null;
  genericName: string | null;
  categoryName: string | null;
  manufacturerName: string | null;
  dosageForm: string | null;
  strength: string | null;
  packSize: number;
  stripsPerBox?: number;
  tabletsPerStrip?: number;
  defaultPurchasePriceMinor: number;
  defaultSellingPriceMinor: number;
  prescriptionType: string;
}

export interface ReferenceCatalogStats {
  totalCount: number;
  lastUpdatedAt: string | null;
}

export interface ReferenceImportSummary {
  totalRows: number;
  insertedCount: number;
  updatedCount: number;
  skippedCount: number;
}
