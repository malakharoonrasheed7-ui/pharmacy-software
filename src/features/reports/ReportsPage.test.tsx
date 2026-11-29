import "@testing-library/jest-dom/vitest";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { ReportsPage } from "./ReportsPage";
import { reportsApi } from "@/lib/ipc";
import type { PharmacyProfile, SessionUser } from "@/types/core";

vi.mock("@/lib/ipc", async (importOriginal) => {
  const actual = await importOriginal<typeof import("@/lib/ipc")>();
  return {
    ...actual,
    reportsApi: {
      ...actual.reportsApi,
      run: vi.fn(),
      exportFile: vi.fn(),
      getReconciliation: vi.fn(),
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
    "reports.view",
    "reports.sales.view",
    "reports.accounting.view",
    "reports.export",
  ],
  isLocked: false,
  loggedInAt: "2026-11-29T10:00:00Z",
};

beforeEach(() => {
  vi.mocked(reportsApi.run).mockResolvedValue({
    reportKey: "sales_daily",
    title: "Daily Sales Summary",
    dateRange: "All Dates",
    columns: [
      { key: "period", header: "Period", kind: "DATE" },
      { key: "net", header: "Net Sales", kind: "MONEY" },
    ],
    rows: [[{ type: "Date", value: "2026-11-29" }, { type: "Money", value: 40000 }]],
    totals: null,
    totalRows: 1,
  });
  vi.mocked(reportsApi.getReconciliation).mockResolvedValue({
    trialBalanceReconciles: true,
    balanceSheetBalances: true,
    arReconciles: true,
    arLedgerMinor: 0,
    arGlMinor: 0,
    apReconciles: true,
    apLedgerMinor: 0,
    apGlMinor: 0,
    inventoryStockMinor: 50000,
    inventoryGlMinor: 50000,
    inventoryVarianceMinor: 0,
    cashSessionsOpenCount: 1,
    sourceOfTruthNote: "unified",
  });
  vi.mocked(reportsApi.exportFile).mockResolvedValue({
    filePath: "/tmp/sales_daily.csv",
    fileName: "sales_daily.csv",
    format: "csv",
    rowCount: 1,
    bytes: [65, 66],
  });
  URL.createObjectURL = vi.fn(() => "blob:test");
  URL.revokeObjectURL = vi.fn();
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  vi.clearAllMocks();
});

describe("ReportsPage", () => {
  it("renders report table, reconciliation status, and triggers CSV export", async () => {
    render(<ReportsPage pharmacy={PHARMACY} session={OWNER} />);

    expect(await screen.findByText("Daily Sales Summary")).toBeInTheDocument();
    expect(screen.getByText("Trial Balance: Balanced")).toBeInTheDocument();
    expect(screen.getByText("Rs. 400.00")).toBeInTheDocument();

    fireEvent.click(screen.getByText("CSV"));
    await waitFor(() => {
      expect(reportsApi.exportFile).toHaveBeenCalledWith(
        expect.objectContaining({ reportKey: "sales_daily" }),
        "csv"
      );
    });
  });
});
