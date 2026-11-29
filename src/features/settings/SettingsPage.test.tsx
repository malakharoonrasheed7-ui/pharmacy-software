import "@testing-library/jest-dom/vitest";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { SettingsPage } from "./SettingsPage";
import { settingsApi } from "@/lib/ipc";
import type { SessionUser } from "@/types/core";
import type { FullSettings } from "@/types/phase7";

vi.mock("@/lib/ipc", async (importOriginal) => {
  const actual = await importOriginal<typeof import("@/lib/ipc")>();
  return {
    ...actual,
    settingsApi: {
      ...actual.settingsApi,
      getAll: vi.fn(),
      updateProfile: vi.fn(),
      upsertTaxRate: vi.fn(),
    },
  };
});

const OWNER: SessionUser = {
  userId: "u-1",
  branchId: "br-1",
  username: "admin",
  fullName: "Dr. Haroon",
  roles: ["OWNER"],
  permissions: [
    "settings.view",
    "settings.pharmacy.manage",
    "settings.tax.manage",
    "settings.inventory.manage",
    "settings.pos.manage",
    "settings.printer.manage",
    "settings.security.manage",
  ],
  isLocked: false,
  loggedInAt: "2026-11-29T10:00:00Z",
};

const SETTINGS: FullSettings = {
  pharmacyId: "ph-1",
  pharmacyName: "Al-Shifa Pharmacy",
  ownerName: "Dr. Haroon",
  legalName: null,
  licenseNo: "PH-9021",
  ntnNo: null,
  phone: "0300-1112233",
  email: null,
  address: "Lahore",
  logoPath: null,
  currencyCode: "PKR",
  currencySymbol: "Rs.",
  currencyMinorUnit: 100,
  currencyDisplayFormat: "SYMBOL_BEFORE",
  dateFormat: "YYYY-MM-DD",
  timeFormat: "24h",
  timezone: "Asia/Karachi",
  lowStockThreshold: 10,
  expiryWarningDays: 90,
  allowNegativeStock: false,
  allowRestockOnReturn: true,
  defaultPaymentMethod: "CASH",
  maxDiscountBps: 10000,
  requireCashSession: true,
  invoicePrefix: "INV",
  receiptFormat: "80mm",
  receiptFooter: "Thank you!",
  returnPolicyText: null,
  printerName: null,
  receiptCopies: 1,
  autoPrintReceipt: false,
  showBatchExpiryOnReceipt: true,
  inactivityLockMinutes: 15,
  failedLoginMaxAttempts: 5,
  failedLoginLockoutMinutes: 5,
  backupDirectory: null,
  backupRetentionCount: 10,
  backupAutoOnClose: false,
  taxRates: [{ id: "tax-exempt", name: "Exempt", rateBps: 0, isInclusive: false, isDefault: true, isActive: true, effectiveFrom: null, effectiveTo: null }],
  taxHistory: [],
};

beforeEach(() => {
  vi.mocked(settingsApi.getAll).mockResolvedValue(SETTINGS);
  vi.mocked(settingsApi.updateProfile).mockResolvedValue({
    ...SETTINGS,
    pharmacyName: "Al-Shifa Care",
  });
});

afterEach(() => {
  cleanup();
  vi.clearAllMocks();
});

describe("SettingsPage", () => {
  it("loads settings, updates pharmacy profile, and switches to tax configuration", async () => {
    const onSettingsUpdated = vi.fn();
    render(<SettingsPage session={OWNER} onSettingsUpdated={onSettingsUpdated} />);

    const nameInput = await screen.findByLabelText("Pharmacy Name *");
    expect(nameInput).toHaveValue("Al-Shifa Pharmacy");

    fireEvent.change(nameInput, { target: { value: "Al-Shifa Care" } });
    fireEvent.click(screen.getByText("Save Pharmacy Profile"));

    await waitFor(() => {
      expect(settingsApi.updateProfile).toHaveBeenCalledWith(
        expect.objectContaining({ pharmacyName: "Al-Shifa Care" })
      );
      expect(onSettingsUpdated).toHaveBeenCalled();
    });

    fireEvent.click(screen.getByText("Tax Rates & History"));
    expect(screen.getByText("Exempt")).toBeInTheDocument();
  });
});
