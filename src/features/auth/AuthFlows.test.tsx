import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { LockOverlay } from "@/features/auth/LockOverlay";
import { LoginScreen } from "@/features/auth/LoginScreen";
import { SetupWizard } from "@/features/auth/SetupWizard";
import { authApi } from "@/lib/ipc";
import type { BootstrapState, PharmacyProfile, SessionUser } from "@/types/core";

vi.mock("@/lib/ipc", () => ({
  IpcError: class IpcError extends Error {
    code: string;
    constructor(code: string, message: string) {
      super(message);
      this.code = code;
    }
  },
  authApi: {
    initializeSetup: vi.fn(),
    login: vi.fn(),
    unlockSession: vi.fn(),
    logout: vi.fn(),
  },
}));

const samplePharmacy: PharmacyProfile = {
  id: "ph-1",
  name: "CarePlus Pharmacy",
  ownerName: "Dr. Ayesha",
  phone: "0300-1112233",
  address: "Lahore",
  licenseNo: "PH-101",
  currencyCode: "PKR",
  currencySymbol: "Rs.",
  timezone: "Asia/Karachi",
  inactivityLockMinutes: 15,
};

const sampleSession: SessionUser = {
  userId: "u-1",
  branchId: "b-1",
  username: "owner",
  fullName: "Dr. Ayesha",
  roles: ["owner"],
  permissions: ["pos.view"],
  isLocked: false,
  loggedInAt: "2026-11-29T10:00:00Z",
};

describe("Authentication & Lock Flows", () => {
  beforeEach(() => {
    vi.clearAllMocks();
  });

  it("validates password mismatch and initializes pharmacy in SetupWizard", async () => {
    const onInitialized = vi.fn();
    const bootstrapResult: BootstrapState = {
      needsSetup: false,
      pharmacy: samplePharmacy,
      session: sampleSession,
      health: {
        integrityOk: true,
        integrityMessage: "ok",
        schemaVersion: 7,
        dbSizeBytes: 65536,
        dbPath: "/data/pharmadesk.db",
      },
    };
    vi.mocked(authApi.initializeSetup).mockResolvedValue(bootstrapResult);

    render(<SetupWizard onInitialized={onInitialized} />);

    fireEvent.change(screen.getByLabelText(/Pharmacy Name/i), {
      target: { value: "CarePlus Pharmacy" },
    });
    fireEvent.change(screen.getByLabelText(/Owner Name/i), {
      target: { value: "Dr. Ayesha" },
    });
    fireEvent.change(screen.getByLabelText(/Full Name/i), {
      target: { value: "Dr. Ayesha" },
    });
    fireEvent.change(screen.getByLabelText(/Password \(min 8 chars\)/i), {
      target: { value: "StrongPass!1" },
    });
    fireEvent.change(screen.getByLabelText(/Confirm Password/i), {
      target: { value: "Mismatch!1" },
    });

    fireEvent.click(screen.getByRole("button", { name: /Create Pharmacy & Sign In/i }));
    await waitFor(() => {
      expect(screen.getByText(/Passwords do not match/i)).toBeTruthy();
    });

    fireEvent.change(screen.getByLabelText(/Confirm Password/i), {
      target: { value: "StrongPass!1" },
    });
    fireEvent.click(screen.getByRole("button", { name: /Create Pharmacy & Sign In/i }));

    await waitFor(() => {
      expect(authApi.initializeSetup).toHaveBeenCalledTimes(1);
      expect(onInitialized).toHaveBeenCalledWith(bootstrapResult);
    });
  });

  it("signs in via LoginScreen", async () => {
    const onLoggedIn = vi.fn();
    vi.mocked(authApi.login).mockResolvedValue(sampleSession);

    render(<LoginScreen pharmacy={samplePharmacy} onLoggedIn={onLoggedIn} />);

    fireEvent.change(screen.getByPlaceholderText("Enter username"), {
      target: { value: "owner" },
    });
    fireEvent.change(screen.getByPlaceholderText("Enter password"), {
      target: { value: "StrongPass!1" },
    });
    fireEvent.click(screen.getByRole("button", { name: /Sign In/i }));

    await waitFor(() => {
      expect(authApi.login).toHaveBeenCalledWith({
        username: "owner",
        password: "StrongPass!1",
      });
      expect(onLoggedIn).toHaveBeenCalledWith(sampleSession);
    });
  });

  it("unlocks and logs out from LockOverlay", async () => {
    const onUnlocked = vi.fn();
    const onLoggedOut = vi.fn();
    vi.mocked(authApi.unlockSession).mockResolvedValue(sampleSession);
    vi.mocked(authApi.logout).mockResolvedValue();

    render(
      <LockOverlay
        session={{ ...sampleSession, isLocked: true }}
        onUnlocked={onUnlocked}
        onLoggedOut={onLoggedOut}
      />,
    );

    fireEvent.change(screen.getByLabelText(/Password to Unlock/i), {
      target: { value: "StrongPass!1" },
    });
    fireEvent.click(screen.getByRole("button", { name: /^Unlock$/i }));

    await waitFor(() => {
      expect(authApi.unlockSession).toHaveBeenCalledWith("StrongPass!1");
      expect(onUnlocked).toHaveBeenCalledWith(sampleSession);
    });

    fireEvent.click(screen.getByRole("button", { name: /Switch User/i }));
    await waitFor(() => {
      expect(authApi.logout).toHaveBeenCalledTimes(1);
      expect(onLoggedOut).toHaveBeenCalled();
    });
  });
});
