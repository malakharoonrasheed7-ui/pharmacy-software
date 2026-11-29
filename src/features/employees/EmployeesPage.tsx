import { useCallback, useEffect, useMemo, useState, type FormEvent } from "react";
import { KeyRound, LockOpen, Pencil, Plus, Search, UserCheck } from "lucide-react";
import { Badge } from "@/components/ui/Badge";
import { Button } from "@/components/ui/Button";
import { Card } from "@/components/ui/Card";
import { Dialog } from "@/components/ui/Dialog";
import { Input } from "@/components/ui/Input";
import { Select } from "@/components/ui/Select";
import { useToast } from "@/components/ui/Toast";
import { formatDateTime } from "@/lib/format";
import { employeesApi, IpcError } from "@/lib/ipc";
import type { SessionUser } from "@/types/core";
import type { EmployeeRecord, EmployeesDirectory } from "@/types/employees";

export function EmployeesPage({ session }: { session: SessionUser }) {
  const { notify } = useToast();
  const [directory, setDirectory] = useState<EmployeesDirectory | null>(null);
  const [loading, setLoading] = useState(true);
  const [search, setSearch] = useState("");

  // Add/Edit modal
  const [formOpen, setFormOpen] = useState(false);
  const [editing, setEditing] = useState<EmployeeRecord | null>(null);
  const [fullName, setFullName] = useState("");
  const [username, setUsername] = useState("");
  const [phone, setPhone] = useState("");
  const [roleId, setRoleId] = useState("");
  const [branchId, setBranchId] = useState("");
  const [password, setPassword] = useState("");
  const [isActive, setIsActive] = useState(true);
  const [formError, setFormError] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);

  // Password reset modal
  const [resetTarget, setResetTarget] = useState<EmployeeRecord | null>(null);
  const [newPassword, setNewPassword] = useState("");
  const [resetError, setResetError] = useState<string | null>(null);
  const [resetting, setResetting] = useState(false);

  const loadDirectory = useCallback(async () => {
    setLoading(true);
    try {
      const data = await employeesApi.list();
      setDirectory(data);
    } catch (err) {
      notify({
        tone: "error",
        title: err instanceof IpcError ? err.message : "Failed to load employees",
      });
    } finally {
      setLoading(false);
    }
  }, [notify]);

  useEffect(() => {
    let active = true;
    void employeesApi
      .list()
      .then((data) => {
        if (active) {
          setDirectory(data);
          setLoading(false);
        }
      })
      .catch(() => {
        if (active) setLoading(false);
      });
    return () => {
      active = false;
    };
  }, []);

  const filteredEmployees = useMemo(() => {
    const list = directory?.employees ?? [];
    const q = search.trim().toLowerCase();
    if (!q) return list;
    return list.filter(
      (e) =>
        e.fullName.toLowerCase().includes(q) ||
        e.username.toLowerCase().includes(q) ||
        e.roleName.toLowerCase().includes(q)
    );
  }, [directory, search]);

  const openCreateModal = () => {
    setEditing(null);
    setFullName("");
    setUsername("");
    setPhone("");
    setRoleId(directory?.roles[0]?.id ?? "role-cashier");
    setBranchId(directory?.branches[0]?.id ?? "");
    setPassword("");
    setIsActive(true);
    setFormError(null);
    setFormOpen(true);
  };

  const openEditModal = (emp: EmployeeRecord) => {
    setEditing(emp);
    setFullName(emp.fullName);
    setUsername(emp.username);
    setPhone(emp.phone ?? "");
    setRoleId(emp.roleId);
    setBranchId(emp.branchId);
    setPassword("");
    setIsActive(emp.isActive);
    setFormError(null);
    setFormOpen(true);
  };

  const handleSaveEmployee = async (e: FormEvent) => {
    e.preventDefault();
    setFormError(null);
    if (!editing && password.length < 8) {
      setFormError("Initial password must be at least 8 characters.");
      return;
    }
    setSaving(true);
    try {
      const saved = await employeesApi.upsert({
        id: editing?.id,
        fullName: fullName.trim(),
        username: username.trim(),
        phone: phone.trim() || undefined,
        branchId: branchId || undefined,
        roleId,
        password: editing ? undefined : password,
        isActive,
      });
      notify({
        tone: "success",
        title: editing ? `Updated ${saved.fullName}` : `Created ${saved.fullName}`,
      });
      setFormOpen(false);
      await loadDirectory();
    } catch (err) {
      setFormError(err instanceof IpcError ? err.message : "Failed to save employee.");
    } finally {
      setSaving(false);
    }
  };

  const handleResetPassword = async (e: FormEvent) => {
    e.preventDefault();
    if (!resetTarget) return;
    if (newPassword.length < 8) {
      setResetError("New password must be at least 8 characters.");
      return;
    }
    setResetError(null);
    setResetting(true);
    try {
      await employeesApi.resetPassword(resetTarget.id, newPassword);
      notify({ tone: "success", title: `Password reset for @${resetTarget.username}` });
      setResetTarget(null);
      setNewPassword("");
      await loadDirectory();
    } catch (err) {
      setResetError(err instanceof IpcError ? err.message : "Failed to reset password.");
    } finally {
      setResetting(false);
    }
  };

  const handleUnlock = async (emp: EmployeeRecord) => {
    try {
      await employeesApi.unlock(emp.id);
      notify({ tone: "success", title: `Unlocked @${emp.username}` });
      await loadDirectory();
    } catch (err) {
      notify({
        tone: "error",
        title: err instanceof IpcError ? err.message : "Failed to unlock account",
      });
    }
  };

  const activeCount = (directory?.employees ?? []).filter((e) => e.isActive).length;
  const lockedCount = (directory?.employees ?? []).filter((e) => Boolean(e.lockedUntil)).length;

  return (
    <div className="space-y-4">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h1 className="text-xl font-semibold text-ink">Employees & User Access</h1>
          <p className="text-sm text-ink-muted">
            Manage pharmacy staff accounts, role permissions, branch assignments, and account locks.
          </p>
        </div>
        <Button onClick={openCreateModal}>
          <Plus className="h-4 w-4" />
          Add Employee
        </Button>
      </div>

      <div className="grid grid-cols-1 gap-3 md:grid-cols-3">
        <Card className="p-3.5">
          <div className="text-xs font-medium uppercase tracking-wide text-ink-muted">
            Total Staff Accounts
          </div>
          <div className="mt-1 text-2xl font-bold text-ink">
            {directory?.employees.length ?? 0}
          </div>
        </Card>
        <Card className="p-3.5">
          <div className="text-xs font-medium uppercase tracking-wide text-ink-muted">
            Active Accounts
          </div>
          <div className="mt-1 text-2xl font-bold text-emerald-700">{activeCount}</div>
        </Card>
        <Card className="p-3.5">
          <div className="text-xs font-medium uppercase tracking-wide text-ink-muted">
            Locked Accounts
          </div>
          <div className="mt-1 text-2xl font-bold text-amber-700">{lockedCount}</div>
        </Card>
      </div>

      <Card className="p-3">
        <div className="relative max-w-sm">
          <Search className="absolute left-2.5 top-2 h-3.5 w-3.5 text-ink-muted" />
          <input
            type="text"
            value={search}
            onChange={(e) => setSearch(e.target.value)}
            placeholder="Search by name, username, or role..."
            className="w-full rounded border border-border py-1.5 pl-8 pr-3 text-xs"
          />
        </div>
      </Card>

      <Card className="overflow-hidden">
        <div className="overflow-x-auto">
          <table className="w-full text-left text-xs">
            <thead className="bg-surface-subtle text-ink-secondary">
              <tr>
                <th className="px-3 py-2 font-medium">Full Name</th>
                <th className="px-3 py-2 font-medium">Username</th>
                <th className="px-3 py-2 font-medium">Role</th>
                <th className="px-3 py-2 font-medium">Branch</th>
                <th className="px-3 py-2 font-medium">Status</th>
                <th className="px-3 py-2 font-medium">Last Login</th>
                <th className="px-3 py-2 text-right font-medium">Actions</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-border">
              {loading ? (
                <tr>
                  <td colSpan={7} className="px-3 py-6 text-center text-ink-muted">
                    Loading employees...
                  </td>
                </tr>
              ) : filteredEmployees.length === 0 ? (
                <tr>
                  <td colSpan={7} className="px-3 py-6 text-center text-ink-muted">
                    No matching employee accounts found.
                  </td>
                </tr>
              ) : (
                filteredEmployees.map((emp) => (
                  <tr key={emp.id} className="hover:bg-surface-muted">
                    <td className="px-3 py-2 font-medium text-ink">
                      <div className="flex items-center gap-1.5">
                        <UserCheck className="h-3.5 w-3.5 text-accent" />
                        {emp.fullName}
                        {emp.id === session.userId && <Badge tone="blue">You</Badge>}
                      </div>
                      {emp.phone && (
                        <div className="text-[11px] text-ink-muted">{emp.phone}</div>
                      )}
                    </td>
                    <td className="px-3 py-2 font-mono text-ink-secondary">@{emp.username}</td>
                    <td className="px-3 py-2">
                      <Badge tone="neutral">{emp.roleName}</Badge>
                    </td>
                    <td className="px-3 py-2 text-ink-secondary">{emp.branchName}</td>
                    <td className="px-3 py-2">
                      <div className="flex flex-wrap gap-1">
                        <Badge tone={emp.isActive ? "green" : "red"}>
                          {emp.isActive ? "Active" : "Inactive"}
                        </Badge>
                        {emp.lockedUntil && <Badge tone="amber">Locked</Badge>}
                      </div>
                    </td>
                    <td className="px-3 py-2 text-ink-secondary">
                      {emp.lastLoginAt ? formatDateTime(emp.lastLoginAt) : "Never"}
                    </td>
                    <td className="px-3 py-2 text-right">
                      <div className="inline-flex items-center gap-1">
                        <Button size="sm" variant="secondary" onClick={() => openEditModal(emp)}>
                          <Pencil className="h-3 w-3" />
                          Edit
                        </Button>
                        <Button
                          size="sm"
                          variant="secondary"
                          onClick={() => {
                            setResetTarget(emp);
                            setNewPassword("");
                            setResetError(null);
                          }}
                        >
                          <KeyRound className="h-3 w-3" />
                          Password
                        </Button>
                        {(emp.lockedUntil || emp.failedLoginCount > 0) && (
                          <Button size="sm" variant="secondary" onClick={() => void handleUnlock(emp)}>
                            <LockOpen className="h-3 w-3" />
                            Unlock
                          </Button>
                        )}
                      </div>
                    </td>
                  </tr>
                ))
              )}
            </tbody>
          </table>
        </div>
      </Card>

      <Dialog
        open={formOpen}
        onClose={() => setFormOpen(false)}
        title={editing ? `Edit Employee (${editing.fullName})` : "Add New Employee"}
      >
        <form onSubmit={handleSaveEmployee} className="space-y-3">
          {formError && (
            <div className="rounded border border-red-200 bg-red-50 px-3 py-2 text-xs text-red-700">
              {formError}
            </div>
          )}
          <Input
            label="Full Name *"
            value={fullName}
            onChange={(e) => setFullName(e.target.value)}
            required
          />
          <Input
            label="Username *"
            value={username}
            onChange={(e) => setUsername(e.target.value)}
            required
          />
          <Input label="Phone" value={phone} onChange={(e) => setPhone(e.target.value)} />
          <Select
            label="Role *"
            value={roleId}
            onChange={(e) => setRoleId(e.target.value)}
            options={(directory?.roles ?? []).map((r) => ({ value: r.id, label: r.name }))}
          />
          {(directory?.branches ?? []).length > 0 && (
            <Select
              label="Branch *"
              value={branchId}
              onChange={(e) => setBranchId(e.target.value)}
              options={(directory?.branches ?? []).map((b) => ({ value: b.id, label: b.name }))}
            />
          )}
          {!editing && (
            <Input
              label="Initial Password (min 8 chars) *"
              type="password"
              value={password}
              onChange={(e) => setPassword(e.target.value)}
              required
            />
          )}
          <label className="flex items-center gap-2 text-xs text-ink">
            <input
              type="checkbox"
              checked={isActive}
              onChange={(e) => setIsActive(e.target.checked)}
            />
            Account Active
          </label>
          <div className="flex justify-end gap-2 border-t border-border pt-2">
            <Button type="button" variant="secondary" onClick={() => setFormOpen(false)}>
              Cancel
            </Button>
            <Button type="submit" disabled={saving}>
              {saving ? "Saving..." : editing ? "Save Changes" : "Create Employee"}
            </Button>
          </div>
        </form>
      </Dialog>

      <Dialog
        open={Boolean(resetTarget)}
        onClose={() => setResetTarget(null)}
        title={`Reset Password — @${resetTarget?.username ?? ""}`}
      >
        <form onSubmit={handleResetPassword} className="space-y-3">
          {resetError && (
            <div className="rounded border border-red-200 bg-red-50 px-3 py-2 text-xs text-red-700">
              {resetError}
            </div>
          )}
          <Input
            label="New Password (min 8 chars) *"
            type="password"
            value={newPassword}
            onChange={(e) => setNewPassword(e.target.value)}
            required
          />
          <div className="flex justify-end gap-2 border-t border-border pt-2">
            <Button type="button" variant="secondary" onClick={() => setResetTarget(null)}>
              Cancel
            </Button>
            <Button type="submit" disabled={resetting}>
              {resetting ? "Resetting..." : "Reset Password"}
            </Button>
          </div>
        </form>
      </Dialog>
    </div>
  );
}
