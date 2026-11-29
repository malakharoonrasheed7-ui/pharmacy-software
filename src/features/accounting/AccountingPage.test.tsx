import "@testing-library/jest-dom/vitest";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { AccountingPage } from "./AccountingPage";
import { accountingApi } from "@/lib/ipc";
import type { PharmacyProfile, SessionUser } from "@/types/core";

vi.mock("@/lib/ipc", async (importOriginal) => {
  const actual = await importOriginal<typeof import("@/lib/ipc")>();
  return {
    ...actual,
    accountingApi: {
      ...actual.accountingApi,
      listAccounts: vi.fn(),
      listPeriods: vi.fn(),
      listJournals: vi.fn(),
      listExpenseCategories: vi.fn(),
      listExpenses: vi.fn(),
      getTrialBalance: vi.fn(),
      getProfitAndLoss: vi.fn(),
      getBalanceSheet: vi.fn(),
      getArAging: vi.fn(),
      getApSummary: vi.fn(),
      getCashBankSummary: vi.fn(),
      createExpense: vi.fn(),
      createJournal: vi.fn(),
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

const OWNER: SessionUser = {
  userId: "u-1",
  branchId: "br-1",
  username: "admin",
  fullName: "Dr. Haroon",
  roles: ["OWNER"],
  permissions: [
    "accounting.view",
    "accounting.reports.view",
    "accounting.journal.create",
    "accounting.journal.post",
    "accounting.journal.reverse",
    "accounting.expense.create",
    "accounting.expense.approve",
    "accounting.period.close",
    "accounting.period.reopen",
  ],
  isLocked: false,
  loggedInAt: "2026-11-29T10:00:00Z",
};

beforeEach(() => {
  vi.mocked(accountingApi.listAccounts).mockResolvedValue([
    {
      id: "acct-cash",
      code: "1010",
      name: "Cash on Hand",
      accountType: "ASSET",
      isSystem: true,
      isActive: true,
      debitTotalMinor: 40000,
      creditTotalMinor: 15000,
      netBalanceMinor: 25000,
    },
    {
      id: "acct-equity",
      code: "3010",
      name: "Owner Capital",
      accountType: "EQUITY",
      isSystem: true,
      isActive: true,
      debitTotalMinor: 0,
      creditTotalMinor: 25000,
      netBalanceMinor: 25000,
    },
  ]);
  vi.mocked(accountingApi.listPeriods).mockResolvedValue([]);
  vi.mocked(accountingApi.listJournals).mockResolvedValue([]);
  vi.mocked(accountingApi.listExpenseCategories).mockResolvedValue([
    { id: "exp-rent", name: "Rent", description: null },
  ]);
  vi.mocked(accountingApi.listExpenses).mockResolvedValue([]);
  vi.mocked(accountingApi.getTrialBalance).mockResolvedValue({
    dateFrom: null,
    dateTo: null,
    rows: [
      {
        accountId: "acct-cash",
        accountCode: "1010",
        accountName: "Cash on Hand",
        accountType: "ASSET",
        openingDebitMinor: 0,
        openingCreditMinor: 0,
        periodDebitMinor: 40000,
        periodCreditMinor: 15000,
        closingDebitMinor: 25000,
        closingCreditMinor: 0,
      },
    ],
    totalPeriodDebitMinor: 40000,
    totalPeriodCreditMinor: 40000,
    totalClosingDebitMinor: 25000,
    totalClosingCreditMinor: 25000,
    reconciles: true,
  });
  vi.mocked(accountingApi.getProfitAndLoss).mockResolvedValue({
    dateFrom: null,
    dateTo: null,
    salesRevenueMinor: 40000,
    salesReturnsMinor: 0,
    netRevenueMinor: 40000,
    cogsMinor: 20000,
    grossProfitMinor: 20000,
    operatingExpensesMinor: 5000,
    otherIncomeMinor: 0,
    netProfitMinor: 15000,
  });
  vi.mocked(accountingApi.getBalanceSheet).mockResolvedValue({
    asOfDate: null,
    assets: [{ accountCode: "1010", accountName: "Cash on Hand", balanceMinor: 25000 }],
    liabilities: [],
    equity: [{ accountCode: "3010", accountName: "Owner Capital", balanceMinor: 25000 }],
    retainedEarningsMinor: 0,
    totalAssetsMinor: 25000,
    totalLiabilitiesMinor: 0,
    totalEquityMinor: 25000,
    equationBalances: true,
  });
  vi.mocked(accountingApi.getArAging).mockResolvedValue({
    asOfDate: "2026-11-29",
    rows: [],
    totalOutstandingMinor: 0,
    glArBalanceMinor: 0,
    reconcilesWithGl: true,
  });
  vi.mocked(accountingApi.getApSummary).mockResolvedValue({
    rows: [],
    totalPayableMinor: 0,
    glApBalanceMinor: 0,
    reconcilesWithGl: true,
  });
  vi.mocked(accountingApi.getCashBankSummary).mockResolvedValue({
    cashInflowMinor: 40000,
    cashOutflowMinor: 15000,
    cashBalanceMinor: 25000,
    bankInflowMinor: 0,
    bankOutflowMinor: 0,
    bankBalanceMinor: 0,
    totalLiquidMinor: 25000,
  });
});

afterEach(() => {
  cleanup();
  vi.clearAllMocks();
});

describe("AccountingPage", () => {
  it("renders Trial Balance, Profit & Loss, Balance Sheet, and records an expense", async () => {
    vi.mocked(accountingApi.createExpense).mockResolvedValue({
      id: "e-1",
      expenseNo: "EXP-1001",
      branchId: "br-1",
      categoryId: "exp-rent",
      categoryName: "Rent",
      accountId: "acct-opex",
      accountName: "Operating Expenses",
      cashSessionId: null,
      paymentMethod: "CASH",
      amountMinor: 5000,
      expenseDate: "2026-11-29",
      vendorName: null,
      referenceNo: null,
      notes: null,
      status: "POSTED",
      approvedByUsername: null,
      approvedAt: null,
      reversalReason: null,
      createdByUsername: "admin",
      createdAt: "2026-11-29T12:00:00Z",
    });

    render(<AccountingPage pharmacy={PHARMACY} session={OWNER} />);

    expect(await screen.findByText("Balanced (Dr == Cr)")).toBeInTheDocument();

    fireEvent.change(screen.getByLabelText("Report"), { target: { value: "pnl" } });
    expect(screen.getByText("Profit & Loss Statement")).toBeInTheDocument();

    fireEvent.change(screen.getByLabelText("Report"), { target: { value: "bs" } });
    expect(screen.getByText("Assets = Liabilities + Equity")).toBeInTheDocument();

    // Switch to Expenses tab and post an expense
    fireEvent.click(screen.getByText(/Expenses \(0\)/));
    fireEvent.click(screen.getByText("Record Expense"));
    fireEvent.change(screen.getByLabelText("Amount (Rs.) *"), {
      target: { value: "50.00" },
    });
    fireEvent.click(screen.getByText("Post Expense"));

    await waitFor(() => {
      expect(accountingApi.createExpense).toHaveBeenCalledWith(
        expect.objectContaining({
          categoryId: "exp-rent",
          paymentMethod: "CASH",
          amountMinor: 5000,
        })
      );
    });
  });
});
