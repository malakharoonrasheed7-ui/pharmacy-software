import "@testing-library/jest-dom/vitest";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { PurchasesPage } from "./PurchasesPage";
import { medicineApi, purchasingApi, suppliersApi } from "@/lib/ipc";
import type { PharmacyProfile, SessionUser } from "@/types/core";
import type { Medicine } from "@/types/inventory";
import type { GoodsReceipt, PurchaseOrder, Supplier } from "@/types/purchasing";

vi.mock("@/lib/ipc", async (importOriginal) => {
  const actual = await importOriginal<typeof import("@/lib/ipc")>();
  return {
    ...actual,
    suppliersApi: { ...actual.suppliersApi, list: vi.fn() },
    medicineApi: { ...actual.medicineApi, list: vi.fn() },
    purchasingApi: {
      ...actual.purchasingApi,
      listPurchaseOrders: vi.fn(),
      listGoodsReceipts: vi.fn(),
      listPurchaseInvoices: vi.fn(),
      listSupplierPayments: vi.fn(),
      listPurchaseReturns: vi.fn(),
      upsertPurchaseOrder: vi.fn(),
      receiveGoods: vi.fn(),
      recordSupplierPayment: vi.fn(),
      createPurchaseReturn: vi.fn(),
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
  permissions: [
    "purchase.view",
    "purchase.create",
    "purchase.approve",
    "purchase.receive",
    "purchase.invoice.view",
    "purchase.payment.create",
    "purchase.payment.reverse",
    "purchase.return.create",
  ],
  isLocked: false,
  loggedInAt: "2026-11-29T10:00:00Z",
};

const SUPPLIER: Supplier = {
  id: "sup-1",
  code: "SUP-1",
  name: "PharmaSupply Co",
  companyName: null,
  contactPerson: null,
  phone: null,
  email: null,
  address: null,
  city: null,
  taxNo: null,
  openingBalanceMinor: 0,
  outstandingBalanceMinor: 0,
  totalInvoicedMinor: 0,
  totalPaidMinor: 0,
  totalReturnedMinor: 0,
  invoiceCount: 0,
  notes: null,
  isActive: true,
  createdAt: "2026-11-29T10:00:00Z",
  updatedAt: "2026-11-29T10:00:00Z",
};

const MED: Medicine = {
  id: "med-1",
  sku: "MED-1",
  name: "Risek",
  brandName: "Risek",
  genericId: null,
  genericName: "Omeprazole",
  manufacturerId: null,
  manufacturerName: null,
  categoryId: null,
  categoryName: null,
  dosageForm: "Capsule",
  strength: "20mg",
  packaging: null,
  baseUnitId: null,
  unitName: "Capsule",
  unitAbbr: "Cap",
  packSize: 14,
  barcode: null,
  defaultPurchasePriceMinor: 15000,
  defaultSellingPriceMinor: 20000,
  taxRateId: null,
  taxRateName: null,
  taxRateBps: 0,
  reorderLevel: 10,
  prescriptionType: "RX",
  isActive: true,
  description: null,
  sellableStock: 0,
  expiredStock: 0,
  quarantinedStock: 0,
  batchCount: 0,
  createdAt: "2026-11-29T10:00:00Z",
  updatedAt: "2026-11-29T10:00:00Z",
};

const PO: PurchaseOrder = {
  id: "po-1",
  poNumber: "PO-1001",
  branchId: "br-1",
  branchName: "Main Branch",
  supplierId: "sup-1",
  supplierName: "PharmaSupply Co",
  orderDate: "2026-11-29",
  expectedDate: null,
  status: "ORDERED",
  subtotalMinor: 150000,
  discountMinor: 0,
  taxMinor: 0,
  totalMinor: 150000,
  notes: null,
  createdByUsername: "admin",
  createdAt: "2026-11-29T10:00:00Z",
  items: [
    {
      id: "poi-1",
      medicineId: "med-1",
      medicineName: "Risek",
      medicineSku: "MED-1",
      unitId: null,
      unitName: null,
      orderedQty: 10,
      receivedQty: 0,
      remainingQty: 10,
      unitCostMinor: 15000,
      discountMinor: 0,
      taxRateBps: 0,
      taxMinor: 0,
      lineTotalMinor: 150000,
    },
  ],
};

const GRN: GoodsReceipt = {
  id: "grn-1",
  grnNumber: "GRN-1001",
  poId: "po-1",
  poNumber: "PO-1001",
  branchId: "br-1",
  branchName: "Main Branch",
  supplierId: "sup-1",
  supplierName: "PharmaSupply Co",
  supplierInvoiceNo: "SUP-99",
  receivedDate: "2026-11-29",
  subtotalMinor: 150000,
  discountMinor: 0,
  taxMinor: 0,
  totalMinor: 150000,
  invoiceId: "inv-1",
  invoiceNumber: "PINV-1001",
  notes: null,
  receivedByUsername: "admin",
  createdAt: "2026-11-29T10:00:00Z",
  items: [
    {
      id: "gri-1",
      poItemId: "poi-1",
      medicineId: "med-1",
      medicineName: "Risek",
      batchId: "b-1",
      batchNumber: "RSK-1",
      manufacturingDate: null,
      expiryDate: "2027-11-29",
      quantityReceived: 10,
      bonusQuantity: 0,
      returnedQty: 0,
      returnableQty: 10,
      batchAvailableQty: 10,
      unitCostMinor: 15000,
      sellingPriceMinor: 20000,
      discountMinor: 0,
      taxMinor: 0,
      lineTotalMinor: 150000,
    },
  ],
};

beforeEach(() => {
  vi.mocked(suppliersApi.list).mockResolvedValue([SUPPLIER]);
  vi.mocked(medicineApi.list).mockResolvedValue([MED]);
  vi.mocked(purchasingApi.listPurchaseOrders).mockResolvedValue([PO]);
  vi.mocked(purchasingApi.listGoodsReceipts).mockResolvedValue([GRN]);
  vi.mocked(purchasingApi.listPurchaseInvoices).mockResolvedValue([]);
  vi.mocked(purchasingApi.listSupplierPayments).mockResolvedValue([]);
  vi.mocked(purchasingApi.listPurchaseReturns).mockResolvedValue([]);
});

afterEach(() => {
  cleanup();
  vi.clearAllMocks();
});

describe("PurchasesPage", () => {
  it("supports PO receiving modal, payment validation, and purchase return validation", async () => {
    render(<PurchasesPage pharmacy={PHARMACY} session={SESSION} />);

    await waitFor(() => {
      expect(screen.getByText("PO-1001")).toBeInTheDocument();
    });

    // Click Receive on ORDERED PO
    fireEvent.click(screen.getByText("Receive"));
    expect(screen.getByText("Receive Goods (GRN)")).toBeInTheDocument();
    fireEvent.click(screen.getByText("Cancel"));

    // Switch to Supplier Payments and validate negative/empty amount
    fireEvent.click(screen.getByText(/Supplier Payments/));
    fireEvent.click(screen.getByText("Record Payment"));
    fireEvent.change(screen.getByLabelText("Amount (Rs.) *"), {
      target: { value: "0" },
    });
    fireEvent.click(screen.getByText("Post Payment"));
    expect(
      await screen.findByText("Select a supplier and enter a positive payment amount.")
    ).toBeInTheDocument();
    fireEvent.click(screen.getByText("Cancel"));

    // Switch to Purchase Returns and validate mandatory reason
    fireEvent.click(screen.getByText(/Purchase Returns/));
    fireEvent.click(screen.getByText("New Purchase Return"));
    fireEvent.change(screen.getByLabelText("Return Notes / Description *"), {
      target: { value: "no" },
    });
    fireEvent.click(screen.getByText("Confirm Purchase Return"));
    expect(
      await screen.findByText("Return reason (at least 3 characters) is required.")
    ).toBeInTheDocument();
  });
});
