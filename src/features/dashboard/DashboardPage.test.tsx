import "@testing-library/jest-dom/vitest";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { DashboardPage } from "./DashboardPage";
import { dashboardApi, taxonomyApi } from "@/lib/ipc";
import type { PharmacyProfile, SystemHealth } from "@/types/core";

vi.mock("@/lib/ipc", async (importOriginal) => {
  const actual = await importOriginal<typeof import("@/lib/ipc")>();
  return {
    ...actual,
    dashboardApi: { ...actual.dashboardApi, getSummary: vi.fn() },
    taxonomyApi: { ...actual.taxonomyApi, listBranches: vi.fn() },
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

const HEALTH: SystemHealth = {
  integrityOk: true,
  integrityMessage: "ok",
  schemaVersion: 6,
  dbSizeBytes: 1024,
  dbPath: "/tmp/db",
};

beforeEach(() => {
  vi.mocked(taxonomyApi.listBranches).mockResolvedValue([]);
  vi.mocked(dashboardApi.getSummary).mockResolvedValue({
    dateFrom: "2026-11-29",
    dateTo: "2026-11-29",
    branchId: null,
    grossSalesMinor: 60000,
    returnsMinor: 10000,
    netSalesMinor: 50000,
    saleCount: 2,
    purchaseValueMinor: 25000,
    grossProfitMinor: 12000,
    inventoryValuationMinor: 100000,
    totalMedicines: 15,
    lowStockCount: 3,
    expiredBatchCount: 1,
    nearExpiryBatchCount: 2,
    outstandingArMinor: 5000,
    outstandingApMinor: 10000,
    cashCollectionsMinor: 45000,
    refundsMinor: 10000,
    dailyTrend: [{ date: "2026-11-29", netSalesMinor: 50000, saleCount: 2 }],
    alerts: [
      {
        code: "LOW_STOCK",
        severity: "WARN",
        title: "Low Stock Medicines",
        message: "3 medicine(s) low",
        count: 3,
        targetSection: "inventory",
      },
    ],
    recentActivity: [
      {
        kind: "SALE",
        reference: "INV-1001",
        date: "2026-11-29",
        party: "Walk-in",
        amountMinor: 30000,
        status: "COMPLETED",
      },
    ],
  });
});

afterEach(() => {
  cleanup();
  vi.clearAllMocks();
});

describe("DashboardPage", () => {
  it("renders KPIs, date presets, alert navigation, and recent activity", async () => {
    const onNavigate = vi.fn();
    render(<DashboardPage pharmacy={PHARMACY} health={HEALTH} onNavigate={onNavigate} />);

    expect(await screen.findByText("Rs. 500.00")).toBeInTheDocument();
    expect(screen.getByText("Low Stock Medicines")).toBeInTheDocument();
    expect(screen.getByText("INV-1001")).toBeInTheDocument();

    fireEvent.click(screen.getByText("Open"));
    expect(onNavigate).toHaveBeenCalledWith("inventory");

    fireEvent.click(screen.getByText("7 Days"));
    await waitFor(() => {
      expect(dashboardApi.getSummary).toHaveBeenCalledTimes(2);
    });
  });
});
