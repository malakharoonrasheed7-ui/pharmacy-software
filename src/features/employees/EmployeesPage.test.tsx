import "@testing-library/jest-dom/vitest";
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { ToastProvider } from "@/components/ui/Toast";
import { EmployeesPage } from "@/features/employees/EmployeesPage";
import { employeesApi } from "@/lib/ipc";
import type { SessionUser } from "@/types/core";
import type { EmployeeRecord, EmployeesDirectory } from "@/types/employees";

vi.mock("@/lib/ipc", () => ({
  IpcError: class IpcError extends Error {
    code: string;
    constructor(code: string, message: string) {
      super(message);
      this.code = code;
    }
  },
  employeesApi: {
    list: vi.fn(),
    upsert: vi.fn(),
    resetPassword: vi.fn(),
    unlock: vi.fn(),
  },
}));

const OWNER_SESSION: SessionUser = {
  userId: "u-owner",
  branchId: "br-1",
  username: "owner",
  fullName: "Dr. Tariq",
  roles: ["owner"],
  permissions: ["users.manage"],
  isLocked: false,
  loggedInAt: "2026-11-29T10:00:00Z",
};

const CASHIER_EMP: EmployeeRecord = {
  id: "u-cashier",
  username: "cashier1",
  fullName: "Ali Khan",
  phone: "0300-1234567",
  branchId: "br-1",
  branchName: "Main Branch",
  roleId: "role-cashier",
  roleCode: "cashier",
  roleName: "Cashier",
  isActive: true,
  failedLoginCount: 5,
  lockedUntil: "2026-11-29T12:00:00Z",
  lastLoginAt: null,
  createdAt: "2026-11-29T09:00:00Z",
};

const DIRECTORY: EmployeesDirectory = {
  employees: [CASHIER_EMP],
  roles: [
    { id: "role-owner", code: "owner", name: "Owner", description: null },
    { id: "role-cashier", code: "cashier", name: "Cashier", description: null },
  ],
  branches: [{ id: "br-1", code: "MAIN", name: "Main Branch" }],
};

describe("EmployeesPage", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    vi.mocked(employeesApi.list).mockResolvedValue(DIRECTORY);
    vi.mocked(employeesApi.upsert).mockResolvedValue({
      ...CASHIER_EMP,
      id: "u-new",
      username: "pharm1",
      fullName: "Sara Ahmed",
      lockedUntil: null,
      failedLoginCount: 0,
    });
    vi.mocked(employeesApi.unlock).mockResolvedValue({
      ...CASHIER_EMP,
      lockedUntil: null,
      failedLoginCount: 0,
    });
  });

  it("lists employees, unlocks a locked account, and creates a new employee", async () => {
    render(
      <ToastProvider>
        <EmployeesPage session={OWNER_SESSION} />
      </ToastProvider>
    );

    await waitFor(() => {
      expect(screen.getByText("Ali Khan")).toBeInTheDocument();
    });

    fireEvent.click(screen.getByRole("button", { name: /Unlock/i }));
    await waitFor(() => {
      expect(employeesApi.unlock).toHaveBeenCalledWith("u-cashier");
    });

    fireEvent.click(screen.getByRole("button", { name: /Add Employee/i }));
    fireEvent.change(screen.getByLabelText("Full Name *"), {
      target: { value: "Sara Ahmed" },
    });
    fireEvent.change(screen.getByLabelText("Username *"), {
      target: { value: "pharm1" },
    });
    fireEvent.change(screen.getByLabelText("Initial Password (min 8 chars) *"), {
      target: { value: "StrongPass!1" },
    });
    fireEvent.click(screen.getByRole("button", { name: /Create Employee/i }));

    await waitFor(() => {
      expect(employeesApi.upsert).toHaveBeenCalledTimes(1);
    });
  });
});
