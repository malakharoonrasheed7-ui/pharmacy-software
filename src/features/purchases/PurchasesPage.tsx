import { useCallback, useEffect, useMemo, useState, type FormEvent } from "react";
import {
  CheckCircle2,
  Eye,
  PackageCheck,
  Plus,
  Receipt,
  RotateCcw,
  Trash2,
  XCircle,
} from "lucide-react";
import { Badge } from "@/components/ui/Badge";
import { Button } from "@/components/ui/Button";
import { DataTable, type ColumnDef } from "@/components/ui/DataTable";
import { Dialog } from "@/components/ui/Dialog";
import { Input } from "@/components/ui/Input";
import { Select } from "@/components/ui/Select";
import { Textarea } from "@/components/ui/Textarea";
import { useToast } from "@/components/ui/Toast";
import { cn } from "@/lib/cn";
import { formatMoneyMinor, minorToInputString, parseMoneyToMinor } from "@/lib/format";
import { IpcError, medicineApi, purchasingApi, suppliersApi } from "@/lib/ipc";
import type { PharmacyProfile, SessionUser } from "@/types/core";
import type { Medicine } from "@/types/inventory";
import type {
  GoodsReceipt,
  PurchaseInvoice,
  PurchaseOrder,
  PurchaseReturn,
  Supplier,
  SupplierPayment,
} from "@/types/purchasing";
import { GoodsReceiptDialog } from "./GoodsReceiptDialog";

type PurchaseTab = "orders" | "receipts" | "invoices" | "payments" | "returns";

function poStatusTone(
  status: PurchaseOrder["status"]
): "neutral" | "blue" | "amber" | "green" | "red" {
  switch (status) {
    case "ORDERED":
      return "blue";
    case "PARTIAL":
      return "amber";
    case "RECEIVED":
      return "green";
    case "CANCELLED":
      return "red";
    default:
      return "neutral";
  }
}

function invStatusTone(
  status: PurchaseInvoice["status"]
): "amber" | "blue" | "green" | "red" | "neutral" {
  switch (status) {
    case "PAID":
      return "green";
    case "PARTIAL":
      return "blue";
    case "OVERDUE":
      return "red";
    case "CANCELLED":
      return "neutral";
    default:
      return "amber";
  }
}

export function PurchasesPage({
  pharmacy,
  session,
}: {
  pharmacy: PharmacyProfile | null;
  session: SessionUser;
}) {
  const { notify } = useToast();
  const perms = useMemo(() => new Set(session.permissions), [session.permissions]);
  const canCreatePo = perms.has("purchase.create") || perms.has("purchase.manage");
  const canApprovePo = perms.has("purchase.approve") || perms.has("purchase.manage");
  const canReceive = perms.has("purchase.receive") || perms.has("purchase.manage");
  const canPay = perms.has("purchase.payment.create") || perms.has("purchase.manage");
  const canReversePay = perms.has("purchase.payment.reverse");
  const canReturn = perms.has("purchase.return.create") || perms.has("purchase.manage");
  const currencySymbol = pharmacy?.currencySymbol ?? "Rs.";
  const today = new Date().toISOString().slice(0, 10);

  const [tab, setTab] = useState<PurchaseTab>("orders");
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);

  const [suppliers, setSuppliers] = useState<Supplier[]>([]);
  const [medicines, setMedicines] = useState<Medicine[]>([]);
  const [orders, setOrders] = useState<PurchaseOrder[]>([]);
  const [receipts, setReceipts] = useState<GoodsReceipt[]>([]);
  const [invoices, setInvoices] = useState<PurchaseInvoice[]>([]);
  const [payments, setPayments] = useState<SupplierPayment[]>([]);
  const [returns, setReturns] = useState<PurchaseReturn[]>([]);

  // PO Modal
  const [poModalOpen, setPoModalOpen] = useState(false);
  const [editingPo, setEditingPo] = useState<PurchaseOrder | null>(null);
  const [poSupplierId, setPoSupplierId] = useState("");
  const [poOrderDate, setPoOrderDate] = useState(today);
  const [poExpectedDate, setPoExpectedDate] = useState("");
  const [poNotes, setPoNotes] = useState("");
  const [poLines, setPoLines] = useState<
    { key: string; medicineId: string; qty: string; cost: string }[]
  >([]);
  const [poErr, setPoErr] = useState<string | null>(null);
  const [viewPo, setViewPo] = useState<PurchaseOrder | null>(null);

  // GRN Modal
  const [grnOpen, setGrnOpen] = useState(false);
  const [grnInitialPo, setGrnInitialPo] = useState<PurchaseOrder | null>(null);

  // Invoice filter & detail
  const [invStatusFilter, setInvStatusFilter] = useState("ALL");

  // Payment Modal & Voucher & Reversal
  const [payOpen, setPayOpen] = useState(false);
  const [paySupplierId, setPaySupplierId] = useState("");
  const [payInvoiceId, setPayInvoiceId] = useState("");
  const [payDate, setPayDate] = useState(today);
  const [payMethod, setPayMethod] = useState("BANK");
  const [payAmount, setPayAmount] = useState("");
  const [payIsAdvance, setPayIsAdvance] = useState(false);
  const [payRef, setPayRef] = useState("");
  const [payNotes, setPayNotes] = useState("");
  const [payErr, setPayErr] = useState<string | null>(null);
  const [voucherPay, setVoucherPay] = useState<SupplierPayment | null>(null);
  const [reversePayTarget, setReversePayTarget] = useState<SupplierPayment | null>(null);
  const [reverseReason, setReverseReason] = useState("");
  const [reverseErr, setReverseErr] = useState<string | null>(null);

  // Return Modal
  const [retOpen, setRetOpen] = useState(false);
  const [retSupplierId, setRetSupplierId] = useState("");
  const [retGrnId, setRetGrnId] = useState("");
  const [retGrnItemId, setRetGrnItemId] = useState("");
  const [retQty, setRetQty] = useState("1");
  const [retReasonCode, setRetReasonCode] = useState("DAMAGED");
  const [retReason, setRetReason] = useState("");
  const [retCreditRef, setRetCreditRef] = useState("");
  const [retErr, setRetErr] = useState<string | null>(null);

  const fetchSnapshot = useCallback(
    () =>
      Promise.all([
        suppliersApi.list(),
        medicineApi.list({ isActive: true }),
        purchasingApi.listPurchaseOrders(),
        purchasingApi.listGoodsReceipts(),
        purchasingApi.listPurchaseInvoices(),
        purchasingApi.listSupplierPayments(),
        purchasingApi.listPurchaseReturns(),
      ]),
    []
  );

  const loadAll = useCallback(async () => {
    setError(null);
    setLoading(true);
    try {
      const [supps, meds, pos, grns, invs, pays, rets] = await fetchSnapshot();
      setSuppliers(supps);
      setMedicines(meds);
      setOrders(pos);
      setReceipts(grns);
      setInvoices(invs);
      setPayments(pays);
      setReturns(rets);
    } catch (err) {
      setError(err instanceof IpcError ? err.message : "Failed to load purchasing records.");
    } finally {
      setLoading(false);
    }
  }, [fetchSnapshot]);

  useEffect(() => {
    let cancelled = false;
    void fetchSnapshot()
      .then(([supps, meds, pos, grns, invs, pays, rets]) => {
        if (cancelled) return;
        setSuppliers(supps);
        setMedicines(meds);
        setOrders(pos);
        setReceipts(grns);
        setInvoices(invs);
        setPayments(pays);
        setReturns(rets);
        setError(null);
        setLoading(false);
      })
      .catch((err: unknown) => {
        if (cancelled) return;
        setError(err instanceof IpcError ? err.message : "Failed to load purchasing records.");
        setLoading(false);
      });
    return () => {
      cancelled = true;
    };
  }, [fetchSnapshot]);

  const openCreatePo = () => {
    const firstMed = medicines[0];
    setEditingPo(null);
    setPoSupplierId(suppliers.find((s) => s.isActive)?.id ?? "");
    setPoOrderDate(today);
    setPoExpectedDate("");
    setPoNotes("");
    setPoLines([
      {
        key: "po-0",
        medicineId: firstMed?.id ?? "",
        qty: "10",
        cost: firstMed ? minorToInputString(firstMed.defaultPurchasePriceMinor) : "0.00",
      },
    ]);
    setPoErr(null);
    setPoModalOpen(true);
  };

  const openEditDraftPo = (po: PurchaseOrder) => {
    setEditingPo(po);
    setPoSupplierId(po.supplierId);
    setPoOrderDate(po.orderDate);
    setPoExpectedDate(po.expectedDate ?? "");
    setPoNotes(po.notes ?? "");
    setPoLines(
      po.items.map((item, idx) => ({
        key: `edit-${idx}`,
        medicineId: item.medicineId,
        qty: String(item.orderedQty),
        cost: minorToInputString(item.unitCostMinor),
      }))
    );
    setPoErr(null);
    setPoModalOpen(true);
  };

  const handleSavePo = async (e: FormEvent) => {
    e.preventDefault();
    setPoErr(null);
    if (!poSupplierId) {
      setPoErr("Select a supplier.");
      return;
    }
    const items = [];
    for (const l of poLines) {
      const qty = Number.parseInt(l.qty, 10);
      const costMinor = parseMoneyToMinor(l.cost);
      if (!l.medicineId || !Number.isFinite(qty) || qty <= 0 || costMinor === null) {
        setPoErr("Each line needs a medicine, positive quantity, and valid decimal cost.");
        return;
      }
      items.push({
        medicineId: l.medicineId,
        orderedQty: qty,
        unitCostMinor: costMinor,
      });
    }
    try {
      await purchasingApi.upsertPurchaseOrder({
        id: editingPo?.id,
        supplierId: poSupplierId,
        orderDate: poOrderDate,
        expectedDate: poExpectedDate || undefined,
        notes: poNotes || undefined,
        items,
      });
      notify({
        tone: "success",
        title: editingPo ? "Draft PO updated" : "Draft PO created",
      });
      setPoModalOpen(false);
      await loadAll();
    } catch (err) {
      setPoErr(err instanceof IpcError ? err.message : "Failed to save purchase order.");
    }
  };

  const handleSubmitPo = async (po: PurchaseOrder) => {
    try {
      await purchasingApi.submitPurchaseOrder(po.id);
      notify({ tone: "success", title: "Purchase Order Submitted", message: po.poNumber });
      await loadAll();
    } catch (err) {
      notify({
        tone: "error",
        title: "Submit failed",
        message: err instanceof IpcError ? err.message : "Operation failed.",
      });
    }
  };

  const handleCancelPo = async (po: PurchaseOrder) => {
    try {
      await purchasingApi.cancelPurchaseOrder(po.id);
      notify({ tone: "info", title: "Purchase Order Cancelled", message: po.poNumber });
      await loadAll();
    } catch (err) {
      notify({
        tone: "error",
        title: "Cancel failed",
        message: err instanceof IpcError ? err.message : "Operation failed.",
      });
    }
  };

  const openPaymentModal = (invoice?: PurchaseInvoice) => {
    setPaySupplierId(invoice?.supplierId ?? suppliers.find((s) => s.isActive)?.id ?? "");
    setPayInvoiceId(invoice?.id ?? "");
    setPayDate(today);
    setPayMethod("BANK");
    setPayAmount(invoice ? minorToInputString(invoice.balanceDueMinor) : "");
    setPayIsAdvance(!invoice);
    setPayRef("");
    setPayNotes("");
    setPayErr(null);
    setPayOpen(true);
  };

  const handleRecordPayment = async (e: FormEvent) => {
    e.preventDefault();
    setPayErr(null);
    const amountMinor = parseMoneyToMinor(payAmount);
    if (!paySupplierId || amountMinor === null || amountMinor <= 0) {
      setPayErr("Select a supplier and enter a positive payment amount.");
      return;
    }
    try {
      const payment = await purchasingApi.recordSupplierPayment({
        idempotencyKey: `spay-${Date.now()}-${Math.random().toString(36).slice(2, 8)}`,
        supplierId: paySupplierId,
        purchaseInvoiceId: payInvoiceId || undefined,
        paymentDate: payDate,
        paymentMethod: payMethod,
        amountMinor,
        isAdvance: payIsAdvance && !payInvoiceId,
        referenceNo: payRef || undefined,
        notes: payNotes || undefined,
      });
      notify({
        tone: "success",
        title: "Payment Recorded",
        message: `${payment.paymentNo} (${formatMoneyMinor(payment.amountMinor, currencySymbol)})`,
      });
      setPayOpen(false);
      await loadAll();
    } catch (err) {
      setPayErr(err instanceof IpcError ? err.message : "Failed to record payment.");
    }
  };

  const handleReversePayment = async (e: FormEvent) => {
    e.preventDefault();
    if (!reversePayTarget) return;
    if (reverseReason.trim().length < 3) {
      setReverseErr("Reversal reason (at least 3 characters) is required.");
      return;
    }
    try {
      await purchasingApi.reverseSupplierPayment(reversePayTarget.id, reverseReason.trim());
      notify({ tone: "info", title: "Payment Reversed", message: reversePayTarget.paymentNo });
      setReversePayTarget(null);
      await loadAll();
    } catch (err) {
      setReverseErr(err instanceof IpcError ? err.message : "Reversal failed.");
    }
  };

  const openReturnModal = () => {
    const firstGrn = receipts[0];
    setRetSupplierId(firstGrn?.supplierId ?? "");
    setRetGrnId(firstGrn?.id ?? "");
    setRetGrnItemId(firstGrn?.items[0]?.id ?? "");
    setRetQty("1");
    setRetReasonCode("DAMAGED");
    setRetReason("");
    setRetCreditRef("");
    setRetErr(null);
    setRetOpen(true);
  };

  const handleCreateReturn = async (e: FormEvent) => {
    e.preventDefault();
    setRetErr(null);
    const qty = Number.parseInt(retQty, 10);
    if (!retSupplierId || !retGrnId || !retGrnItemId) {
      setRetErr("Select supplier, original goods receipt, and batch item.");
      return;
    }
    if (!Number.isFinite(qty) || qty <= 0) {
      setRetErr("Return quantity must be positive.");
      return;
    }
    if (retReason.trim().length < 3) {
      setRetErr("Return reason (at least 3 characters) is required.");
      return;
    }
    try {
      const ret = await purchasingApi.createPurchaseReturn({
        idempotencyKey: `pret-${Date.now()}-${Math.random().toString(36).slice(2, 8)}`,
        supplierId: retSupplierId,
        grnId: retGrnId,
        returnDate: today,
        reasonCode: retReasonCode,
        reason: retReason.trim(),
        supplierCreditRef: retCreditRef || undefined,
        items: [{ goodsReceiptItemId: retGrnItemId, quantity: qty }],
      });
      notify({
        tone: "success",
        title: "Purchase Return Posted",
        message: `${ret.returnNumber} (${formatMoneyMinor(ret.totalMinor, currencySymbol)})`,
      });
      setRetOpen(false);
      await loadAll();
    } catch (err) {
      setRetErr(err instanceof IpcError ? err.message : "Purchase return failed.");
    }
  };

  const poCols: ColumnDef<PurchaseOrder>[] = [
    {
      key: "po",
      header: "PO #",
      sortValue: (p) => p.poNumber,
      render: (p) => <span className="font-mono font-medium">{p.poNumber}</span>,
    },
    {
      key: "supplier",
      header: "Supplier",
      sortValue: (p) => p.supplierName,
      render: (p) => p.supplierName,
    },
    {
      key: "date",
      header: "Order Date",
      sortValue: (p) => p.orderDate,
      render: (p) => <span className="font-mono text-2xs">{p.orderDate}</span>,
    },
    {
      key: "status",
      header: "Status",
      render: (p) => <Badge tone={poStatusTone(p.status)}>{p.status}</Badge>,
    },
    {
      key: "total",
      header: "Total",
      align: "right",
      sortValue: (p) => p.totalMinor,
      render: (p) => formatMoneyMinor(p.totalMinor, currencySymbol),
    },
    {
      key: "actions",
      header: "Actions",
      align: "right",
      render: (p) => (
        <div className="inline-flex items-center gap-1">
          <Button variant="ghost" size="sm" onClick={() => setViewPo(p)} title="View PO">
            <Eye className="h-3.5 w-3.5" />
          </Button>
          {p.status === "DRAFT" && canCreatePo && (
            <Button variant="ghost" size="sm" onClick={() => openEditDraftPo(p)}>
              Edit
            </Button>
          )}
          {p.status === "DRAFT" && canApprovePo && (
            <Button variant="secondary" size="sm" onClick={() => void handleSubmitPo(p)}>
              <CheckCircle2 className="h-3 w-3" />
              Order
            </Button>
          )}
          {(p.status === "ORDERED" || p.status === "PARTIAL") && canReceive && (
            <Button
              size="sm"
              onClick={() => {
                setGrnInitialPo(p);
                setGrnOpen(true);
              }}
            >
              <PackageCheck className="h-3 w-3" />
              Receive
            </Button>
          )}
          {(p.status === "DRAFT" || p.status === "ORDERED") && canCreatePo && (
            <Button
              variant="ghost"
              size="sm"
              onClick={() => void handleCancelPo(p)}
              title="Cancel PO"
            >
              <XCircle className="h-3.5 w-3.5 text-red-600" />
            </Button>
          )}
        </div>
      ),
    },
  ];

  const filteredInvoices = useMemo(
    () =>
      invoices.filter(
        (i) => invStatusFilter === "ALL" || i.status === invStatusFilter
      ),
    [invoices, invStatusFilter]
  );

  const selectedGrnForReturn = receipts.find((g) => g.id === retGrnId);
  const selectedGrnItemForReturn = selectedGrnForReturn?.items.find(
    (i) => i.id === retGrnItemId
  );

  const tabs: { id: PurchaseTab; label: string }[] = [
    { id: "orders", label: `Purchase Orders (${orders.length})` },
    { id: "receipts", label: `Goods Receipts (${receipts.length})` },
    { id: "invoices", label: `Purchase Invoices (${invoices.length})` },
    { id: "payments", label: `Supplier Payments (${payments.length})` },
    { id: "returns", label: `Purchase Returns (${returns.length})` },
  ];

  return (
    <div className="space-y-3">
      <div className="flex flex-wrap items-center justify-between gap-2 border-b border-border pb-2">
        <div className="flex flex-wrap items-center gap-1">
          {tabs.map((t) => (
            <button
              key={t.id}
              type="button"
              onClick={() => setTab(t.id)}
              className={cn(
                "rounded px-2.5 py-1 text-xs font-medium transition-colors",
                tab === t.id
                  ? "bg-accent text-white"
                  : "border border-border bg-white text-ink-secondary hover:bg-surface-subtle hover:text-ink"
              )}
            >
              {t.label}
            </button>
          ))}
        </div>

        <div className="flex items-center gap-1.5">
          {tab === "orders" && canCreatePo && (
            <Button
              size="sm"
              onClick={() => {
                if (suppliers.length === 0) {
                  notify({
                    tone: "error",
                    title: "Supplier Required",
                    message: "Please add at least one supplier in the Suppliers tab first.",
                  });
                  return;
                }
                if (medicines.length === 0) {
                  notify({
                    tone: "error",
                    title: "Medicine Required",
                    message: "Please add at least one medicine in Medicines or Inventory → Quick Stock-In first.",
                  });
                  return;
                }
                openCreatePo();
              }}
            >
              <Plus className="h-3.5 w-3.5" />
              New Purchase Order
            </Button>
          )}
          {tab === "receipts" && canReceive && (
            <Button
              size="sm"
              onClick={() => {
                if (suppliers.length === 0) {
                  notify({
                    tone: "error",
                    title: "Supplier Required",
                    message: "Please add at least one supplier in the Suppliers tab first.",
                  });
                  return;
                }
                if (medicines.length === 0) {
                  notify({
                    tone: "error",
                    title: "Medicine Required",
                    message: "Please add at least one medicine in Medicines or Inventory → Quick Stock-In first.",
                  });
                  return;
                }
                setGrnInitialPo(null);
                setGrnOpen(true);
              }}
            >
              <PackageCheck className="h-3.5 w-3.5" />
              Receive Goods (GRN)
            </Button>
          )}
          {tab === "payments" && canPay && (
            <Button
              size="sm"
              onClick={() => {
                if (suppliers.length === 0) {
                  notify({
                    tone: "error",
                    title: "Supplier Required",
                    message: "Please add at least one supplier in the Suppliers tab first.",
                  });
                  return;
                }
                openPaymentModal();
              }}
            >
              <Plus className="h-3.5 w-3.5" />
              Record Payment
            </Button>
          )}
          {tab === "returns" && canReturn && (
            <Button
              size="sm"
              onClick={() => {
                if (receipts.length === 0) {
                  notify({
                    tone: "error",
                    title: "No Receipts Found",
                    message: "Record a Goods Receipt (GRN) before creating a Purchase Return.",
                  });
                  return;
                }
                openReturnModal();
              }}
            >
              <Plus className="h-3.5 w-3.5" />
              New Purchase Return
            </Button>
          )}
        </div>
      </div>

      {tab === "orders" && (
        <DataTable
          rows={orders}
          columns={poCols}
          rowKey={(p) => p.id}
          loading={loading}
          error={error}
          emptyMessage="No purchase orders yet. Create a PO or receive goods directly via Goods Receipts."
          pageSize={12}
        />
      )}

      {tab === "receipts" && (
        <DataTable
          rows={receipts}
          rowKey={(g) => g.id}
          loading={loading}
          error={error}
          emptyMessage="No goods receipts posted yet."
          columns={[
            {
              key: "grn",
              header: "GRN #",
              render: (g) => <span className="font-mono font-medium">{g.grnNumber}</span>,
            },
            { key: "supp", header: "Supplier", render: (g) => g.supplierName },
            {
              key: "ref",
              header: "PO / Sup Inv",
              render: (g) => (
                <span className="font-mono text-2xs">
                  {g.poNumber ?? "Direct"} • {g.supplierInvoiceNo ?? "—"}
                </span>
              ),
            },
            {
              key: "date",
              header: "Received",
              render: (g) => <span className="font-mono text-2xs">{g.receivedDate}</span>,
            },
            {
              key: "inv",
              header: "Invoice",
              render: (g) =>
                g.invoiceNumber ? (
                  <Badge tone="blue">{g.invoiceNumber}</Badge>
                ) : (
                  <Button
                    variant="secondary"
                    size="sm"
                    onClick={() =>
                      void purchasingApi.createInvoiceFromGrn(g.id).then(loadAll)
                    }
                  >
                    Create Invoice
                  </Button>
                ),
            },
            {
              key: "total",
              header: "Total",
              align: "right",
              render: (g) => formatMoneyMinor(g.totalMinor, currencySymbol),
            },
          ]}
          pageSize={12}
        />
      )}

      {tab === "invoices" && (
        <DataTable
          rows={filteredInvoices}
          rowKey={(i) => i.id}
          loading={loading}
          error={error}
          emptyMessage="No purchase invoices found."
          toolbarRight={
            <select
              value={invStatusFilter}
              onChange={(e) => setInvStatusFilter(e.target.value)}
              className="h-7 rounded border border-border bg-white px-2 text-xs text-ink"
            >
              <option value="ALL">All Statuses</option>
              <option value="UNPAID">UNPAID</option>
              <option value="PARTIAL">PARTIAL</option>
              <option value="PAID">PAID</option>
              <option value="OVERDUE">OVERDUE</option>
            </select>
          }
          columns={[
            {
              key: "inv",
              header: "Invoice #",
              render: (i) => (
                <div>
                  <div className="font-mono font-medium">{i.invoiceNumber}</div>
                  <div className="text-2xs text-ink-muted">{i.supplierInvoiceNo ?? "—"}</div>
                </div>
              ),
            },
            { key: "supp", header: "Supplier", render: (i) => i.supplierName },
            {
              key: "dates",
              header: "Date / Due",
              render: (i) => (
                <div className="font-mono text-2xs">
                  <div>{i.invoiceDate}</div>
                  <div className="text-ink-muted">Due: {i.dueDate ?? "—"}</div>
                </div>
              ),
            },
            {
              key: "status",
              header: "Status",
              render: (i) => <Badge tone={invStatusTone(i.status)}>{i.status}</Badge>,
            },
            {
              key: "total",
              header: "Total",
              align: "right",
              render: (i) => formatMoneyMinor(i.totalMinor, currencySymbol),
            },
            {
              key: "due",
              header: "Balance Due",
              align: "right",
              render: (i) => formatMoneyMinor(i.balanceDueMinor, currencySymbol),
            },
            {
              key: "actions",
              header: "Actions",
              align: "right",
              render: (i) =>
                canPay && i.balanceDueMinor > 0 && i.status !== "CANCELLED" ? (
                  <Button size="sm" onClick={() => openPaymentModal(i)}>
                    Pay
                  </Button>
                ) : null,
            },
          ]}
          pageSize={12}
        />
      )}

      {tab === "payments" && (
        <DataTable
          rows={payments}
          rowKey={(p) => p.id}
          loading={loading}
          error={error}
          emptyMessage="No supplier payments recorded yet."
          columns={[
            {
              key: "no",
              header: "Payment #",
              render: (p) => <span className="font-mono font-medium">{p.paymentNo}</span>,
            },
            { key: "supp", header: "Supplier", render: (p) => p.supplierName },
            {
              key: "inv",
              header: "Invoice / Type",
              render: (p) =>
                p.isAdvance ? (
                  <Badge tone="blue">Advance</Badge>
                ) : (
                  <span className="font-mono text-2xs">{p.invoiceNumber ?? "Account"}</span>
                ),
            },
            {
              key: "method",
              header: "Method / Date",
              render: (p) => (
                <span className="text-2xs">
                  {p.paymentMethod} • {p.paymentDate}
                </span>
              ),
            },
            {
              key: "status",
              header: "Status",
              render: (p) => (
                <Badge tone={p.status === "POSTED" ? "green" : "red"}>{p.status}</Badge>
              ),
            },
            {
              key: "amt",
              header: "Amount",
              align: "right",
              render: (p) => formatMoneyMinor(p.amountMinor, currencySymbol),
            },
            {
              key: "actions",
              header: "Actions",
              align: "right",
              render: (p) => (
                <div className="inline-flex items-center gap-1">
                  <Button
                    variant="ghost"
                    size="sm"
                    onClick={() => setVoucherPay(p)}
                    title="View Payment Voucher"
                  >
                    <Receipt className="h-3.5 w-3.5" />
                  </Button>
                  {canReversePay && p.status === "POSTED" && (
                    <Button
                      variant="ghost"
                      size="sm"
                      onClick={() => {
                        setReversePayTarget(p);
                        setReverseReason("");
                        setReverseErr(null);
                      }}
                      title="Reverse Payment"
                    >
                      <RotateCcw className="h-3.5 w-3.5 text-red-600" />
                    </Button>
                  )}
                </div>
              ),
            },
          ]}
          pageSize={12}
        />
      )}

      {tab === "returns" && (
        <DataTable
          rows={returns}
          rowKey={(r) => r.id}
          loading={loading}
          error={error}
          emptyMessage="No purchase returns recorded yet."
          columns={[
            {
              key: "no",
              header: "Return #",
              render: (r) => <span className="font-mono font-medium">{r.returnNumber}</span>,
            },
            { key: "supp", header: "Supplier", render: (r) => r.supplierName },
            {
              key: "grn",
              header: "GRN #",
              render: (r) => <span className="font-mono text-2xs">{r.grnNumber ?? "—"}</span>,
            },
            {
              key: "reason",
              header: "Reason",
              render: (r) => (
                <div className="text-2xs">
                  <div className="font-medium">{r.reasonCode}</div>
                  <div className="text-ink-muted">{r.reason}</div>
                </div>
              ),
            },
            {
              key: "total",
              header: "Credit Total",
              align: "right",
              render: (r) => formatMoneyMinor(r.totalMinor, currencySymbol),
            },
          ]}
          pageSize={12}
        />
      )}

      {/* Create / Edit Draft PO Modal */}
      <Dialog
        open={poModalOpen}
        title={editingPo ? `Edit Draft PO ${editingPo.poNumber}` : "New Purchase Order"}
        onClose={() => setPoModalOpen(false)}
        widthClass="max-w-2xl"
      >
        <form onSubmit={handleSavePo} className="space-y-3">
          {poErr && (
            <div className="rounded border border-red-200 bg-red-50 px-3 py-1.5 text-xs text-red-700">
              {poErr}
            </div>
          )}
          <div className="grid grid-cols-1 gap-2.5 sm:grid-cols-3">
            <Select
              label="Supplier *"
              value={poSupplierId}
              onChange={(e) => setPoSupplierId(e.target.value)}
              options={[
                { value: "", label: "— Select Supplier —" },
                ...suppliers.filter((s) => s.isActive).map((s) => ({ value: s.id, label: s.name })),
              ]}
            />
            <Input
              label="Order Date *"
              type="date"
              value={poOrderDate}
              onChange={(e) => setPoOrderDate(e.target.value)}
              required
            />
            <Input
              label="Expected Date"
              type="date"
              value={poExpectedDate}
              onChange={(e) => setPoExpectedDate(e.target.value)}
            />
          </div>

          <div className="space-y-2 rounded border border-border bg-surface-muted p-2.5">
            <div className="flex items-center justify-between">
              <span className="text-xs font-semibold">Order Items</span>
              <Button
                type="button"
                variant="secondary"
                size="sm"
                onClick={() => {
                  const first = medicines[0];
                  setPoLines((prev) => [
                    ...prev,
                    {
                      key: `po-${Date.now()}-${prev.length}`,
                      medicineId: first?.id ?? "",
                      qty: "10",
                      cost: first ? minorToInputString(first.defaultPurchasePriceMinor) : "0.00",
                    },
                  ]);
                }}
              >
                <Plus className="h-3 w-3" />
                Add Item
              </Button>
            </div>
            {poLines.map((l, idx) => (
              <div key={l.key} className="grid grid-cols-12 gap-2 rounded bg-white p-2 border border-border">
                <div className="col-span-6">
                  <Select
                    label="Medicine"
                    value={l.medicineId}
                    onChange={(e) => {
                      const medId = e.target.value;
                      const m = medicines.find((x) => x.id === medId);
                      setPoLines((prev) =>
                        prev.map((r, i) =>
                          i === idx
                            ? {
                                ...r,
                                medicineId: medId,
                                cost: m ? minorToInputString(m.defaultPurchasePriceMinor) : r.cost,
                              }
                            : r
                        )
                      );
                    }}
                    options={medicines.map((m) => ({
                      value: m.id,
                      label: `${m.name}${m.strength ? ` (${m.strength})` : ""}`,
                    }))}
                  />
                </div>
                <div className="col-span-2">
                  <Input
                    label="Qty"
                    type="number"
                    min={1}
                    value={l.qty}
                    onChange={(e) =>
                      setPoLines((prev) =>
                        prev.map((r, i) => (i === idx ? { ...r, qty: e.target.value } : r))
                      )
                    }
                  />
                </div>
                <div className="col-span-3">
                  <Input
                    label={`Unit Cost (${currencySymbol})`}
                    value={l.cost}
                    onChange={(e) =>
                      setPoLines((prev) =>
                        prev.map((r, i) => (i === idx ? { ...r, cost: e.target.value } : r))
                      )
                    }
                  />
                </div>
                <div className="col-span-1 flex items-end justify-end">
                  {poLines.length > 1 && (
                    <Button
                      type="button"
                      variant="ghost"
                      size="sm"
                      onClick={() => setPoLines((prev) => prev.filter((_, i) => i !== idx))}
                    >
                      <Trash2 className="h-3.5 w-3.5 text-red-600" />
                    </Button>
                  )}
                </div>
              </div>
            ))}
          </div>

          <Textarea
            label="Notes"
            value={poNotes}
            onChange={(e) => setPoNotes(e.target.value)}
            rows={2}
          />
          <div className="flex justify-end gap-2 border-t border-border pt-3">
            <Button variant="secondary" size="sm" onClick={() => setPoModalOpen(false)}>
              Cancel
            </Button>
            <Button type="submit" size="sm">
              Save Draft PO
            </Button>
          </div>
        </form>
      </Dialog>

      {/* View PO & Partial Receiving History */}
      <Dialog
        open={Boolean(viewPo)}
        title={viewPo ? `Purchase Order ${viewPo.poNumber}` : ""}
        subtitle={viewPo ? `${viewPo.supplierName} • Status: ${viewPo.status}` : undefined}
        onClose={() => setViewPo(null)}
        widthClass="max-w-2xl"
      >
        {viewPo && (
          <div className="space-y-3 text-xs">
            <div className="overflow-auto rounded border border-border">
              <table className="w-full border-collapse text-left text-2xs">
                <thead className="bg-surface-muted font-semibold text-ink-muted">
                  <tr className="border-b border-border">
                    <th className="px-2 py-1.5">Medicine</th>
                    <th className="px-2 py-1.5 text-right">Ordered</th>
                    <th className="px-2 py-1.5 text-right">Received</th>
                    <th className="px-2 py-1.5 text-right">Remaining</th>
                    <th className="px-2 py-1.5 text-right">Unit Cost</th>
                    <th className="px-2 py-1.5 text-right">Line Total</th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-border">
                  {viewPo.items.map((it) => (
                    <tr key={it.id}>
                      <td className="px-2 py-1 font-medium">{it.medicineName}</td>
                      <td className="px-2 py-1 text-right font-mono">{it.orderedQty}</td>
                      <td className="px-2 py-1 text-right font-mono">{it.receivedQty}</td>
                      <td className="px-2 py-1 text-right font-mono">{it.remainingQty}</td>
                      <td className="px-2 py-1 text-right font-mono">
                        {formatMoneyMinor(it.unitCostMinor, currencySymbol)}
                      </td>
                      <td className="px-2 py-1 text-right font-mono">
                        {formatMoneyMinor(it.lineTotalMinor, currencySymbol)}
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
            <div className="text-right font-mono text-xs font-semibold">
              Total: {formatMoneyMinor(viewPo.totalMinor, currencySymbol)}
            </div>
          </div>
        )}
      </Dialog>

      {/* Goods Receiving Modal */}
      {grnOpen && (
        <GoodsReceiptDialog
          open={grnOpen}
          currencySymbol={currencySymbol}
          suppliers={suppliers}
          medicines={medicines}
          orders={orders}
          initialPo={grnInitialPo}
          onClose={() => setGrnOpen(false)}
          onReceived={loadAll}
        />
      )}

      {/* Record Supplier Payment Modal */}
      <Dialog
        open={payOpen}
        title="Record Supplier Payment"
        onClose={() => setPayOpen(false)}
      >
        <form onSubmit={handleRecordPayment} className="space-y-3">
          {payErr && (
            <div className="rounded border border-red-200 bg-red-50 px-3 py-1.5 text-xs text-red-700">
              {payErr}
            </div>
          )}
          <Select
            label="Supplier *"
            value={paySupplierId}
            onChange={(e) => {
              setPaySupplierId(e.target.value);
              setPayInvoiceId("");
            }}
            options={[
              { value: "", label: "— Select Supplier —" },
              ...suppliers.map((s) => ({ value: s.id, label: s.name })),
            ]}
          />
          <Select
            label="Purchase Invoice (Leave blank for Advance / Account Payment)"
            value={payInvoiceId}
            onChange={(e) => {
              const id = e.target.value;
              setPayInvoiceId(id);
              const inv = invoices.find((x) => x.id === id);
              if (inv) {
                setPayAmount(minorToInputString(inv.balanceDueMinor));
                setPayIsAdvance(false);
              }
            }}
            options={[
              { value: "", label: "Unallocated Advance / Account Payment" },
              ...invoices
                .filter((i) => i.supplierId === paySupplierId && i.balanceDueMinor > 0)
                .map((i) => ({
                  value: i.id,
                  label: `${i.invoiceNumber} (Due ${formatMoneyMinor(i.balanceDueMinor, currencySymbol)})`,
                })),
            ]}
          />
          <div className="grid grid-cols-2 gap-2.5">
            <Input
              label={`Amount (${currencySymbol}) *`}
              value={payAmount}
              onChange={(e) => setPayAmount(e.target.value)}
              required
            />
            <Select
              label="Method *"
              value={payMethod}
              onChange={(e) => setPayMethod(e.target.value)}
              options={[
                { value: "BANK", label: "Bank Transfer" },
                { value: "CASH", label: "Cash" },
                { value: "CARD", label: "Card" },
                { value: "CHEQUE", label: "Cheque" },
                { value: "OTHER", label: "Other" },
              ]}
            />
            <Input
              label="Payment Date *"
              type="date"
              value={payDate}
              onChange={(e) => setPayDate(e.target.value)}
              required
            />
            <Input
              label="Reference / Cheque #"
              value={payRef}
              onChange={(e) => setPayRef(e.target.value)}
            />
          </div>
          {!payInvoiceId && (
            <label className="flex items-center gap-2 text-xs text-ink-secondary">
              <input
                type="checkbox"
                checked={payIsAdvance}
                onChange={(e) => setPayIsAdvance(e.target.checked)}
              />
              Mark as Supplier Advance Payment
            </label>
          )}
          <Textarea
            label="Notes"
            value={payNotes}
            onChange={(e) => setPayNotes(e.target.value)}
            rows={2}
          />
          <div className="flex justify-end gap-2 border-t border-border pt-3">
            <Button variant="secondary" size="sm" onClick={() => setPayOpen(false)}>
              Cancel
            </Button>
            <Button type="submit" size="sm">
              Post Payment
            </Button>
          </div>
        </form>
      </Dialog>

      {/* Payment Voucher Dialog */}
      <Dialog
        open={Boolean(voucherPay)}
        title={voucherPay ? `Payment Voucher — ${voucherPay.paymentNo}` : ""}
        onClose={() => setVoucherPay(null)}
      >
        {voucherPay && (
          <div className="space-y-2 text-xs">
            <div className="rounded border border-border bg-surface-muted p-3 space-y-1">
              <div><strong>Pharmacy:</strong> {pharmacy?.name ?? "PharmaDesk"}</div>
              <div><strong>Supplier:</strong> {voucherPay.supplierName}</div>
              <div><strong>Date:</strong> {voucherPay.paymentDate}</div>
              <div><strong>Method:</strong> {voucherPay.paymentMethod}</div>
              <div><strong>Reference:</strong> {voucherPay.referenceNo ?? "—"}</div>
              <div>
                <strong>Allocation:</strong>{" "}
                {voucherPay.isAdvance
                  ? "Advance Payment"
                  : voucherPay.invoiceNumber ?? "Account"}
              </div>
              <div className="pt-1 text-sm font-semibold">
                Amount Paid: {formatMoneyMinor(voucherPay.amountMinor, currencySymbol)}
              </div>
              <div><strong>Status:</strong> {voucherPay.status}</div>
            </div>
            <div className="flex justify-end">
              <Button size="sm" variant="secondary" onClick={() => window.print()}>
                Print Voucher
              </Button>
            </div>
          </div>
        )}
      </Dialog>

      {/* Reverse Payment Dialog */}
      <Dialog
        open={Boolean(reversePayTarget)}
        title={`Reverse Payment ${reversePayTarget?.paymentNo ?? ""}`}
        subtitle="Posts an immutable reversal to Supplier Ledger & restores Invoice balance"
        onClose={() => setReversePayTarget(null)}
      >
        <form onSubmit={handleReversePayment} className="space-y-3">
          {reverseErr && (
            <div className="rounded border border-red-200 bg-red-50 px-3 py-1.5 text-xs text-red-700">
              {reverseErr}
            </div>
          )}
          <Textarea
            label="Mandatory Reversal Reason *"
            value={reverseReason}
            onChange={(e) => setReverseReason(e.target.value)}
            rows={2}
            required
          />
          <div className="flex justify-end gap-2 border-t border-border pt-3">
            <Button variant="secondary" size="sm" onClick={() => setReversePayTarget(null)}>
              Cancel
            </Button>
            <Button type="submit" size="sm" variant="danger">
              Confirm Reversal
            </Button>
          </div>
        </form>
      </Dialog>

      {/* Purchase Return Modal */}
      <Dialog
        open={retOpen}
        title="Create Purchase Return"
        subtitle="Deducts eligible batch inventory and credits Supplier Ledger atomically"
        onClose={() => setRetOpen(false)}
      >
        <form onSubmit={handleCreateReturn} className="space-y-3">
          {retErr && (
            <div className="rounded border border-red-200 bg-red-50 px-3 py-1.5 text-xs text-red-700">
              {retErr}
            </div>
          )}
          <Select
            label="Supplier *"
            value={retSupplierId}
            onChange={(e) => {
              const sid = e.target.value;
              setRetSupplierId(sid);
              const firstGrn = receipts.find((g) => g.supplierId === sid);
              setRetGrnId(firstGrn?.id ?? "");
              setRetGrnItemId(firstGrn?.items[0]?.id ?? "");
            }}
            options={[
              { value: "", label: "— Select Supplier —" },
              ...suppliers.map((s) => ({ value: s.id, label: s.name })),
            ]}
          />
          <Select
            label="Original Goods Receipt *"
            value={retGrnId}
            onChange={(e) => {
              const gid = e.target.value;
              setRetGrnId(gid);
              const g = receipts.find((x) => x.id === gid);
              setRetGrnItemId(g?.items[0]?.id ?? "");
            }}
            options={[
              { value: "", label: "— Select GRN —" },
              ...receipts
                .filter((g) => !retSupplierId || g.supplierId === retSupplierId)
                .map((g) => ({
                  value: g.id,
                  label: `${g.grnNumber} (${g.receivedDate})`,
                })),
            ]}
          />
          <Select
            label="Received Batch Item *"
            value={retGrnItemId}
            onChange={(e) => setRetGrnItemId(e.target.value)}
            options={[
              { value: "", label: "— Select Batch Item —" },
              ...(selectedGrnForReturn?.items ?? []).map((it) => ({
                value: it.id,
                label: `${it.medicineName} • Batch ${it.batchNumber} (Returnable: ${it.returnableQty}, Avail: ${it.batchAvailableQty})`,
              })),
            ]}
          />
          {selectedGrnItemForReturn && (
            <div className="rounded border border-border bg-surface-muted px-2.5 py-1.5 text-2xs text-ink-secondary">
              Received: {selectedGrnItemForReturn.quantityReceived} • Batch Available:{" "}
              {selectedGrnItemForReturn.batchAvailableQty} • Eligible to Return:{" "}
              <strong>{selectedGrnItemForReturn.returnableQty}</strong>
            </div>
          )}
          <div className="grid grid-cols-2 gap-2.5">
            <Input
              label="Return Quantity *"
              type="number"
              min={1}
              value={retQty}
              onChange={(e) => setRetQty(e.target.value)}
              required
            />
            <Select
              label="Return Reason *"
              value={retReasonCode}
              onChange={(e) => setRetReasonCode(e.target.value)}
              options={[
                { value: "DAMAGED", label: "Damaged Goods" },
                { value: "EXPIRED", label: "Expired Goods" },
                { value: "INCORRECT_SUPPLY", label: "Incorrect Supply" },
                { value: "QUALITY_ISSUE", label: "Quality Issue" },
                { value: "OTHER", label: "Other Authorized Reason" },
              ]}
            />
          </div>
          <Input
            label="Supplier Credit Reference"
            value={retCreditRef}
            onChange={(e) => setRetCreditRef(e.target.value)}
            placeholder="Optional Credit Note #"
          />
          <Textarea
            label="Return Notes / Description *"
            value={retReason}
            onChange={(e) => setRetReason(e.target.value)}
            rows={2}
            required
          />
          <div className="flex justify-end gap-2 border-t border-border pt-3">
            <Button variant="secondary" size="sm" onClick={() => setRetOpen(false)}>
              Cancel
            </Button>
            <Button type="submit" size="sm">
              Confirm Purchase Return
            </Button>
          </div>
        </form>
      </Dialog>
    </div>
  );
}
