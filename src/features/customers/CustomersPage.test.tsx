import "@testing-library/jest-dom/vitest";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { CustomersPage } from "./CustomersPage";
import { customersApi } from "@/lib/ipc";
import type { PharmacyProfile, SessionUser } from "@/types/core";
import type { Customer, CustomerDetail, CustomerStatement } from "@/types/customers";

vi.mock("@/lib/ipc", async (importOriginal) => {
  const actual = await importOriginal<typeof import("@/lib/ipc")>();
  return {
    ...actual,
    customersApi: {
      ...actual.customersApi,
      list: vi.fn(),
      upsert: vi.fn(),
      setActive: vi.fn(),
      getDetail: vi.fn(),
      getStatement: vi.fn(),
      collectPayment: vi.fn(),
      reversePayment: vi.fn(),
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
    "customer.view",
    "customer.create",
    "customer.update",
    "customer.ledger.view",
    "customer.payment.create",
    "customer.payment.reverse",
    "customer.credit.authorize",
  ],
  isLocked: false,
  loggedInAt: "2026-11-29T10:00:00Z",
};

const CUST: Customer = {
  id: "c-1",
  code: "CUST-1001",
  name: "Bilal Ahmed",
  phone: "0300-1112233",
  email: null,
  address: "Lahore",
  cnicOrId: "35202-1111111-1",
  customerType: "REGULAR",
  creditLimitMinor: 50000,
  openingBalanceMinor: 0,
  outstandingBalanceMinor: 20000,
  availableCreditMinor: 30000,
  totalSalesMinor: 20000,
  totalPaidMinor: 0,
  totalReturnedMinor: 0,
  saleCount: 1,
  notes: null,
  isWalkIn: false,
  isActive: true,
  createdAt: "2026-11-29T10:00:00Z",
  updatedAt: "2026-11-29T10:00:00Z",
};

const DETAIL: CustomerDetail = {
  customer: CUST,
  sales: [
    {
      id: "s-1",
      invoiceNumber: "INV-1001",
      saleDate: "2026-11-29",
      status: "COMPLETED",
      totalMinor: 20000,
      paidMinor: 0,
      balanceDueMinor: 20000,
    },
  ],
  returns: [],
  payments: [],
  prescriptions: [],
  ledger: [
    {
      id: "cl-1",
      customerId: "c-1",
      entryDate: "2026-11-29",
      entryType: "SALE_CREDIT",
      debitMinor: 20000,
      creditMinor: 0,
      balanceAfterMinor: 20000,
      referenceType: "sale",
      referenceId: "s-1",
      description: "Credit sale INV-1001",
      notes: null,
      reversalOfId: null,
      createdByUsername: "admin",
      createdAt: "2026-11-29T10:00:00Z",
    },
  ],
  reconciliation: {
    customerId: "c-1",
    ledgerNetBalanceMinor: 20000,
    latestEntryBalanceMinor: 20000,
    unpaidSalesBalanceMinor: 20000,
    reconciles: true,
  },
};

const STATEMENT: CustomerStatement = {
  customer: CUST,
  dateFrom: null,
  dateTo: null,
  openingBalanceMinor: 0,
  closingBalanceMinor: 20000,
  entries: DETAIL.ledger,
  reconciles: true,
  arAccountBalanceMinor: 20000,
};

beforeEach(() => {
  vi.mocked(customersApi.list).mockResolvedValue([CUST]);
  vi.mocked(customersApi.getDetail).mockResolvedValue(DETAIL);
  vi.mocked(customersApi.getStatement).mockResolvedValue(STATEMENT);
});

afterEach(() => {
  cleanup();
  vi.clearAllMocks();
});

describe("CustomersPage", () => {
  it("renders customer directory, opens profile/ledger statement, and collects AR payment", async () => {
    vi.mocked(customersApi.collectPayment).mockResolvedValue({
      id: "cp-1",
      paymentNo: "CPAY-1001",
      customerId: "c-1",
      customerName: "Bilal Ahmed",
      paymentDate: "2026-11-29",
      paymentMethod: "CASH",
      amountMinor: 10000,
      allocatedMinor: 10000,
      unallocatedMinor: 0,
      referenceNo: null,
      notes: null,
      status: "POSTED",
      reversalOfId: null,
      reversalReason: null,
      createdByUsername: "admin",
      createdAt: "2026-11-29T12:00:00Z",
      allocations: [],
    });

    render(<CustomersPage pharmacy={PHARMACY} session={SESSION} />);
    await waitFor(() => {
      expect(screen.getByText("Bilal Ahmed")).toBeInTheDocument();
    });

    // Open profile & ledger
    fireEvent.click(screen.getByTitle("Profile & Ledger"));
    expect(await screen.findByText("Ledger Reconciled")).toBeInTheDocument();
    fireEvent.click(screen.getByText(/Ledger \(1\)/));
    expect(screen.getByText("Credit sale INV-1001")).toBeInTheDocument();
    fireEvent.click(screen.getByLabelText("Close dialog"));

    // Collect payment
    fireEvent.click(screen.getByTitle("Collect Payment"));
    fireEvent.change(screen.getByLabelText("Amount (Rs.) *"), {
      target: { value: "100.00" },
    });
    fireEvent.click(screen.getByText("Post Payment"));

    await waitFor(() => {
      expect(customersApi.collectPayment).toHaveBeenCalledWith(
        expect.objectContaining({
          customerId: "c-1",
          paymentMethod: "CASH",
          amountMinor: 10000,
        })
      );
    });
  });
});
