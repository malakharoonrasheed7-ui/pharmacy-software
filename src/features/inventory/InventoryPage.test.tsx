import "@testing-library/jest-dom/vitest";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { InventoryPage } from "./InventoryPage";
import { inventoryApi, medicineApi, taxonomyApi } from "@/lib/ipc";
import type { PharmacyProfile, SessionUser } from "@/types/core";
import type { Batch, Medicine } from "@/types/inventory";

vi.mock("@/lib/ipc", async (importOriginal) => {
  const actual = await importOriginal<typeof import("@/lib/ipc")>();
  return {
    ...actual,
    inventoryApi: {
      ...actual.inventoryApi,
      listBatches: vi.fn(),
      listAdjustments: vi.fn(),
      listMovements: vi.fn(),
      listTransfers: vi.fn(),
      getValuation: vi.fn(),
      createAdjustment: vi.fn(),
    },
    medicineApi: {
      ...actual.medicineApi,
      list: vi.fn(),
    },
    taxonomyApi: {
      ...actual.taxonomyApi,
      listBranches: vi.fn(),
    },
  };
});

const PHARMACY: PharmacyProfile = {
  id: "ph-1",
  name: "Al-Shifa Pharmacy",
  ownerName: "Dr. Haroon",
  phone: null,
  address: null,
  licenseNo: null,
  currencyCode: "PKR",
  currencySymbol: "Rs.",
  timezone: "Asia/Karachi",
  inactivityLockMinutes: 15,
};

const SESSION: SessionUser = {
  userId: "u-1",
  branchId: "br-1",
  username: "admin",
  fullName: "Dr. Haroon",
  roles: ["OWNER"],
  permissions: ["inventory.view", "inventory.adjust", "inventory.transfer"],
  isLocked: false,
  loggedInAt: "2026-11-29T10:00:00Z",
};

const SAMPLE_MED: Medicine = {
  id: "m-1",
  sku: "MED-001",
  name: "Augmentin",
  brandName: "Augmentin",
  genericId: null,
  genericName: "Co-Amoxiclav",
  manufacturerId: null,
  manufacturerName: "GSK",
  categoryId: null,
  categoryName: "Tablets",
  dosageForm: "Tablet",
  strength: "625mg",
  packaging: null,
  baseUnitId: null,
  unitName: "Tablet",
  unitAbbr: "Tab",
  packSize: 6,
  barcode: null,
  defaultPurchasePriceMinor: 20000,
  defaultSellingPriceMinor: 25000,
  taxRateId: null,
  taxRateName: null,
  taxRateBps: 0,
  reorderLevel: 10,
  prescriptionType: "RX",
  isActive: true,
  description: null,
  sellableStock: 10,
  expiredStock: 0,
  quarantinedStock: 0,
  batchCount: 1,
  createdAt: "2026-11-29T10:00:00Z",
  updatedAt: "2026-11-29T10:00:00Z",
};

const SAMPLE_BATCH: Batch = {
  id: "b-1",
  medicineId: "m-1",
  medicineName: "Augmentin",
  medicineSku: "MED-001",
  categoryName: "Tablets",
  branchId: "br-1",
  branchName: "Main Branch",
  batchNumber: "AUG-99",
  manufacturingDate: null,
  expiryDate: "2027-06-01",
  purchaseCostMinor: 20000,
  sellingPriceMinor: 25000,
  supplierId: null,
  supplierName: null,
  goodsReceiptItemId: null,
  status: "ACTIVE",
  expiryState: "SELLABLE",
  daysToExpiry: 184,
  quantityOnHand: 10,
  reservedQuantity: 0,
  availableQuantity: 10,
  costValueMinor: 200000,
  quarantineReason: null,
  writtenOffReason: null,
  createdAt: "2026-11-29T10:00:00Z",
  updatedAt: "2026-11-29T10:00:00Z",
};

beforeEach(() => {
  vi.mocked(inventoryApi.listBatches).mockResolvedValue([SAMPLE_BATCH]);
  vi.mocked(medicineApi.list).mockResolvedValue([SAMPLE_MED]);
  vi.mocked(taxonomyApi.listBranches).mockResolvedValue([
    {
      id: "br-1",
      code: "MAIN",
      name: "Main Branch",
      address: null,
      phone: null,
      isDefault: true,
      isActive: true,
    },
  ]);
  vi.mocked(inventoryApi.listAdjustments).mockResolvedValue([]);
  vi.mocked(inventoryApi.listMovements).mockResolvedValue([]);
  vi.mocked(inventoryApi.listTransfers).mockResolvedValue([]);
  vi.mocked(inventoryApi.getValuation).mockResolvedValue({
    businessDate: "2026-11-29",
    warningDays: 90,
    totalSellableQty: 10,
    totalSellableCostMinor: 200000,
    nearExpiryQty: 0,
    nearExpiryCostMinor: 0,
    expiredQty: 0,
    expiredCostMinor: 0,
    quarantinedQty: 0,
    quarantinedCostMinor: 0,
    writtenOffQty: 0,
    medicineBreakdown: [],
    categoryBreakdown: [],
  });
});

afterEach(() => {
  cleanup();
  vi.clearAllMocks();
});

describe("InventoryPage", () => {
  it("validates stock adjustment requires batch and reason, and shows single-branch transfer empty state", async () => {
    render(<InventoryPage pharmacy={PHARMACY} session={SESSION} />);

    await waitFor(() => {
      expect(screen.getByText("AUG-99")).toBeInTheDocument();
    });

    // Click adjust icon on row -> jumps to Stock Adjustments with batch pre-selected
    fireEvent.click(screen.getByTitle("Adjust Batch Stock"));
    expect(screen.getByText("New Stock Adjustment")).toBeInTheDocument();

    fireEvent.change(screen.getByLabelText("Qty Change (+/-) *"), {
      target: { value: "0" },
    });
    fireEvent.change(screen.getByLabelText("Mandatory Notes / Reason *"), {
      target: { value: "ok" },
    });
    fireEvent.click(screen.getByText("Apply Stock Adjustment"));

    expect(
      await screen.findByText("Quantity change must be a non-zero integer (e.g. -2 or +5).")
    ).toBeInTheDocument();
    expect(inventoryApi.createAdjustment).not.toHaveBeenCalled();

    // Check Stock Transfers single-branch empty state
    fireEvent.click(screen.getByText(/Stock Transfers/));
    expect(screen.getByText("Single-Branch Installation")).toBeInTheDocument();
  });
});
