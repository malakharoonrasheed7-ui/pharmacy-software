import "@testing-library/jest-dom/vitest";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { PosPage } from "./PosPage";
import { IpcError, posApi } from "@/lib/ipc";
import type { PharmacyProfile, SessionUser } from "@/types/core";
import type {
  CashSession,
  HeldSale,
  PosCustomer,
  PosSearchMedicine,
  ReceiptPayload,
  Sale,
  SalesReturn,
} from "@/types/pos";

vi.mock("@/lib/ipc", async (importOriginal) => {
  const actual = await importOriginal<typeof import("@/lib/ipc")>();
  return {
    ...actual,
    posApi: {
      ...actual.posApi,
      searchMedicines: vi.fn(),
      lookupBarcode: vi.fn(),
      listCustomers: vi.fn(),
      createQuickCustomer: vi.fn(),
      listCashSessions: vi.fn(),
      getActiveCashSession: vi.fn(),
      openCashSession: vi.fn(),
      closeCashSession: vi.fn(),
      holdSale: vi.fn(),
      listHeldSales: vi.fn(),
      resumeHeldSale: vi.fn(),
      cancelHeldSale: vi.fn(),
      checkoutSale: vi.fn(),
      listSales: vi.fn(),
      getSaleDetail: vi.fn(),
      createSalesReturn: vi.fn(),
      listSalesReturns: vi.fn(),
      getReceipt: vi.fn(),
      reprintReceipt: vi.fn(),
    },
  };
});

const PHARMACY: PharmacyProfile = {
  id: "ph-1",
  name: "Al-Shifa Pharmacy",
  ownerName: "Dr. Haroon",
  phone: "0300-1112223",
  address: "Main Boulevard, Lahore",
  licenseNo: "PH-9988",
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
    "pos.access",
    "pos.sale.create",
    "pos.sale.view",
    "pos.sale.hold",
    "pos.discount.apply",
    "pos.credit.authorize",
    "pos.return.create",
    "pos.refund.create",
    "pos.cash_session.open",
    "pos.cash_session.close",
    "pos.cash_session.view",
    "pos.receipt.reprint",
    "customer.manage",
  ],
  isLocked: false,
  loggedInAt: "2026-11-29T10:00:00Z",
};

const WALK_IN: PosCustomer = {
  id: "cust-walk-in",
  code: "WALK-IN",
  name: "Walk-In Customer",
  phone: null,
  creditLimitMinor: 0,
  currentBalanceMinor: 0,
  isWalkIn: true,
};

const CREDIT_CUST: PosCustomer = {
  id: "cust-1",
  code: "CUST-1",
  name: "Mr. Bilal",
  phone: "0321-5550001",
  creditLimitMinor: 100000,
  currentBalanceMinor: 0,
  isWalkIn: false,
};

const OPEN_CASH_SESSION: CashSession = {
  id: "cs-1",
  registerId: "reg-1",
  registerName: "Main Counter",
  openedByUsername: "admin",
  closedByUsername: null,
  openedAt: "2026-11-29T09:00:00Z",
  closedAt: null,
  openingCashMinor: 50000,
  cashSalesMinor: 0,
  cashRefundsMinor: 0,
  expectedCashMinor: 50000,
  countedCashMinor: null,
  varianceMinor: null,
  status: "OPEN",
  notes: null,
};

const SEARCH_MED: PosSearchMedicine = {
  medicineId: "med-1",
  sku: "MED-1",
  name: "Risek",
  brandName: "Risek",
  genericName: "Omeprazole",
  manufacturerName: "Getz",
  strength: "20mg",
  dosageForm: "Capsule",
  barcode: "8961001",
  taxRateBps: 0,
  prescriptionType: "OTC",
  defaultSellingPriceMinor: 25000,
  totalAvailableQty: 15,
  eligibleBatches: [
    {
      batchId: "b-fefo",
      batchNumber: "LOT-JAN",
      expiryDate: "2027-01-31",
      expiryState: "NEAR_EXPIRY",
      daysToExpiry: 63,
      availableQty: 5,
      purchaseCostMinor: 18000,
      sellingPriceMinor: 25000,
      isFefoRecommended: true,
    },
    {
      batchId: "b-later",
      batchNumber: "LOT-DEC",
      expiryDate: "2027-12-31",
      expiryState: "SELLABLE",
      daysToExpiry: 397,
      availableQty: 10,
      purchaseCostMinor: 18000,
      sellingPriceMinor: 26000,
      isFefoRecommended: false,
    },
  ],
};

const COMPLETED_SALE: Sale = {
  id: "sale-1",
  invoiceNumber: "INV-1001",
  branchId: "br-1",
  customerId: "cust-walk-in",
  customerName: "Walk-In Customer",
  cashSessionId: "cs-1",
  cashierId: "u-1",
  cashierName: "Dr. Haroon",
  status: "COMPLETED",
  saleDate: "2026-11-29",
  subtotalMinor: 52000,
  discountMinor: 0,
  invoiceDiscountMinor: 0,
  taxMinor: 0,
  totalMinor: 52000,
  paidMinor: 52000,
  changeMinor: 8000,
  balanceDueMinor: 0,
  totalCostMinor: 36000,
  notes: null,
  createdAt: "2026-11-29T12:00:00Z",
  completedAt: "2026-11-29T12:00:00Z",
  items: [
    {
      id: "si-1",
      medicineId: "med-1",
      medicineName: "Risek",
      sku: "MED-1",
      barcode: "8961001",
      batchId: "b-later",
      batchNumber: "LOT-DEC",
      expiryDate: "2027-12-31",
      quantity: 2,
      returnedQty: 0,
      returnableQty: 2,
      originalUnitPriceMinor: 26000,
      unitPriceMinor: 26000,
      unitCostMinor: 18000,
      discountMinor: 0,
      taxRateBps: 0,
      taxMinor: 0,
      lineTotalMinor: 52000,
    },
  ],
  payments: [
    {
      id: "sp-1",
      paymentMethod: "CASH",
      amountMinor: 30000,
      referenceNo: null,
      createdAt: "2026-11-29T12:00:00Z",
    },
    {
      id: "sp-2",
      paymentMethod: "CARD",
      amountMinor: 22000,
      referenceNo: "POS-99",
      createdAt: "2026-11-29T12:00:00Z",
    },
  ],
};

function makeReceipt(format: "58mm" | "80mm" | "A4" = "80mm"): ReceiptPayload {
  return {
    format,
    pharmacyName: "Al-Shifa Pharmacy",
    pharmacyPhone: "0300-1112223",
    pharmacyAddress: "Main Boulevard, Lahore",
    pharmacyLicense: "PH-9988",
    currencySymbol: "Rs.",
    invoiceNumber: "INV-1001",
    saleDate: "2026-11-29",
    completedAt: "2026-11-29T12:00:00Z",
    cashierName: "Dr. Haroon",
    customerName: "Walk-In Customer",
    subtotalMinor: 52000,
    discountMinor: 0,
    taxMinor: 0,
    totalMinor: 52000,
    paidMinor: 52000,
    changeMinor: 8000,
    balanceDueMinor: 0,
    footerText: "Thank you for your visit!",
    items: [
      {
        medicineName: "Risek",
        batchNumber: "LOT-DEC",
        expiryDate: "2027-12-31",
        quantity: 2,
        unitPriceMinor: 26000,
        discountMinor: 0,
        lineTotalMinor: 52000,
      },
    ],
    payments: COMPLETED_SALE.payments,
    thermalText: `INV-1001\nFormat: ${format}\nTotal: Rs. 520.00`,
  };
}

const HELD_SALE: HeldSale = {
  id: "hs-1",
  holdNumber: "HLD-1001",
  holdReference: "Counter 2 - Mr. Bilal",
  customerId: "cust-1",
  customerName: "Mr. Bilal",
  cashierUsername: "admin",
  invoiceDiscountMinor: 0,
  notes: null,
  status: "HELD",
  items: [{ medicineId: "med-1", batchId: "b-fefo", quantity: 1, discountMinor: 0 }],
  createdAt: "2026-11-29T11:30:00Z",
};

beforeEach(() => {
  vi.mocked(posApi.searchMedicines).mockImplementation(async (query: string) => {
    if (query.trim() === "9999999") return [];
    return [SEARCH_MED];
  });
  vi.mocked(posApi.lookupBarcode).mockImplementation(async (code: string) => {
    if (code === "8961001") return SEARCH_MED;
    throw new IpcError("NOT_FOUND", `Barcode '${code}' not found`);
  });
  vi.mocked(posApi.listCustomers).mockResolvedValue([WALK_IN, CREDIT_CUST]);
  vi.mocked(posApi.listCashSessions).mockResolvedValue([OPEN_CASH_SESSION]);
  vi.mocked(posApi.getActiveCashSession).mockResolvedValue(OPEN_CASH_SESSION);
  vi.mocked(posApi.listHeldSales).mockResolvedValue([HELD_SALE]);
  vi.mocked(posApi.listSales).mockResolvedValue([COMPLETED_SALE]);
  vi.mocked(posApi.listSalesReturns).mockResolvedValue([]);
  vi.mocked(posApi.getReceipt).mockImplementation(async (_id, fmt) =>
    makeReceipt(fmt ?? "80mm")
  );
  vi.mocked(posApi.reprintReceipt).mockResolvedValue(makeReceipt("80mm"));
  vi.spyOn(window, "print").mockImplementation(() => {});
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  vi.clearAllMocks();
});

describe("PosPage", () => {
  it("supports search, batch selection, barcode lookup errors, split payment checkout, and 58mm/80mm/A4 receipt preview", async () => {
    vi.mocked(posApi.checkoutSale).mockResolvedValue(COMPLETED_SALE);

    render(<PosPage pharmacy={PHARMACY} session={SESSION} />);

    // Wait for search results & initial POS context
    await waitFor(() => {
      expect(screen.getByLabelText("Batch for Risek")).toBeInTheDocument();
    });

    // Barcode not found feedback when search returns no matches
    const searchInput = screen.getByPlaceholderText(
      /Scan barcode or search medicine/i
    );
    fireEvent.change(searchInput, { target: { value: "9999999" } });
    await waitFor(() => {
      expect(posApi.searchMedicines).toHaveBeenCalledWith("9999999");
    });
    fireEvent.click(screen.getByText("Lookup / Add"));
    await waitFor(() => {
      expect(posApi.lookupBarcode).toHaveBeenCalledWith("9999999");
      expect(screen.getByText(/9999999 — showing partial text matches below/i)).toBeInTheDocument();
    });

    // Clear search to restore search list, select non-FEFO eligible batch LOT-DEC, and add to cart
    fireEvent.change(searchInput, { target: { value: "" } });
    await waitFor(() => {
      expect(screen.getByLabelText("Batch for Risek")).toBeInTheDocument();
    });
    fireEvent.change(screen.getByLabelText("Batch for Risek"), {
      target: { value: "b-later" },
    });
    fireEvent.click(screen.getByRole("button", { name: "Add" }));

    await waitFor(() => {
      expect(screen.getByText(/Cart \(1 line\)/)).toBeInTheDocument();
      expect(screen.getByText(/Lot LOT-DEC/)).toBeInTheDocument();
    });

    // Increment quantity to 2 (2 * 260.00 = Rs. 520.00)
    fireEvent.click(screen.getByText("+"));
    expect(screen.getByText(/Cart \(1 line\)/)).toBeInTheDocument();

    // Open PaymentModal
    fireEvent.click(screen.getByText(/Pay & Checkout/));
    expect(screen.getByText("Checkout & Payment")).toBeInTheDocument();

    // Split payment: reduce first CASH line to 300.00 and add CARD line for 220.00
    const amountInputs = screen.getAllByLabelText(/Amount \(Rs\.\)/);
    fireEvent.change(amountInputs[0]!, { target: { value: "300.00" } });
    fireEvent.click(screen.getByText("Split Payment"));

    const methodSelects = screen.getAllByLabelText("Method");
    expect(methodSelects).toHaveLength(2);
    fireEvent.change(methodSelects[1]!, { target: { value: "CARD" } });

    fireEvent.click(screen.getByText("Complete Sale & Print"));

    await waitFor(() => {
      expect(posApi.checkoutSale).toHaveBeenCalledWith(
        expect.objectContaining({
          cashSessionId: "cs-1",
          items: [
            expect.objectContaining({
              medicineId: "med-1",
              batchId: "b-later",
              quantity: 2,
            }),
          ],
          payments: [
            expect.objectContaining({ paymentMethod: "CASH", amountMinor: 30000 }),
            expect.objectContaining({ paymentMethod: "CARD", amountMinor: 22000 }),
          ],
        })
      );
    });

    // Receipt preview opens after checkout, supports 58mm / 80mm / A4 switching and printing
    expect(await screen.findByText(/Receipt Preview — INV-1001/)).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "58mm" }));
    await waitFor(() => {
      expect(posApi.getReceipt).toHaveBeenCalledWith("sale-1", "58mm");
    });
    fireEvent.click(screen.getByRole("button", { name: "A4" }));
    await waitFor(() => {
      expect(posApi.getReceipt).toHaveBeenCalledWith("sale-1", "A4");
    });
    fireEvent.click(screen.getByText("Print Receipt"));
    expect(window.print).toHaveBeenCalled();
  });

  it("displays checkout errors without clearing the cart and supports held sale resume", async () => {
    vi.mocked(posApi.checkoutSale).mockRejectedValue(
      new IpcError("BUSINESS_RULE", "Credit limit exceeded for Walk-In Customer.")
    );
    vi.mocked(posApi.resumeHeldSale).mockResolvedValue({
      heldSale: HELD_SALE,
      validatedItems: [
        {
          medicineId: "med-1",
          medicineName: "Risek",
          batchId: "b-fefo",
          batchNumber: "LOT-JAN",
          expiryDate: "2027-01-31",
          requestedQty: 1,
          availableQty: 5,
          currentUnitPriceMinor: 25000,
          taxRateBps: 0,
          discountMinor: 0,
          stockOk: true,
          warning: null,
        },
      ],
    });

    render(<PosPage pharmacy={PHARMACY} session={SESSION} />);
    await waitFor(() => {
      expect(screen.getByText("Held (1) [F6]")).toBeInTheDocument();
    });

    // Resume held sale
    fireEvent.click(screen.getByText("Held (1) [F6]"));
    expect(screen.getByText(/Counter 2 - Mr\. Bilal/)).toBeInTheDocument();
    fireEvent.click(screen.getByText("Resume"));

    await waitFor(() => {
      expect(screen.getByText(/Resumed Cart/)).toBeInTheDocument();
      expect(screen.getByText(/Lot LOT-JAN/)).toBeInTheDocument();
    });

    // Trigger checkout failure
    fireEvent.click(screen.getByText(/Pay & Checkout/));
    fireEvent.click(screen.getByText("Complete Sale & Print"));
    expect(
      await screen.findByText("Credit limit exceeded for Walk-In Customer.")
    ).toBeInTheDocument();

    // Cart remains intact after error
    fireEvent.click(screen.getByText("Cancel"));
    expect(screen.getByText(/Cart \(1 line\)/)).toBeInTheDocument();
  });

  it("supports sales history return validation, quarantine return submission, and receipt reprint", async () => {
    const returnRes: SalesReturn = {
      id: "sret-1",
      returnNumber: "SRET-1001",
      originalSaleId: "sale-1",
      originalInvoiceNumber: "INV-1001",
      customerId: "cust-walk-in",
      customerName: "Walk-In Customer",
      returnDate: "2026-11-29",
      reasonCode: "CUSTOMER_RETURN",
      reason: "Damaged seal on bottle",
      refundMethod: "CASH",
      totalRefundMinor: 26000,
      createdByUsername: "admin",
      createdAt: "2026-11-29T12:15:00Z",
      items: [],
    };
    vi.mocked(posApi.createSalesReturn).mockResolvedValue(returnRes);

    render(<PosPage pharmacy={PHARMACY} session={SESSION} />);
    fireEvent.click(screen.getByText("Sales History & Returns"));

    await waitFor(() => {
      expect(screen.getByText("INV-1001")).toBeInTheDocument();
    });

    // Reprint receipt triggers audit-logged reprint IPC
    fireEvent.click(screen.getByTitle("Reprint Receipt"));
    expect(await screen.findByText(/Receipt Preview — INV-1001/)).toBeInTheDocument();
    expect(posApi.reprintReceipt).toHaveBeenCalledWith("sale-1", undefined);
    fireEvent.click(screen.getByLabelText("Close dialog"));

    // Open Return dialog and verify reason validation
    fireEvent.click(screen.getByText("Return"));
    expect(screen.getByText("Return Items — INV-1001")).toBeInTheDocument();
    fireEvent.change(screen.getByLabelText("Return Reason *"), {
      target: { value: "no" },
    });
    fireEvent.click(screen.getByText("Confirm Return & Refund"));
    expect(
      await screen.findByText("Return reason (at least 3 characters) is required.")
    ).toBeInTheDocument();

    // Submit valid QUARANTINE return
    fireEvent.change(screen.getByLabelText("Restock Policy"), {
      target: { value: "QUARANTINE" },
    });
    fireEvent.change(screen.getByLabelText("Return Reason *"), {
      target: { value: "Damaged seal on bottle" },
    });
    fireEvent.click(screen.getByText("Confirm Return & Refund"));

    await waitFor(() => {
      expect(posApi.createSalesReturn).toHaveBeenCalledWith(
        expect.objectContaining({
          originalSaleId: "sale-1",
          refundMethod: "CASH",
          reason: "Damaged seal on bottle",
          items: [
            {
              saleItemId: "si-1",
              quantity: 1,
              restockAction: "QUARANTINE",
            },
          ],
        })
      );
    });
  });
});
