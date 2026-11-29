import { useCallback, useEffect, useMemo, useState, type FormEvent } from "react";
import {
  CheckCircle2,
  CreditCard,
  Download,
  Edit3,
  Eye,
  Plus,
  RotateCcw,
  UserCheck,
  UserX,
} from "lucide-react";
import { Badge } from "@/components/ui/Badge";
import { Button } from "@/components/ui/Button";
import { Card } from "@/components/ui/Card";
import { DataTable, type ColumnDef } from "@/components/ui/DataTable";
import { Dialog } from "@/components/ui/Dialog";
import { Input } from "@/components/ui/Input";
import { Select } from "@/components/ui/Select";
import { Textarea } from "@/components/ui/Textarea";
import { useToast } from "@/components/ui/Toast";
import { formatMoneyMinor, minorToInputString, parseMoneyToMinor } from "@/lib/format";
import { customersApi, IpcError } from "@/lib/ipc";
import type { PharmacyProfile, SessionUser } from "@/types/core";
import type { Customer, CustomerDetail, CustomerStatement } from "@/types/customers";

type DetailTab = "overview" | "sales" | "payments" | "ledger" | "prescriptions";

export function CustomersPage({
  pharmacy,
  session,
}: {
  pharmacy: PharmacyProfile | null;
  session: SessionUser;
}) {
  const { notify } = useToast();
  const perms = useMemo(() => new Set(session.permissions), [session.permissions]);
  const canCreate = perms.has("customer.create") || perms.has("customer.manage");
  const canUpdate = perms.has("customer.update") || perms.has("customer.manage");
  const canCreditAuth = perms.has("customer.credit.authorize") || perms.has("customer.manage");
  const canCollectPay = perms.has("customer.payment.create") || perms.has("customer.manage");
  const canReversePay = perms.has("customer.payment.reverse") || perms.has("customer.manage");
  const canViewLedger = perms.has("customer.ledger.view") || perms.has("customer.manage");

  const currencySymbol = pharmacy?.currencySymbol ?? "Rs.";

  const [customers, setCustomers] = useState<Customer[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [search, setSearch] = useState("");
  const [activeFilter, setActiveFilter] = useState<"ALL" | "ACTIVE" | "INACTIVE">("ACTIVE");
  const [onlyWithBalance, setOnlyWithBalance] = useState(false);

  // Create / Edit Modal
  const [formOpen, setFormOpen] = useState(false);
  const [editing, setEditing] = useState<Customer | null>(null);
  const [fName, setFName] = useState("");
  const [fPhone, setFPhone] = useState("");
  const [fEmail, setFEmail] = useState("");
  const [fAddress, setFAddress] = useState("");
  const [fCnic, setFCnic] = useState("");
  const [fType, setFType] = useState("REGULAR");
  const [fCreditLimit, setFCreditLimit] = useState("0.00");
  const [fOpeningBal, setFOpeningBal] = useState("0.00");
  const [fNotes, setFNotes] = useState("");
  const [formErr, setFormErr] = useState<string | null>(null);
  const [formBusy, setFormBusy] = useState(false);

  // Detail Modal
  const [detail, setDetail] = useState<CustomerDetail | null>(null);
  const [detailTab, setDetailTab] = useState<DetailTab>("overview");
  const [statement, setStatement] = useState<CustomerStatement | null>(null);

  // Payment Modal
  const [payOpen, setPayOpen] = useState(false);
  const [payCustomer, setPayCustomer] = useState<Customer | null>(null);
  const [payMethod, setPayMethod] = useState<"CASH" | "CARD" | "BANK" | "CHEQUE" | "OTHER">("CASH");
  const [payAmount, setPayAmount] = useState("");
  const [payRef, setPayRef] = useState("");
  const [payNotes, setPayNotes] = useState("");
  const [payErr, setPayErr] = useState<string | null>(null);
  const [payBusy, setPayBusy] = useState(false);

  // Reverse Payment Modal
  const [revPayId, setRevPayId] = useState<string | null>(null);
  const [revReason, setRevReason] = useState("");
  const [revErr, setRevErr] = useState<string | null>(null);

  const fetchList = useCallback(
    () =>
      customersApi.list({
        search: search.trim() || undefined,
        isActive: activeFilter === "ALL" ? undefined : activeFilter === "ACTIVE",
        hasBalance: onlyWithBalance ? true : undefined,
      }),
    [search, activeFilter, onlyWithBalance]
  );

  const reload = useCallback(async () => {
    setError(null);
    setLoading(true);
    try {
      const list = await fetchList();
      setCustomers(list);
    } catch (err) {
      setError(err instanceof IpcError ? err.message : "Failed to load customers.");
    } finally {
      setLoading(false);
    }
  }, [fetchList]);

  useEffect(() => {
    let cancelled = false;
    void fetchList()
      .then((list) => {
        if (cancelled) return;
        setCustomers(list);
        setError(null);
      })
      .catch((err: unknown) => {
        if (cancelled) return;
        setError(err instanceof IpcError ? err.message : "Failed to load customers.");
      })
      .finally(() => {
        if (!cancelled) setLoading(false);
      });
    return () => {
      cancelled = true;
    };
  }, [fetchList]);

  const openCreate = () => {
    setEditing(null);
    setFName("");
    setFPhone("");
    setFEmail("");
    setFAddress("");
    setFCnic("");
    setFType("REGULAR");
    setFCreditLimit("0.00");
    setFOpeningBal("0.00");
    setFNotes("");
    setFormErr(null);
    setFormOpen(true);
  };

  const openEdit = (c: Customer) => {
    setEditing(c);
    setFName(c.name);
    setFPhone(c.phone ?? "");
    setFEmail(c.email ?? "");
    setFAddress(c.address ?? "");
    setFCnic(c.cnicOrId ?? "");
    setFType(c.customerType);
    setFCreditLimit(minorToInputString(c.creditLimitMinor));
    setFOpeningBal(minorToInputString(c.openingBalanceMinor));
    setFNotes(c.notes ?? "");
    setFormErr(null);
    setFormOpen(true);
  };

  const handleSaveCustomer = async (e: FormEvent) => {
    e.preventDefault();
    setFormErr(null);
    const creditMinor = parseMoneyToMinor(fCreditLimit);
    const openMinor = parseMoneyToMinor(fOpeningBal);
    if (creditMinor === null || creditMinor < 0) {
      setFormErr("Enter a valid non-negative credit limit.");
      return;
    }
    if (!editing && (openMinor === null || openMinor < 0)) {
      setFormErr("Enter a valid non-negative opening balance.");
      return;
    }
    setFormBusy(true);
    try {
      await customersApi.upsert({
        id: editing?.id,
        name: fName.trim(),
        phone: fPhone.trim() || undefined,
        email: fEmail.trim() || undefined,
        address: fAddress.trim() || undefined,
        cnicOrId: fCnic.trim() || undefined,
        customerType: fType,
        creditLimitMinor: creditMinor,
        openingBalanceMinor: editing ? undefined : (openMinor ?? 0),
        notes: fNotes.trim() || undefined,
      });
      notify({
        tone: "success",
        title: editing ? "Customer Updated" : "Customer Created",
      });
      setFormOpen(false);
      await reload();
    } catch (err) {
      setFormErr(err instanceof IpcError ? err.message : "Failed to save customer.");
    } finally {
      setFormBusy(false);
    }
  };

  const openDetail = async (c: Customer) => {
    try {
      const [d, st] = await Promise.all([
        customersApi.getDetail(c.id),
        canViewLedger ? customersApi.getStatement(c.id) : Promise.resolve(null),
      ]);
      setDetail(d);
      setStatement(st);
      setDetailTab("overview");
    } catch (err) {
      notify({
        tone: "error",
        title: "Unable to load profile",
        message: err instanceof IpcError ? err.message : "Operation failed.",
      });
    }
  };

  const openCollectPayment = (c: Customer) => {
    setPayCustomer(c);
    setPayMethod("CASH");
    setPayAmount(minorToInputString(Math.max(0, c.outstandingBalanceMinor)));
    setPayRef("");
    setPayNotes("");
    setPayErr(null);
    setPayOpen(true);
  };

  const handleCollectPayment = async (e: FormEvent) => {
    e.preventDefault();
    if (!payCustomer) return;
    setPayErr(null);
    const amt = parseMoneyToMinor(payAmount);
    if (amt === null || amt <= 0) {
      setPayErr("Enter a positive payment amount.");
      return;
    }
    setPayBusy(true);
    try {
      const res = await customersApi.collectPayment({
        idempotencyKey: `cpay-${Date.now()}-${Math.random().toString(36).slice(2, 8)}`,
        customerId: payCustomer.id,
        paymentMethod: payMethod,
        amountMinor: amt,
        referenceNo: payRef.trim() || undefined,
        notes: payNotes.trim() || undefined,
        autoAllocate: true,
      });
      notify({
        tone: "success",
        title: "Payment Collected",
        message: `${res.paymentNo} • ${formatMoneyMinor(res.amountMinor, currencySymbol)}`,
      });
      setPayOpen(false);
      await reload();
      if (detail && detail.customer.id === payCustomer.id) {
        await openDetail(payCustomer);
      }
    } catch (err) {
      setPayErr(err instanceof IpcError ? err.message : "Payment collection failed.");
    } finally {
      setPayBusy(false);
    }
  };

  const handleReversePayment = async (e: FormEvent) => {
    e.preventDefault();
    if (!revPayId) return;
    setRevErr(null);
    if (revReason.trim().length < 3) {
      setRevErr("Reversal reason (at least 3 characters) is required.");
      return;
    }
    try {
      await customersApi.reversePayment(revPayId, revReason.trim());
      notify({ tone: "success", title: "Customer Payment Reversed" });
      setRevPayId(null);
      setRevReason("");
      await reload();
      if (detail) {
        await openDetail(detail.customer);
      }
    } catch (err) {
      setRevErr(err instanceof IpcError ? err.message : "Reversal failed.");
    }
  };

  const handleExportStatementCsv = () => {
    if (!statement) return;
    const rows = [
      ["Date", "Type", "Reference", "Description", "Debit", "Credit", "Balance"],
      ...statement.entries.map((e) => [
        e.entryDate,
        e.entryType,
        e.referenceType,
        (e.description ?? e.notes ?? "").replace(/"/g, '""'),
        minorToInputString(e.debitMinor),
        minorToInputString(e.creditMinor),
        minorToInputString(e.balanceAfterMinor),
      ]),
    ];
    const csv = rows.map((r) => r.map((v) => `"${v}"`).join(",")).join("\n");
    const blob = new Blob([csv], { type: "text/csv;charset=utf-8;" });
    const url = URL.createObjectURL(blob);
    const a = document.createElement("a");
    a.href = url;
    a.download = `statement-${statement.customer.code}.csv`;
    a.click();
    URL.revokeObjectURL(url);
  };

  const columns: ColumnDef<Customer>[] = [
    {
      key: "code",
      header: "Customer",
      render: (c) => (
        <div>
          <div className="font-medium text-ink">
            {c.name}{" "}
            {c.isWalkIn && <Badge tone="neutral">Walk-In</Badge>}
          </div>
          <div className="font-mono text-2xs text-ink-muted">
            {c.code} {c.phone ? `• ${c.phone}` : ""}
          </div>
        </div>
      ),
    },
    {
      key: "type",
      header: "Type",
      render: (c) => <span className="text-2xs text-ink-secondary">{c.customerType}</span>,
    },
    {
      key: "limit",
      header: "Credit Limit",
      align: "right",
      render: (c) => (
        <span className="font-mono text-xs">
          {formatMoneyMinor(c.creditLimitMinor, currencySymbol)}
        </span>
      ),
    },
    {
      key: "outstanding",
      header: "Receivable",
      align: "right",
      render: (c) => (
        <span
          className={`font-mono text-xs font-semibold ${
            c.outstandingBalanceMinor > 0 ? "text-amber-700" : "text-ink"
          }`}
        >
          {formatMoneyMinor(c.outstandingBalanceMinor, currencySymbol)}
        </span>
      ),
    },
    {
      key: "status",
      header: "Status",
      render: (c) =>
        c.isActive ? (
          <Badge tone="green">Active</Badge>
        ) : (
          <Badge tone="neutral">Inactive</Badge>
        ),
    },
    {
      key: "actions",
      header: "",
      align: "right",
      render: (c) => (
        <div className="flex justify-end gap-1">
          <Button size="sm" variant="ghost" onClick={() => void openDetail(c)} title="Profile & Ledger">
            <Eye className="h-3.5 w-3.5" />
          </Button>
          {canCollectPay && !c.isWalkIn && (
            <Button
              size="sm"
              variant="secondary"
              onClick={() => openCollectPayment(c)}
              title="Collect Payment"
            >
              <CreditCard className="h-3 w-3" />
              Pay
            </Button>
          )}
          {canUpdate && !c.isWalkIn && (
            <Button size="sm" variant="ghost" onClick={() => openEdit(c)} title="Edit Customer">
              <Edit3 className="h-3.5 w-3.5" />
            </Button>
          )}
          {canUpdate && !c.isWalkIn && (
            <Button
              size="sm"
              variant="ghost"
              onClick={() =>
                void customersApi.setActive(c.id, !c.isActive).then(reload)
              }
              title={c.isActive ? "Deactivate" : "Activate"}
            >
              {c.isActive ? (
                <UserX className="h-3.5 w-3.5 text-amber-700" />
              ) : (
                <UserCheck className="h-3.5 w-3.5 text-emerald-700" />
              )}
            </Button>
          )}
        </div>
      ),
    },
  ];

  return (
    <div className="space-y-3">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div>
          <h1 className="text-base font-semibold text-ink">Customers & Receivables</h1>
          <p className="text-2xs text-ink-muted">
            Customer profiles, credit limits, immutable AR ledger, and payment collections
          </p>
        </div>
        {canCreate && (
          <Button size="sm" onClick={openCreate}>
            <Plus className="h-3.5 w-3.5" />
            New Customer
          </Button>
        )}
      </div>

      <Card className="p-2.5">
        <div className="flex flex-wrap items-center gap-2">
          <div className="min-w-[220px] flex-1">
            <Input
              placeholder="Search by name, phone, CNIC, or code..."
              value={search}
              onChange={(e) => setSearch(e.target.value)}
            />
          </div>
          <Select
            value={activeFilter}
            onChange={(e) =>
              setActiveFilter(e.target.value as "ALL" | "ACTIVE" | "INACTIVE")
            }
            options={[
              { value: "ACTIVE", label: "Active Only" },
              { value: "INACTIVE", label: "Inactive Only" },
              { value: "ALL", label: "All Statuses" },
            ]}
          />
          <label className="flex items-center gap-1.5 text-xs text-ink-secondary">
            <input
              type="checkbox"
              checked={onlyWithBalance}
              onChange={(e) => setOnlyWithBalance(e.target.checked)}
            />
            With Outstanding Balance
          </label>
        </div>
      </Card>

      {error && (
        <div className="rounded border border-red-200 bg-red-50 px-3 py-2 text-xs text-red-700">
          {error}
        </div>
      )}

      <DataTable
        columns={columns}
        rows={customers}
        rowKey={(c) => c.id}
        loading={loading}
        emptyMessage="No customers match your filter."
        pageSize={12}
      />

      {/* Create / Edit Modal */}
      <Dialog
        open={formOpen}
        title={editing ? `Edit Customer — ${editing.code}` : "New Customer"}
        onClose={() => setFormOpen(false)}
        widthClass="max-w-lg"
      >
        <form onSubmit={handleSaveCustomer} className="space-y-3">
          {formErr && (
            <div className="rounded border border-red-200 bg-red-50 px-3 py-2 text-xs text-red-700">
              {formErr}
            </div>
          )}
          <div className="grid grid-cols-2 gap-2.5">
            <Input
              label="Full Name *"
              value={fName}
              onChange={(e) => setFName(e.target.value)}
              required
              autoFocus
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
              label="National ID / CNIC"
              value={fCnic}
              onChange={(e) => setFCnic(e.target.value)}
            />
            <Select
              label="Customer Type"
              value={fType}
              onChange={(e) => setFType(e.target.value)}
              options={[
                { value: "REGULAR", label: "Regular" },
                { value: "CHRONIC_CARE", label: "Chronic Care" },
                { value: "CORPORATE", label: "Corporate / Clinic" },
              ]}
            />
            <Input
              label={`Credit Limit (${currencySymbol})`}
              value={fCreditLimit}
              onChange={(e) => setFCreditLimit(e.target.value)}
              disabled={!canCreditAuth}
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
            rows={2}
            value={fNotes}
            onChange={(e) => setFNotes(e.target.value)}
          />
          <div className="flex justify-end gap-2 border-t border-border pt-3">
            <Button variant="secondary" size="sm" onClick={() => setFormOpen(false)}>
              Cancel
            </Button>
            <Button type="submit" size="sm" disabled={formBusy}>
              {formBusy ? "Saving..." : "Save Customer"}
            </Button>
          </div>
        </form>
      </Dialog>

      {/* Customer Detail / Ledger / Statement Dialog */}
      <Dialog
        open={Boolean(detail)}
        title={detail ? `${detail.customer.name} (${detail.customer.code})` : ""}
        subtitle={
          detail
            ? `Outstanding: ${formatMoneyMinor(detail.customer.outstandingBalanceMinor, currencySymbol)} • Available Credit: ${formatMoneyMinor(detail.customer.availableCreditMinor, currencySymbol)}`
            : undefined
        }
        onClose={() => setDetail(null)}
        widthClass="max-w-4xl"
      >
        {detail && (
          <div className="space-y-3">
            <div className="flex flex-wrap items-center justify-between gap-2 border-b border-border pb-2">
              <div className="flex gap-1">
                {(
                  [
                    ["overview", "Profile & Credit"],
                    ["sales", `Sales (${detail.sales.length})`],
                    ["payments", `Payments (${detail.payments.length})`],
                    ["ledger", `Ledger (${detail.ledger.length})`],
                    ["prescriptions", `Rx (${detail.prescriptions.length})`],
                  ] as const
                ).map(([key, label]) => (
                  <button
                    key={key}
                    type="button"
                    onClick={() => setDetailTab(key)}
                    className={`rounded px-2.5 py-1 text-xs font-medium ${
                      detailTab === key
                        ? "bg-accent text-white"
                        : "border border-border bg-white text-ink-secondary hover:bg-surface-subtle"
                    }`}
                  >
                    {label}
                  </button>
                ))}
              </div>
              <div className="flex items-center gap-2">
                {detail.reconciliation.reconciles ? (
                  <Badge tone="green">
                    <CheckCircle2 className="mr-1 h-3 w-3" />
                    Ledger Reconciled
                  </Badge>
                ) : (
                  <Badge tone="red">Ledger Mismatch</Badge>
                )}
                {statement && (
                  <Button size="sm" variant="secondary" onClick={handleExportStatementCsv}>
                    <Download className="h-3.5 w-3.5" />
                    Export Statement CSV
                  </Button>
                )}
              </div>
            </div>

            {detailTab === "overview" && (
              <div className="grid grid-cols-2 gap-3 text-xs sm:grid-cols-4">
                <div className="rounded border border-border p-2.5">
                  <div className="text-2xs text-ink-muted">Credit Limit</div>
                  <div className="font-mono font-semibold">
                    {formatMoneyMinor(detail.customer.creditLimitMinor, currencySymbol)}
                  </div>
                </div>
                <div className="rounded border border-border p-2.5">
                  <div className="text-2xs text-ink-muted">Outstanding Balance</div>
                  <div className="font-mono font-semibold text-amber-700">
                    {formatMoneyMinor(detail.customer.outstandingBalanceMinor, currencySymbol)}
                  </div>
                </div>
                <div className="rounded border border-border p-2.5">
                  <div className="text-2xs text-ink-muted">Available Credit</div>
                  <div className="font-mono font-semibold text-emerald-700">
                    {formatMoneyMinor(detail.customer.availableCreditMinor, currencySymbol)}
                  </div>
                </div>
                <div className="rounded border border-border p-2.5">
                  <div className="text-2xs text-ink-muted">Total Sales / Paid</div>
                  <div className="font-mono text-2xs">
                    {formatMoneyMinor(detail.customer.totalSalesMinor, currencySymbol)} /{" "}
                    {formatMoneyMinor(detail.customer.totalPaidMinor, currencySymbol)}
                  </div>
                </div>
              </div>
            )}

            {detailTab === "sales" && (
              <div className="max-h-72 overflow-auto rounded border border-border">
                <table className="w-full text-left text-2xs">
                  <thead className="bg-surface-muted font-semibold text-ink-muted">
                    <tr>
                      <th className="px-2.5 py-1.5">Invoice #</th>
                      <th className="px-2.5 py-1.5">Date</th>
                      <th className="px-2.5 py-1.5">Status</th>
                      <th className="px-2.5 py-1.5 text-right">Total</th>
                      <th className="px-2.5 py-1.5 text-right">Paid</th>
                      <th className="px-2.5 py-1.5 text-right">Due</th>
                    </tr>
                  </thead>
                  <tbody className="divide-y divide-border">
                    {detail.sales.map((s) => (
                      <tr key={s.id}>
                        <td className="px-2.5 py-1 font-mono">{s.invoiceNumber}</td>
                        <td className="px-2.5 py-1">{s.saleDate}</td>
                        <td className="px-2.5 py-1">{s.status}</td>
                        <td className="px-2.5 py-1 text-right font-mono">
                          {formatMoneyMinor(s.totalMinor, currencySymbol)}
                        </td>
                        <td className="px-2.5 py-1 text-right font-mono">
                          {formatMoneyMinor(s.paidMinor, currencySymbol)}
                        </td>
                        <td className="px-2.5 py-1 text-right font-mono font-semibold">
                          {formatMoneyMinor(s.balanceDueMinor, currencySymbol)}
                        </td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            )}

            {detailTab === "payments" && (
              <div className="max-h-72 overflow-auto rounded border border-border">
                <table className="w-full text-left text-2xs">
                  <thead className="bg-surface-muted font-semibold text-ink-muted">
                    <tr>
                      <th className="px-2.5 py-1.5">Payment #</th>
                      <th className="px-2.5 py-1.5">Date</th>
                      <th className="px-2.5 py-1.5">Method</th>
                      <th className="px-2.5 py-1.5 text-right">Amount</th>
                      <th className="px-2.5 py-1.5">Status</th>
                      <th className="px-2.5 py-1.5 text-right">Action</th>
                    </tr>
                  </thead>
                  <tbody className="divide-y divide-border">
                    {detail.payments.map((p) => (
                      <tr key={p.id}>
                        <td className="px-2.5 py-1 font-mono">{p.paymentNo}</td>
                        <td className="px-2.5 py-1">{p.paymentDate}</td>
                        <td className="px-2.5 py-1">{p.paymentMethod}</td>
                        <td className="px-2.5 py-1 text-right font-mono">
                          {formatMoneyMinor(p.amountMinor, currencySymbol)}
                        </td>
                        <td className="px-2.5 py-1">
                          <Badge tone={p.status === "POSTED" ? "green" : "red"}>
                            {p.status}
                          </Badge>
                        </td>
                        <td className="px-2.5 py-1 text-right">
                          {canReversePay && p.status === "POSTED" && (
                            <Button
                              size="sm"
                              variant="ghost"
                              onClick={() => {
                                setRevPayId(p.id);
                                setRevReason("");
                                setRevErr(null);
                              }}
                            >
                              <RotateCcw className="h-3 w-3 text-red-600" />
                              Reverse
                            </Button>
                          )}
                        </td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            )}

            {detailTab === "ledger" && (
              <div className="max-h-72 overflow-auto rounded border border-border">
                <table className="w-full text-left text-2xs">
                  <thead className="bg-surface-muted font-semibold text-ink-muted">
                    <tr>
                      <th className="px-2.5 py-1.5">Date</th>
                      <th className="px-2.5 py-1.5">Type</th>
                      <th className="px-2.5 py-1.5">Reference / Notes</th>
                      <th className="px-2.5 py-1.5 text-right">Debit</th>
                      <th className="px-2.5 py-1.5 text-right">Credit</th>
                      <th className="px-2.5 py-1.5 text-right">Balance</th>
                    </tr>
                  </thead>
                  <tbody className="divide-y divide-border">
                    {detail.ledger.map((e) => (
                      <tr key={e.id}>
                        <td className="px-2.5 py-1">{e.entryDate}</td>
                        <td className="px-2.5 py-1 font-mono">{e.entryType}</td>
                        <td className="px-2.5 py-1">
                          {e.description ?? e.notes ?? e.referenceType}
                        </td>
                        <td className="px-2.5 py-1 text-right font-mono">
                          {e.debitMinor > 0 ? formatMoneyMinor(e.debitMinor, currencySymbol) : "—"}
                        </td>
                        <td className="px-2.5 py-1 text-right font-mono">
                          {e.creditMinor > 0 ? formatMoneyMinor(e.creditMinor, currencySymbol) : "—"}
                        </td>
                        <td className="px-2.5 py-1 text-right font-mono font-semibold">
                          {formatMoneyMinor(e.balanceAfterMinor, currencySymbol)}
                        </td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            )}

            {detailTab === "prescriptions" && (
              <div className="max-h-72 overflow-auto rounded border border-border">
                <table className="w-full text-left text-2xs">
                  <thead className="bg-surface-muted font-semibold text-ink-muted">
                    <tr>
                      <th className="px-2.5 py-1.5">Rx #</th>
                      <th className="px-2.5 py-1.5">Date</th>
                      <th className="px-2.5 py-1.5">Prescriber</th>
                      <th className="px-2.5 py-1.5">Status</th>
                      <th className="px-2.5 py-1.5 text-right">Items</th>
                    </tr>
                  </thead>
                  <tbody className="divide-y divide-border">
                    {detail.prescriptions.map((rx) => (
                      <tr key={rx.id}>
                        <td className="px-2.5 py-1 font-mono">{rx.prescriptionNo}</td>
                        <td className="px-2.5 py-1">{rx.prescriptionDate}</td>
                        <td className="px-2.5 py-1">{rx.prescriberName}</td>
                        <td className="px-2.5 py-1">{rx.status}</td>
                        <td className="px-2.5 py-1 text-right font-mono">{rx.itemCount}</td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            )}
          </div>
        )}
      </Dialog>

      {/* Collect Payment Modal */}
      <Dialog
        open={payOpen}
        title={`Collect Customer Payment — ${payCustomer?.name ?? ""}`}
        subtitle={
          payCustomer
            ? `Outstanding Balance: ${formatMoneyMinor(payCustomer.outstandingBalanceMinor, currencySymbol)}`
            : undefined
        }
        onClose={() => setPayOpen(false)}
      >
        <form onSubmit={handleCollectPayment} className="space-y-3">
          {payErr && (
            <div className="rounded border border-red-200 bg-red-50 px-3 py-2 text-xs text-red-700">
              {payErr}
            </div>
          )}
          <div className="grid grid-cols-2 gap-2">
            <Select
              label="Payment Method"
              value={payMethod}
              onChange={(e) =>
                setPayMethod(
                  e.target.value as "CASH" | "CARD" | "BANK" | "CHEQUE" | "OTHER"
                )
              }
              options={[
                { value: "CASH", label: "Cash" },
                { value: "CARD", label: "Card" },
                { value: "BANK", label: "Bank Transfer" },
                { value: "CHEQUE", label: "Cheque" },
                { value: "OTHER", label: "Other" },
              ]}
            />
            <Input
              label={`Amount (${currencySymbol}) *`}
              value={payAmount}
              onChange={(e) => setPayAmount(e.target.value)}
              required
              autoFocus
            />
          </div>
          <Input
            label="Reference #"
            value={payRef}
            onChange={(e) => setPayRef(e.target.value)}
          />
          <Textarea
            label="Notes"
            rows={2}
            value={payNotes}
            onChange={(e) => setPayNotes(e.target.value)}
          />
          <div className="flex justify-end gap-2 border-t border-border pt-3">
            <Button variant="secondary" size="sm" onClick={() => setPayOpen(false)}>
              Cancel
            </Button>
            <Button type="submit" size="sm" disabled={payBusy}>
              {payBusy ? "Posting..." : "Post Payment"}
            </Button>
          </div>
        </form>
      </Dialog>

      {/* Reverse Payment Modal */}
      <Dialog
        open={Boolean(revPayId)}
        title="Reverse Customer Payment"
        onClose={() => setRevPayId(null)}
      >
        <form onSubmit={handleReversePayment} className="space-y-3">
          {revErr && (
            <div className="rounded border border-red-200 bg-red-50 px-3 py-2 text-xs text-red-700">
              {revErr}
            </div>
          )}
          <Textarea
            label="Reversal Reason *"
            rows={2}
            value={revReason}
            onChange={(e) => setRevReason(e.target.value)}
            required
          />
          <div className="flex justify-end gap-2 border-t border-border pt-3">
            <Button variant="secondary" size="sm" onClick={() => setRevPayId(null)}>
              Cancel
            </Button>
            <Button type="submit" size="sm">
              Confirm Reversal
            </Button>
          </div>
        </form>
      </Dialog>
    </div>
  );
}
