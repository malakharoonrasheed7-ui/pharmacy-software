import "@testing-library/jest-dom/vitest";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { MedicinesPage } from "./MedicinesPage";
import { medicineApi, taxonomyApi } from "@/lib/ipc";
import type { PharmacyProfile, SessionUser } from "@/types/core";
import type { Medicine } from "@/types/inventory";

vi.mock("@/lib/ipc", async (importOriginal) => {
  const actual = await importOriginal<typeof import("@/lib/ipc")>();
  return {
    ...actual,
    medicineApi: {
      ...actual.medicineApi,
      list: vi.fn(),
      upsert: vi.fn(),
      setActive: vi.fn(),
      exportCsv: vi.fn(),
      previewCsv: vi.fn(),
      commitCsv: vi.fn(),
    },
    taxonomyApi: {
      ...actual.taxonomyApi,
      listCategories: vi.fn(),
      listManufacturers: vi.fn(),
      listGenerics: vi.fn(),
      listUnits: vi.fn(),
      listTaxRates: vi.fn(),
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

const OWNER_SESSION: SessionUser = {
  userId: "u-1",
  branchId: "br-1",
  username: "admin",
  fullName: "Dr. Haroon",
  roles: ["OWNER"],
  permissions: ["medicine.view", "medicine.manage", "medicine.import", "medicine.export"],
  isLocked: false,
  loggedInAt: "2026-11-29T10:00:00Z",
};

const SAMPLE_MED: Medicine = {
  id: "m-1",
  sku: "MED-001",
  name: "Panadol",
  brandName: "Panadol",
  genericId: "g-1",
  genericName: "Paracetamol",
  manufacturerId: "mfr-1",
  manufacturerName: "GSK",
  categoryId: "cat-1",
  categoryName: "Tablets & Capsules",
  dosageForm: "Tablet",
  strength: "500mg",
  packaging: "10x10",
  baseUnitId: "u-tab",
  unitName: "Tablet",
  unitAbbr: "Tab",
  packSize: 10,
  barcode: "896400111",
  defaultPurchasePriceMinor: 3000,
  defaultSellingPriceMinor: 3800,
  taxRateId: "tax-exempt",
  taxRateName: "Tax Exempt (0%)",
  taxRateBps: 0,
  reorderLevel: 20,
  prescriptionType: "OTC",
  isActive: true,
  description: null,
  sellableStock: 15,
  expiredStock: 0,
  quarantinedStock: 0,
  batchCount: 1,
  createdAt: "2026-11-29T10:00:00Z",
  updatedAt: "2026-11-29T10:00:00Z",
};

beforeEach(() => {
  vi.mocked(taxonomyApi.listCategories).mockResolvedValue([]);
  vi.mocked(taxonomyApi.listManufacturers).mockResolvedValue([]);
  vi.mocked(taxonomyApi.listGenerics).mockResolvedValue([]);
  vi.mocked(taxonomyApi.listUnits).mockResolvedValue([]);
  vi.mocked(taxonomyApi.listTaxRates).mockResolvedValue([
    { id: "tax-exempt", name: "Tax Exempt (0%)", rateBps: 0, isDefault: true, isActive: true },
  ]);
});

afterEach(() => {
  cleanup();
  vi.clearAllMocks();
});

describe("MedicinesPage", () => {
  it("renders medicine rows, handles search filter, and shows empty state", async () => {
    vi.mocked(medicineApi.list).mockResolvedValue([SAMPLE_MED]);

    render(<MedicinesPage pharmacy={PHARMACY} session={OWNER_SESSION} />);

    await waitFor(() => {
      expect(screen.getByText("Panadol")).toBeInTheDocument();
    });
    expect(screen.getByText("Low")).toBeInTheDocument();

    vi.mocked(medicineApi.list).mockResolvedValue([]);
    const searchInput = screen.getByPlaceholderText(
      "Search by medicine, brand, generic, barcode, or SKU..."
    );
    fireEvent.change(searchInput, { target: { value: "NonExistent" } });

    await waitFor(() => {
      expect(
        screen.getByText("No medicines match your criteria. Add a medicine or import from CSV.")
      ).toBeInTheDocument();
    });
  });

  it("validates medicine form price input and displays backend errors", async () => {
    vi.mocked(medicineApi.list).mockResolvedValue([]);

    render(<MedicinesPage pharmacy={PHARMACY} session={OWNER_SESSION} />);

    await waitFor(() => {
      expect(screen.getByText("Add Medicine")).toBeInTheDocument();
    });
    fireEvent.click(screen.getByText("Add Medicine"));

    fireEvent.change(screen.getByLabelText("Medicine Name *"), {
      target: { value: "Augmentin" },
    });
    fireEvent.change(screen.getByLabelText("Purchase (PKR)"), {
      target: { value: "bad-price" },
    });
    fireEvent.click(screen.getByText("Create Medicine"));

    expect(
      await screen.findByText("Prices must be valid non-negative decimals (e.g. 125.50).")
    ).toBeInTheDocument();
    expect(medicineApi.upsert).not.toHaveBeenCalled();
  });

  it("displays load errors gracefully", async () => {
    vi.mocked(medicineApi.list).mockRejectedValue(
      new Error("Database unavailable")
    );

    render(<MedicinesPage pharmacy={PHARMACY} session={OWNER_SESSION} />);

    await waitFor(() => {
      expect(screen.getByText("Failed to load medicines.")).toBeInTheDocument();
    });
  });
});
