import "@testing-library/jest-dom/vitest";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { SuppliersPage } from "./SuppliersPage";
import { purchasingApi, suppliersApi } from "@/lib/ipc";
import type { PharmacyProfile, SessionUser } from "@/types/core";
import type { Supplier } from "@/types/purchasing";

vi.mock("@/lib/ipc", async (importOriginal) => {
  const actual = await importOriginal<typeof import("@/lib/ipc")>();
  return {
    ...actual,
    suppliersApi: {
      ...actual.suppliersApi,
      list: vi.fn(),
      upsert: vi.fn(),
      listLedger: vi.fn(),
      reconcileLedger: vi.fn(),
    },
    purchasingApi: {
      ...actual.purchasingApi,
      listPurchaseInvoices: vi.fn(),
      listSupplierPayments: vi.fn(),
      listPurchaseReturns: vi.fn(),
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
  permissions: ["supplier.view", "supplier.manage", "supplier.ledger.view"],
  isLocked: false,
  loggedInAt: "2026-11-29T10:00:00Z",
};

const SAMPLE_SUPP: Supplier = {
  id: "sup-1",
  code: "SUP-001",
  name: "MediLink Distributors",
  companyName: "MediLink Pvt Ltd",
  contactPerson: "Tariq",
  phone: "0321-5550011",
  email: null,
  address: null,
  city: "Lahore",
  taxNo: null,
  openingBalanceMinor: 50000,
  outstandingBalanceMinor: 50000,
  totalInvoicedMinor: 0,
  totalPaidMinor: 0,
  totalReturnedMinor: 0,
  invoiceCount: 0,
  notes: null,
  isActive: true,
  createdAt: "2026-11-29T10:00:00Z",
  updatedAt: "2026-11-29T10:00:00Z",
};

beforeEach(() => {
  vi.mocked(purchasingApi.listPurchaseInvoices).mockResolvedValue([]);
  vi.mocked(purchasingApi.listSupplierPayments).mockResolvedValue([]);
  vi.mocked(purchasingApi.listPurchaseReturns).mockResolvedValue([]);
});

afterEach(() => {
  cleanup();
  vi.clearAllMocks();
});

describe("SuppliersPage", () => {
  it("renders suppliers, validates supplier form opening balance, and displays ledger reconciliation", async () => {
    vi.mocked(suppliersApi.list).mockResolvedValue([SAMPLE_SUPP]);
    vi.mocked(suppliersApi.listLedger).mockResolvedValue([
      {
        id: "led-1",
        supplierId: "sup-1",
        entryDate: "2026-11-29",
        entryType: "OPENING_BALANCE",
        debitMinor: 0,
        creditMinor: 50000,
        balanceAfterMinor: 50000,
        referenceType: "supplier",
        referenceId: "sup-1",
        notes: "Supplier opening balance",
        createdByUsername: "admin",
        createdAt: "2026-11-29T10:00:00Z",
      },
    ]);
    vi.mocked(suppliersApi.reconcileLedger).mockResolvedValue({
      ledgerNetBalanceMinor: 50000,
      latestEntryBalanceMinor: 50000,
      reconciles: true,
    });

    render(<SuppliersPage pharmacy={PHARMACY} session={SESSION} />);

    await waitFor(() => {
      expect(screen.getByText("MediLink Distributors")).toBeInTheDocument();
    });

    // Open Ledger Detail modal
    fireEvent.click(screen.getByTitle("View Ledger & History"));
    await waitFor(() => {
      expect(screen.getByText("Reconciled")).toBeInTheDocument();
    });
    expect(screen.getByText("OPENING_BALANCE")).toBeInTheDocument();
    fireEvent.click(screen.getByLabelText("Close dialog"));

    // Open Add Supplier & check validation
    fireEvent.click(screen.getByText("Add Supplier"));
    fireEvent.change(screen.getByLabelText("Supplier Name *"), {
      target: { value: "New Dist" },
    });
    fireEvent.change(screen.getByLabelText("Opening Balance (Rs.)"), {
      target: { value: "abc" },
    });
    fireEvent.click(screen.getByText("Create Supplier"));
    expect(
      await screen.findByText("Opening balance must be a valid decimal (e.g. 500.00).")
    ).toBeInTheDocument();
    expect(suppliersApi.upsert).not.toHaveBeenCalled();
  });

  it("displays backend load errors gracefully", async () => {
    vi.mocked(suppliersApi.list).mockRejectedValue(new Error("DB error"));
    render(<SuppliersPage pharmacy={PHARMACY} session={SESSION} />);
    await waitFor(() => {
      expect(screen.getByText("Failed to load suppliers.")).toBeInTheDocument();
    });
  });
});
