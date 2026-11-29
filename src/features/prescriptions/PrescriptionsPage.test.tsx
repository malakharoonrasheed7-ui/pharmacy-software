import "@testing-library/jest-dom/vitest";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { PrescriptionsPage } from "./PrescriptionsPage";
import { customersApi, medicineApi, prescriptionsApi } from "@/lib/ipc";
import type { SessionUser } from "@/types/core";
import type { Prescription } from "@/types/prescriptions";

vi.mock("@/lib/ipc", async (importOriginal) => {
  const actual = await importOriginal<typeof import("@/lib/ipc")>();
  return {
    ...actual,
    prescriptionsApi: {
      ...actual.prescriptionsApi,
      list: vi.fn(),
      getDetail: vi.fn(),
      create: vi.fn(),
      verify: vi.fn(),
    },
    customersApi: { ...actual.customersApi, list: vi.fn() },
    medicineApi: { ...actual.medicineApi, list: vi.fn() },
  };
});

const PHARMACIST: SessionUser = {
  userId: "u-2",
  branchId: "br-1",
  username: "pharm1",
  fullName: "Dr. Ayesha",
  roles: ["PHARMACIST"],
  permissions: [
    "prescription.view",
    "prescription.create",
    "prescription.update",
    "prescription.verify",
    "prescription.dispense",
  ],
  isLocked: false,
  loggedInAt: "2026-11-29T10:00:00Z",
};

const RX: Prescription = {
  id: "rx-1",
  prescriptionNo: "RX-1001",
  customerId: "c-1",
  customerName: "Tariq",
  patientName: "Tariq",
  patientAge: "45",
  prescriberName: "Sanaullah",
  prescriberLicense: "PMC-123",
  prescriptionDate: "2026-11-29",
  expiryDate: "2026-12-29",
  isExpired: false,
  status: "PENDING_REVIEW",
  requiresReview: true,
  verifiedByUsername: null,
  verifiedAt: null,
  notes: null,
  createdByUsername: "pharm1",
  createdAt: "2026-11-29T10:00:00Z",
  updatedAt: null,
  items: [
    {
      id: "rxi-1",
      medicineId: "med-1",
      matchedMedicineName: "Risek",
      medicineNameWritten: "Risek 20mg",
      strength: "20mg",
      dosageInstructions: "1 tab OD",
      frequency: "OD",
      duration: "7 days",
      prescribedQty: 7,
      dispensedQty: 0,
      remainingQty: 7,
      itemNotes: null,
    },
  ],
};

beforeEach(() => {
  vi.mocked(prescriptionsApi.list).mockResolvedValue([RX]);
  vi.mocked(customersApi.list).mockResolvedValue([]);
  vi.mocked(medicineApi.list).mockResolvedValue([]);
  vi.mocked(prescriptionsApi.verify).mockResolvedValue({
    ...RX,
    status: "VERIFIED",
    requiresReview: false,
  });
});

afterEach(() => {
  cleanup();
  vi.clearAllMocks();
});

describe("PrescriptionsPage", () => {
  it("lists prescriptions, verifies pending Rx, and dispatches to POS", async () => {
    const onSendToPos = vi.fn();
    render(<PrescriptionsPage session={PHARMACIST} onSendToPos={onSendToPos} />);

    await waitFor(() => {
      expect(screen.getByText("RX-1001")).toBeInTheDocument();
    });
    expect(screen.getByText("Needs Review")).toBeInTheDocument();

    fireEvent.click(screen.getByTitle("Verify Prescription"));
    await waitFor(() => {
      expect(prescriptionsApi.verify).toHaveBeenCalledWith("rx-1");
    });

    fireEvent.click(screen.getByTitle("Dispense in POS"));
    expect(onSendToPos).toHaveBeenCalledWith("rx-1");
  });
});
