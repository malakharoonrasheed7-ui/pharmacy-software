import { useCallback, useEffect, useMemo, useState, type FormEvent } from "react";
import { Eye, Pencil, Plus, Power, ShieldCheck } from "lucide-react";
import { Badge } from "@/components/ui/Badge";
import { Button } from "@/components/ui/Button";
import { Card } from "@/components/ui/Card";
import { DataTable, type ColumnDef } from "@/components/ui/DataTable";
import { Dialog } from "@/components/ui/Dialog";
import { Input } from "@/components/ui/Input";
import { Select } from "@/components/ui/Select";
import { Textarea } from "@/components/ui/Textarea";
import { useToast } from "@/components/ui/Toast";
import { cn } from "@/lib/cn";
import { formatMoneyMinor, parseMoneyToMinor } from "@/lib/format";
import { IpcError, purchasingApi, suppliersApi } from "@/lib/ipc";
import type { PharmacyProfile, SessionUser } from "@/types/core";
import type {
  PurchaseInvoice,
  PurchaseReturn,
  Supplier,
  SupplierLedgerEntry,
  SupplierLedgerReconciliation,
  SupplierPayment,
} from "@/types/purchasing";

type DetailTab = "ledger" | "invoices" | "payments" | "returns";

export function SuppliersPage({
  pharmacy,
  session,
}: {
  pharmacy: PharmacyProfile | null;
  session: SessionUser;
}) {
  const { notify } = useToast();
  const perms = useMemo(() => new Set(session.permissions), [session.permissions]);
  const canManage = perms.has("supplier.manage");
  const canViewLedger = perms.has("supplier.ledger.view") || canManage;
  const currencySymbol = pharmacy?.currencySymbol ?? "Rs.";

  const [suppliers, setSuppliers] = useState<Supplier[]>([]);
  const [search, setSearch] = useState("");
  const [statusFilter, setStatusFilter] = useState<"ALL" | "ACTIVE" | "INACTIVE">("ALL");
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);

  // Add/Edit Dialog
  const [formOpen, setFormOpen] = useState(false);
  const [editing, setEditing] = useState<Supplier | null>(null);
  const [fName, setFName] = useState("");
  const [fCompany, setFCompany] = useState("");
  const [fContact, setFContact] = useState("");
  const [fPhone, setFPhone] = useState("");
  const [fEmail, setFEmail] = useState("");
  const [fCity, setFCity] = useState("");
  const [fAddress, setFAddress] = useState("");
  const [fTaxNo, setFTaxNo] = useState("");
  const [fOpeningBal, setFOpeningBal] = useState("0.00");
  const [fNotes, setFNotes] = useState("");
  const [fActive, setFActive] = useState(true);
  const [formErr, setFormErr] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);

  // Detail Modal
  const [detailSupplier, setDetailSupplier] = useState<Supplier | null>(null);
  const [detailTab, setDetailTab] = useState<DetailTab>("ledger");
  const [ledger, setLedger] = useState<SupplierLedgerEntry[]>([]);
  const [reconciliation, setReconciliation] =
    useState<SupplierLedgerReconciliation | null>(null);
  const [suppInvoices, setSuppInvoices] = useState<PurchaseInvoice[]>([]);
  const [suppPayments, setSuppPayments] = useState<SupplierPayment[]>([]);
  const [suppReturns, setSuppReturns] = useState<PurchaseReturn[]>([]);

  // Ledger Adjustment inside Detail
  const [adjType, setAdjType] = useState<"DEBIT_ADJUSTMENT" | "CREDIT_ADJUSTMENT">(
    "DEBIT_ADJUSTMENT"
  );
  const [adjAmount, setAdjAmount] = useState("");
  const [adjNotes, setAdjNotes] = useState("");
  const [adjErr, setAdjErr] = useState<string | null>(null);

  const fetchSuppliers = useCallback(
    () =>
      suppliersApi.list({
        search: search.trim() || undefined,
        isActive: statusFilter === "ALL" ? undefined : statusFilter === "ACTIVE",
      }),
    [search, statusFilter]
  );

  const loadSuppliers = useCallback(async () => {
    setError(null);
    setLoading(true);
    try {
      const list = await fetchSuppliers();
      setSuppliers(list);
    } catch (err) {
      setError(err instanceof IpcError ? err.message : "Failed to load suppliers.");
    } finally {
      setLoading(false);
    }
  }, [fetchSuppliers]);

  useEffect(() => {
    let cancelled = false;
    void fetchSuppliers()
      .then((list) => {
        if (!cancelled) {
          setSuppliers(list);
          setError(null);
          setLoading(false);
        }
      })
      .catch((err: unknown) => {
        if (!cancelled) {
          setError(err instanceof IpcError ? err.message : "Failed to load suppliers.");
          setLoading(false);
        }
      });
    return () => {
      cancelled = true;
    };
  }, [fetchSuppliers]);

  const openCreate = () => {
    setEditing(null);
    setFName("");
    setFCompany("");
    setFContact("");
    setFPhone("");
    setFEmail("");
    setFCity("");
    setFAddress("");
    setFTaxNo("");
    setFOpeningBal("0.00");
    setFNotes("");
    setFActive(true);
    setFormErr(null);
    setFormOpen(true);
  };

  const openEdit = (s: Supplier) => {
    setEditing(s);
    setFName(s.name);
    setFCompany(s.companyName ?? "");
    setFContact(s.contactPerson ?? "");
    setFPhone(s.phone ?? "");
    setFEmail(s.email ?? "");
    setFCity(s.city ?? "");
    setFAddress(s.address ?? "");
    setFTaxNo(s.taxNo ?? "");
    setFNotes(s.notes ?? "");
    setFActive(s.isActive);
    setFormErr(null);
    setFormOpen(true);
  };

  const loadDetailData = async (s: Supplier) => {
    setDetailSupplier(s);
    setDetailTab(canViewLedger ? "ledger" : "invoices");
    setAdjAmount("");
    setAdjNotes("");
    setAdjErr(null);
    try {
      const [led, rec, invs, pays, rets] = await Promise.all([
        canViewLedger ? suppliersApi.listLedger(s.id) : Promise.resolve([]),
        canViewLedger ? suppliersApi.reconcileLedger(s.id) : Promise.resolve(null),
        purchasingApi.listPurchaseInvoices(s.id),
        purchasingApi.listSupplierPayments(s.id),
        purchasingApi.listPurchaseReturns(s.id),
      ]);
      setLedger(led);
      setReconciliation(rec);
      setSuppInvoices(invs);
      setSuppPayments(pays);
      setSuppReturns(rets);
    } catch {
      // partial permissions handled gracefully
    }
  };

  const handleSaveSupplier = async (e: FormEvent) => {
    e.preventDefault();
    setFormErr(null);
    let openingMinor = 0;
    if (!editing) {
      const parsed = parseMoneyToMinor(fOpeningBal);
      if (parsed === null) {
        setFormErr("Opening balance must be a valid decimal (e.g. 500.00).");
        return;
      }
      openingMinor = parsed;
    }

    setSaving(true);
    try {
      await suppliersApi.upsert({
        id: editing?.id,
        name: fName,
        companyName: fCompany || undefined,
        contactPerson: fContact || undefined,
        phone: fPhone || undefined,
        email: fEmail || undefined,
        city: fCity || undefined,
        address: fAddress || undefined,
        taxNo: fTaxNo || undefined,
        openingBalanceMinor: editing ? undefined : openingMinor,
        notes: fNotes || undefined,
        isActive: fActive,
      });
      notify({
        tone: "success",
        title: editing ? "Supplier updated" : "Supplier added",
        message: fName,
      });
      setFormOpen(false);
      await loadSuppliers();
    } catch (err) {
      setFormErr(err instanceof IpcError ? err.message : "Failed to save supplier.");
    } finally {
      setSaving(false);
    }
  };

  const handleToggleActive = async (s: Supplier) => {
    try {
      await suppliersApi.setActive(s.id, !s.isActive);
      notify({
        tone: "info",
        title: s.isActive ? "Supplier deactivated" : "Supplier activated",
        message: s.name,
      });
      await loadSuppliers();
    } catch (err) {
      notify({
        tone: "error",
        title: "Status update failed",
        message: err instanceof IpcError ? err.message : "Operation failed.",
      });
    }
  };

  const handlePostAdjustment = async (e: FormEvent) => {
    e.preventDefault();
    if (!detailSupplier) return;
    setAdjErr(null);
    const minor = parseMoneyToMinor(adjAmount);
    if (minor === null || minor <= 0) {
      setAdjErr("Enter a positive decimal amount.");
      return;
    }
    if (adjNotes.trim().length < 3) {
      setAdjErr("Enter adjustment notes (at least 3 characters).");
      return;
    }
    try {
      await suppliersApi.createLedgerAdjustment({
        supplierId: detailSupplier.id,
        adjustmentType: adjType,
        amountMinor: minor,
        notes: adjNotes.trim(),
      });
      notify({ tone: "success", title: "Supplier ledger adjustment posted" });
      await loadSuppliers();
      await loadDetailData(detailSupplier);
    } catch (err) {
      setAdjErr(err instanceof IpcError ? err.message : "Adjustment failed.");
    }
  };

  const columns: ColumnDef<Supplier>[] = [
    {
      key: "name",
      header: "Supplier",
      sortValue: (s) => s.name,
      render: (s) => (
        <div>
          <div className="font-medium text-ink">{s.name}</div>
          <div className="text-2xs text-ink-muted">
            {s.code} • {s.companyName ?? "—"}
          </div>
        </div>
      ),
    },
    {
      key: "contact",
      header: "Contact / City",
      render: (s) => (
        <div className="text-2xs">
          <div>{s.phone ?? "—"}</div>
          <div className="text-ink-muted">
            {[s.contactPerson, s.city].filter(Boolean).join(" • ") || "—"}
          </div>
        </div>
      ),
    },
    {
      key: "invoiced",
      header: "Total Invoiced",
      align: "right",
      sortValue: (s) => s.totalInvoicedMinor,
      render: (s) => formatMoneyMinor(s.totalInvoicedMinor, currencySymbol),
    },
    {
      key: "paid",
      header: "Total Paid",
      align: "right",
      sortValue: (s) => s.totalPaidMinor,
      render: (s) => formatMoneyMinor(s.totalPaidMinor, currencySymbol),
    },
    {
      key: "balance",
      header: "Outstanding",
      align: "right",
      sortValue: (s) => s.outstandingBalanceMinor,
      render: (s) => (
        <span
          className={cn(
            "font-mono font-semibold",
            s.outstandingBalanceMinor > 0
              ? "text-amber-700"
              : s.outstandingBalanceMinor < 0
                ? "text-emerald-700"
                : "text-ink"
          )}
        >
          {formatMoneyMinor(s.outstandingBalanceMinor, currencySymbol)}
        </span>
      ),
    },
    {
      key: "status",
      header: "Status",
      render: (s) => (
        <Badge tone={s.isActive ? "green" : "neutral"}>
          {s.isActive ? "Active" : "Inactive"}
        </Badge>
      ),
    },
    {
      key: "actions",
      header: "Actions",
      align: "right",
      render: (s) => (
        <div className="inline-flex items-center gap-1">
          <Button
            variant="ghost"
            size="sm"
            onClick={() => void loadDetailData(s)}
            title="View Ledger & History"
          >
            <Eye className="h-3.5 w-3.5" />
          </Button>
          {canManage && (
            <>
              <Button
                variant="ghost"
                size="sm"
                onClick={() => openEdit(s)}
                title="Edit Supplier"
              >
                <Pencil className="h-3.5 w-3.5" />
              </Button>
              <Button
                variant="ghost"
                size="sm"
                onClick={() => void handleToggleActive(s)}
                title={s.isActive ? "Deactivate" : "Activate"}
              >
                <Power className="h-3.5 w-3.5" />
              </Button>
            </>
          )}
        </div>
      ),
    },
  ];

  return (
    <div className="space-y-3">
      <DataTable
        rows={suppliers}
        columns={columns}
        rowKey={(s) => s.id}
        searchText={search}
        onSearchChange={setSearch}
        searchPlaceholder="Search suppliers by name, company, phone, city, code..."
        loading={loading}
        error={error}
        emptyMessage="No suppliers found. Add your first pharmaceutical distributor."
        toolbarRight={
          <div className="flex items-center gap-2">
            <select
              value={statusFilter}
              onChange={(e) =>
                setStatusFilter(e.target.value as "ALL" | "ACTIVE" | "INACTIVE")
              }
              className="h-7 rounded border border-border bg-white px-2 text-xs text-ink"
            >
              <option value="ALL">All Statuses</option>
              <option value="ACTIVE">Active Only</option>
              <option value="INACTIVE">Inactive Only</option>
            </select>
            {canManage && (
              <Button size="sm" onClick={openCreate}>
                <Plus className="h-3.5 w-3.5" />
                Add Supplier
              </Button>
            )}
          </div>
        }
        pageSize={12}
      />

      {/* Add / Edit Supplier Modal */}
      <Dialog
        open={formOpen}
        title={editing ? `Edit Supplier — ${editing.name}` : "Add Supplier"}
        onClose={() => setFormOpen(false)}
        widthClass="max-w-xl"
      >
        <form onSubmit={handleSaveSupplier} className="space-y-3">
          {formErr && (
            <div className="rounded border border-red-200 bg-red-50 px-3 py-1.5 text-xs text-red-700">
              {formErr}
            </div>
          )}

          <div className="grid grid-cols-1 gap-2.5 sm:grid-cols-2">
            <Input
              label="Supplier Name *"
              value={fName}
              onChange={(e) => setFName(e.target.value)}
              required
              autoFocus
            />
            <Input
              label="Company Name"
              value={fCompany}
              onChange={(e) => setFCompany(e.target.value)}
            />
            <Input
              label="Contact Person"
              value={fContact}
              onChange={(e) => setFContact(e.target.value)}
            />
            <Input
              label="Phone Number"
              value={fPhone}
              onChange={(e) => setFPhone(e.target.value)}
            />
            <Input
              label="Email"
              type="email"
              value={fEmail}
              onChange={(e) => setFEmail(e.target.value)}
            />
            <Input
              label="City"
              value={fCity}
              onChange={(e) => setFCity(e.target.value)}
            />
            <Input
              label="Tax / NTN Number"
              value={fTaxNo}
              onChange={(e) => setFTaxNo(e.target.value)}
            />
            {!editing && (
              <Input
                label={`Opening Balance (${currencySymbol})`}
                value={fOpeningBal}
                onChange={(e) => setFOpeningBal(e.target.value)}
              />
            )}
          </div>

          <Input
            label="Address"
            value={fAddress}
            onChange={(e) => setFAddress(e.target.value)}
          />
          <Textarea
            label="Notes"
            value={fNotes}
            onChange={(e) => setFNotes(e.target.value)}
            rows={2}
          />

          <label className="flex items-center gap-2 text-xs text-ink-secondary">
            <input
              type="checkbox"
              checked={fActive}
              onChange={(e) => setFActive(e.target.checked)}
            />
            Active supplier
          </label>

          <div className="flex justify-end gap-2 border-t border-border pt-3">
            <Button variant="secondary" size="sm" onClick={() => setFormOpen(false)}>
              Cancel
            </Button>
            <Button type="submit" size="sm" disabled={saving}>
              {saving ? "Saving..." : editing ? "Update Supplier" : "Create Supplier"}
            </Button>
          </div>
        </form>
      </Dialog>

      {/* Supplier Detail & Ledger Dialog */}
      <Dialog
        open={Boolean(detailSupplier)}
        title={detailSupplier ? `${detailSupplier.name} (${detailSupplier.code})` : ""}
        subtitle={
          detailSupplier
            ? `${detailSupplier.companyName ?? ""} • ${detailSupplier.phone ?? "No phone"}`
            : undefined
        }
        onClose={() => setDetailSupplier(null)}
        widthClass="max-w-4xl"
      >
        {detailSupplier && (
          <div className="space-y-3 text-xs">
            <div className="grid grid-cols-2 gap-2 sm:grid-cols-4">
              <Card className="p-2.5">
                <div className="text-2xs text-ink-muted">Outstanding Balance</div>
                <div className="mt-0.5 font-mono text-sm font-semibold text-ink">
                  {formatMoneyMinor(
                    reconciliation?.latestEntryBalanceMinor ??
                      detailSupplier.outstandingBalanceMinor,
                    currencySymbol
                  )}
                </div>
              </Card>
              <Card className="p-2.5">
                <div className="text-2xs text-ink-muted">Total Invoiced</div>
                <div className="mt-0.5 font-mono text-sm font-semibold text-ink">
                  {formatMoneyMinor(detailSupplier.totalInvoicedMinor, currencySymbol)}
                </div>
              </Card>
              <Card className="p-2.5">
                <div className="text-2xs text-ink-muted">Total Paid</div>
                <div className="mt-0.5 font-mono text-sm font-semibold text-ink">
                  {formatMoneyMinor(detailSupplier.totalPaidMinor, currencySymbol)}
                </div>
              </Card>
              <Card className="p-2.5">
                <div className="text-2xs text-ink-muted">Ledger Reconciliation</div>
                <div className="mt-0.5 flex items-center gap-1 font-semibold">
                  <ShieldCheck className="h-3.5 w-3.5 text-emerald-600" />
                  {reconciliation
                    ? reconciliation.reconciles
                      ? "Reconciled"
                      : "Mismatch"
                    : "Restricted"}
                </div>
              </Card>
            </div>

            <div className="flex flex-wrap gap-1 border-b border-border pb-2">
              {canViewLedger && (
                <button
                  type="button"
                  onClick={() => setDetailTab("ledger")}
                  className={cn(
                    "rounded px-2.5 py-1 text-xs font-medium",
                    detailTab === "ledger"
                      ? "bg-accent text-white"
                      : "border border-border bg-white text-ink-secondary"
                  )}
                >
                  Ledger ({ledger.length})
                </button>
              )}
              <button
                type="button"
                onClick={() => setDetailTab("invoices")}
                className={cn(
                  "rounded px-2.5 py-1 text-xs font-medium",
                  detailTab === "invoices"
                    ? "bg-accent text-white"
                    : "border border-border bg-white text-ink-secondary"
                )}
              >
                Invoices ({suppInvoices.length})
              </button>
              <button
                type="button"
                onClick={() => setDetailTab("payments")}
                className={cn(
                  "rounded px-2.5 py-1 text-xs font-medium",
                  detailTab === "payments"
                    ? "bg-accent text-white"
                    : "border border-border bg-white text-ink-secondary"
                )}
              >
                Payments ({suppPayments.length})
              </button>
              <button
                type="button"
                onClick={() => setDetailTab("returns")}
                className={cn(
                  "rounded px-2.5 py-1 text-xs font-medium",
                  detailTab === "returns"
                    ? "bg-accent text-white"
                    : "border border-border bg-white text-ink-secondary"
                )}
              >
                Returns ({suppReturns.length})
              </button>
            </div>

            {detailTab === "ledger" && (
              <div className="space-y-3">
                <div className="max-h-56 overflow-auto rounded border border-border">
                  <table className="w-full border-collapse text-left text-2xs">
                    <thead className="bg-surface-muted font-semibold text-ink-muted">
                      <tr className="border-b border-border">
                        <th className="px-2 py-1.5">Date</th>
                        <th className="px-2 py-1.5">Type</th>
                        <th className="px-2 py-1.5">Notes</th>
                        <th className="px-2 py-1.5 text-right">Debit (-)</th>
                        <th className="px-2 py-1.5 text-right">Credit (+)</th>
                        <th className="px-2 py-1.5 text-right">Balance</th>
                      </tr>
                    </thead>
                    <tbody className="divide-y divide-border">
                      {ledger.length === 0 ? (
                        <tr>
                          <td colSpan={6} className="px-3 py-4 text-center text-ink-muted">
                            No ledger entries recorded.
                          </td>
                        </tr>
                      ) : (
                        ledger.map((e) => (
                          <tr key={e.id}>
                            <td className="px-2 py-1 font-mono">{e.entryDate}</td>
                            <td className="px-2 py-1">{e.entryType}</td>
                            <td className="px-2 py-1 text-ink-secondary">{e.notes ?? "—"}</td>
                            <td className="px-2 py-1 text-right font-mono text-emerald-700">
                              {e.debitMinor > 0
                                ? formatMoneyMinor(e.debitMinor, currencySymbol)
                                : "—"}
                            </td>
                            <td className="px-2 py-1 text-right font-mono text-amber-700">
                              {e.creditMinor > 0
                                ? formatMoneyMinor(e.creditMinor, currencySymbol)
                                : "—"}
                            </td>
                            <td className="px-2 py-1 text-right font-mono font-semibold">
                              {formatMoneyMinor(e.balanceAfterMinor, currencySymbol)}
                            </td>
                          </tr>
                        ))
                      )}
                    </tbody>
                  </table>
                </div>

                {canManage && (
                  <form
                    onSubmit={handlePostAdjustment}
                    className="grid grid-cols-1 gap-2 rounded border border-border bg-surface-muted p-2.5 sm:grid-cols-4"
                  >
                    <Select
                      label="Ledger Adjustment"
                      value={adjType}
                      onChange={(e) =>
                        setAdjType(
                          e.target.value as "DEBIT_ADJUSTMENT" | "CREDIT_ADJUSTMENT"
                        )
                      }
                      options={[
                        { value: "DEBIT_ADJUSTMENT", label: "Debit (- Payable)" },
                        { value: "CREDIT_ADJUSTMENT", label: "Credit (+ Payable)" },
                      ]}
                    />
                    <Input
                      label={`Amount (${currencySymbol})`}
                      value={adjAmount}
                      onChange={(e) => setAdjAmount(e.target.value)}
                      placeholder="0.00"
                    />
                    <Input
                      label="Notes *"
                      value={adjNotes}
                      onChange={(e) => setAdjNotes(e.target.value)}
                      placeholder="Adjustment reason"
                    />
                    <div className="flex items-end">
                      <Button type="submit" size="sm" className="w-full">
                        Post Adjustment
                      </Button>
                    </div>
                    {adjErr && (
                      <div className="sm:col-span-4 text-2xs text-red-600">{adjErr}</div>
                    )}
                  </form>
                )}
              </div>
            )}

            {detailTab === "invoices" && (
              <div className="max-h-60 overflow-auto rounded border border-border">
                <table className="w-full border-collapse text-left text-2xs">
                  <thead className="bg-surface-muted font-semibold text-ink-muted">
                    <tr className="border-b border-border">
                      <th className="px-2 py-1.5">Invoice #</th>
                      <th className="px-2 py-1.5">Date</th>
                      <th className="px-2 py-1.5">Status</th>
                      <th className="px-2 py-1.5 text-right">Total</th>
                      <th className="px-2 py-1.5 text-right">Balance Due</th>
                    </tr>
                  </thead>
                  <tbody className="divide-y divide-border">
                    {suppInvoices.map((inv) => (
                      <tr key={inv.id}>
                        <td className="px-2 py-1 font-mono font-medium">{inv.invoiceNumber}</td>
                        <td className="px-2 py-1 font-mono">{inv.invoiceDate}</td>
                        <td className="px-2 py-1">{inv.status}</td>
                        <td className="px-2 py-1 text-right font-mono">
                          {formatMoneyMinor(inv.totalMinor, currencySymbol)}
                        </td>
                        <td className="px-2 py-1 text-right font-mono">
                          {formatMoneyMinor(inv.balanceDueMinor, currencySymbol)}
                        </td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            )}

            {detailTab === "payments" && (
              <div className="max-h-60 overflow-auto rounded border border-border">
                <table className="w-full border-collapse text-left text-2xs">
                  <thead className="bg-surface-muted font-semibold text-ink-muted">
                    <tr className="border-b border-border">
                      <th className="px-2 py-1.5">Payment #</th>
                      <th className="px-2 py-1.5">Date</th>
                      <th className="px-2 py-1.5">Method</th>
                      <th className="px-2 py-1.5">Status</th>
                      <th className="px-2 py-1.5 text-right">Amount</th>
                    </tr>
                  </thead>
                  <tbody className="divide-y divide-border">
                    {suppPayments.map((p) => (
                      <tr key={p.id}>
                        <td className="px-2 py-1 font-mono font-medium">{p.paymentNo}</td>
                        <td className="px-2 py-1 font-mono">{p.paymentDate}</td>
                        <td className="px-2 py-1">{p.paymentMethod}</td>
                        <td className="px-2 py-1">{p.status}</td>
                        <td className="px-2 py-1 text-right font-mono">
                          {formatMoneyMinor(p.amountMinor, currencySymbol)}
                        </td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            )}

            {detailTab === "returns" && (
              <div className="max-h-60 overflow-auto rounded border border-border">
                <table className="w-full border-collapse text-left text-2xs">
                  <thead className="bg-surface-muted font-semibold text-ink-muted">
                    <tr className="border-b border-border">
                      <th className="px-2 py-1.5">Return #</th>
                      <th className="px-2 py-1.5">Date</th>
                      <th className="px-2 py-1.5">Reason</th>
                      <th className="px-2 py-1.5 text-right">Credit Total</th>
                    </tr>
                  </thead>
                  <tbody className="divide-y divide-border">
                    {suppReturns.map((r) => (
                      <tr key={r.id}>
                        <td className="px-2 py-1 font-mono font-medium">{r.returnNumber}</td>
                        <td className="px-2 py-1 font-mono">{r.returnDate}</td>
                        <td className="px-2 py-1">{r.reason}</td>
                        <td className="px-2 py-1 text-right font-mono">
                          {formatMoneyMinor(r.totalMinor, currencySymbol)}
                        </td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            )}
          </div>
        )}
      </Dialog>
    </div>
  );
}
