import { describe, expect, it } from "vitest";
import {
  parseMedicineScanPayload,
  searchOfflineMedicineTemplates,
} from "@/lib/medicineQrParser";
import type { Medicine } from "@/types/inventory";

describe("medicineQrParser", () => {
  it("parses parenthesized GS1 QR/DataMatrix with GTIN, expiry, and batch", () => {
    const parsed = parseMedicineScanPayload("(01)08901001001(17)270630(10)LOT-99A");
    expect(parsed.format).toBe("GS1");
    expect(parsed.barcode).toBe("08901001001");
    expect(parsed.expiryDate).toBe("2027-06-30");
    expect(parsed.batchNumber).toBe("LOT-99A");
  });

  it("parses FNC1 ASCII GS delimited GS1 payload", () => {
    const parsed = parseMedicineScanPayload("01089010010012341728123110BATCH77\x1d21SER001");
    expect(parsed.format).toBe("GS1");
    expect(parsed.barcode).toBe("08901001001234");
    expect(parsed.expiryDate).toBe("2028-12-31");
    expect(parsed.batchNumber).toBe("BATCH77");
  });

  it("parses JSON QR payload with name, category, expiry, and price", () => {
    const parsed = parseMedicineScanPayload(
      JSON.stringify({
        name: "Augmentin 625mg",
        category: "Antibiotic",
        batch: "AUG-12",
        expiry: "2027-09-15",
        cost: "290.00",
        price: "350.00",
        qty: 20,
      })
    );
    expect(parsed.format).toBe("JSON");
    expect(parsed.name).toBe("Augmentin 625mg");
    expect(parsed.categoryName).toBe("Antibiotic");
    expect(parsed.batchNumber).toBe("AUG-12");
    expect(parsed.expiryDate).toBe("2027-09-15");
    expect(parsed.sellingPrice).toBe("350.00");
    expect(parsed.quantity).toBe(20);
  });

  it("searches both local catalog and offline reference medicines by name", () => {
    const local: Medicine[] = [
      {
        id: "m-1",
        sku: "SKU-1",
        name: "Custom Paracetamol 500mg",
        brandName: "Custom",
        genericId: null,
        genericName: "Paracetamol",
        manufacturerId: null,
        manufacturerName: null,
        categoryId: null,
        categoryName: "Analgesic",
        dosageForm: "Tablet",
        strength: "500mg",
        packaging: null,
        baseUnitId: null,
        unitName: "Strip",
        unitAbbr: "Strip",
        packSize: 10,
        barcode: "111222333",
        defaultPurchasePriceMinor: 2500,
        defaultSellingPriceMinor: 3200,
        taxRateId: null,
        taxRateName: null,
        taxRateBps: 0,
        reorderLevel: 5,
        prescriptionType: "OTC",
        isActive: true,
        description: null,
        sellableStock: 10,
        expiredStock: 0,
        quarantinedStock: 0,
        batchCount: 1,
        createdAt: "2026-01-01T00:00:00Z",
        updatedAt: "2026-01-01T00:00:00Z",
      },
    ];

    const matches = searchOfflineMedicineTemplates("Paracetamol", local);
    expect(matches.some((m) => m.source === "LOCAL_CATALOG")).toBe(true);
    expect(matches.some((m) => m.source === "OFFLINE_REFERENCE" && m.name.includes("Panadol"))).toBe(
      true
    );
  });

  it("parses GS1 DataMatrix without FNC1/GS separators (01 + 21 + 17 + 10)", () => {
    const parsed = parseMedicineScanPayload(
      "010896400139934621035001326233155732581729070010R270071"
    );
    expect(parsed.format).toBe("GS1");
    expect(parsed.barcode).toBe("08964001399346");
    expect(parsed.expiryDate).toBe("2029-07-31");
    expect(parsed.batchNumber).toBe("R270071");
  });
});
