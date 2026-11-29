import "@testing-library/jest-dom/vitest";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { ExpiryAlertModal } from "./ExpiryAlertModal";
import { ExpiryPage } from "./ExpiryPage";
import { inventoryApi } from "@/lib/ipc";
import type { PharmacyProfile, SessionUser } from "@/types/core";
import type { Batch } from "@/types/inventory";

vi.mock("@/lib/ipc", async (importOriginal) => {
  const actual = await importOriginal<typeof import("@/lib/ipc")>();
  return {
    ...actual,
    inventoryApi: {
      ...actual.inventoryApi,
      listBatches: vi.fn(),
      quarantineBatch: vi.fn(),
      writeOffBatch: vi.fn(),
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
  permissions: ["inventory.view", "inventory.expiry.quarantine", "inventory.expiry.writeoff"],
  isLocked: false,
  loggedInAt: "2026-11-29T10:00:00Z",
};

const NEAR_BATCH: Batch = {
  id: "b-near",
  medicineId: "m-1",
  medicineName: "Panadol",
  medicineSku: "MED-001",
  categoryName: "Tablets",
  branchId: "br-1",
  branchName: "Main Branch",
  batchNumber: "NEAR-1",
  manufacturingDate: null,
  expiryDate: "2026-12-15",
  purchaseCostMinor: 3000,
  sellingPriceMinor: 3800,
  supplierId: null,
  supplierName: null,
  goodsReceiptItemId: null,
  status: "ACTIVE",
  expiryState: "NEAR_EXPIRY",
  daysToExpiry: 16,
  quantityOnHand: 12,
  reservedQuantity: 0,
  availableQuantity: 12,
  costValueMinor: 36000,
  quarantineReason: null,
  writtenOffReason: null,
  createdAt: "2026-11-29T10:00:00Z",
  updatedAt: "2026-11-29T10:00:00Z",
};

const EXPIRED_BATCH: Batch = {
  ...NEAR_BATCH,
  id: "b-exp",
  batchNumber: "EXP-1",
  expiryDate: "2026-11-01",
  status: "EXPIRED",
  expiryState: "EXPIRED",
  daysToExpiry: -28,
  quantityOnHand: 4,
  availableQuantity: 4,
  costValueMinor: 12000,
};

beforeEach(() => {
  vi.mocked(inventoryApi.listBatches).mockResolvedValue([NEAR_BATCH, EXPIRED_BATCH]);
});

afterEach(() => {
  cleanup();
  vi.clearAllMocks();
});

describe("ExpiryPage", () => {
  it("filters near-expiry vs expired batches and requires reason for write-off", async () => {
    render(<ExpiryPage pharmacy={PHARMACY} session={SESSION} />);

    await waitFor(() => {
      expect(screen.getByText(/Batch NEAR-1/)).toBeInTheDocument();
    });
    expect(screen.queryByText(/Batch EXP-1/)).not.toBeInTheDocument();

    fireEvent.click(screen.getByText("Expired (1)"));
    expect(screen.getByText(/Batch EXP-1/)).toBeInTheDocument();

    fireEvent.click(screen.getByText("Write Off"));
    expect(screen.getByText("Write Off Batch EXP-1")).toBeInTheDocument();

    fireEvent.change(screen.getByLabelText("Reason *"), {
      target: { value: "no" },
    });
    fireEvent.click(screen.getByText("Confirm"));

    expect(
      await screen.findByText("Please enter a reason (at least 3 characters).")
    ).toBeInTheDocument();
    expect(inventoryApi.writeOffBatch).not.toHaveBeenCalled();
  });

  it("renders 3-month ExpiryAlertModal with expiring medicines and opens Expiry tab", () => {
    const onViewExpiryTab = vi.fn();
    const onClose = vi.fn();
    render(
      <ExpiryAlertModal
        open={true}
        batches={[NEAR_BATCH, EXPIRED_BATCH]}
        onClose={onClose}
        onViewExpiryTab={onViewExpiryTab}
      />
    );

    expect(screen.getByText("3-Month Expiry Alert")).toBeInTheDocument();
    expect(screen.getByText(/1 batch\(es\) expiring within 3 months/i)).toBeInTheDocument();
    expect(screen.getByText("NEAR-1")).toBeInTheDocument();
    expect(screen.getByText("EXP-1")).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: /Open Expiry Tab/i }));
    expect(onViewExpiryTab).toHaveBeenCalledTimes(1);
  });
});
