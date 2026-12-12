import { useCallback, useEffect, useState, type FormEvent } from "react";
import { Eye, Printer, RotateCcw } from "lucide-react";
import { Badge } from "@/components/ui/Badge";
import { Button } from "@/components/ui/Button";
import { Card } from "@/components/ui/Card";
import { DataTable, type ColumnDef } from "@/components/ui/DataTable";
import { Dialog } from "@/components/ui/Dialog";
import { Input } from "@/components/ui/Input";
import { Select } from "@/components/ui/Select";
import { Textarea } from "@/components/ui/Textarea";
import { useToast } from "@/components/ui/Toast";
import { formatMoneyMinor } from "@/lib/format";
import { IpcError, medicineApi, posApi } from "@/lib/ipc";
import type { ReceiptPayload, Sale, SalesReturn } from "@/types/pos";
import { ReceiptPreviewDialog } from "./ReceiptPreviewDialog";

export function SalesHistoryTab({
  currencySymbol,
  canReturn,
  canReprint,
  onSaleChanged,
}: {
  currencySymbol: string;
  canReturn: boolean;
  canReprint: boolean;
  onSaleChanged: () => Promise<void>;
}) {
  const { notify } = useToast();
  const [sales, setSales] = useState<Sale[]>([]);
  const [returns, setReturns] = useState<SalesReturn[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);

  const [search, setSearch] = useState("");
  const [dateFrom, setDateFrom] = useState("");
  const [dateTo, setDateTo] = useState("");
  const [payMethod, setPayMethod] = useState("");
  const [statusFilter, setStatusFilter] = useState("");

  const [detailSale, setDetailSale] = useState<Sale | null>(null);
  const [receipt, setReceipt] = useState<ReceiptPayload | null>(null);

  // Return modal
  const [returnSale, setReturnSale] = useState<Sale | null>(null);
  const [retItemId, setRetItemId] = useState("");
  const [retQty, setRetQty] = useState("1");
  const [retAction, setRetAction] = useState<"RESTOCK" | "QUARANTINE" | "DAMAGED">(
    "RESTOCK"
  );
  const [retMethod, setRetMethod] = useState("CASH");
  const [retReason, setRetReason] = useState("");
  const [retErr, setRetErr] = useState<string | null>(null);
  const [retBusy, setRetBusy] = useState(false);
  const [retMedPack, setRetMedPack] = useState<{
    packSize: number;
    tabletsPerStrip: number;
  } | null>(null);

  const fetchHistory = useCallback(
    () =>
      Promise.all([
        posApi.listSales({
          search: search.trim() || undefined,
          dateFrom: dateFrom || undefined,
          dateTo: dateTo || undefined,
          paymentMethod: payMethod || undefined,
          status: statusFilter || undefined,
        }),
        posApi.listSalesReturns(),
      ]),
    [search, dateFrom, dateTo, payMethod, statusFilter]
  );

  const loadHistory = useCallback(async () => {
    setError(null);
    setLoading(true);
    try {
      const [sList, rList] = await fetchHistory();
      setSales(sList);
      setReturns(rList);
    } catch (err) {
      setError(err instanceof IpcError ? err.message : "Failed to load sales history.");
    } finally {
      setLoading(false);
    }
  }, [fetchHistory]);

  useEffect(() => {
    let cancelled = false;
    void fetchHistory()
      .then(([sList, rList]) => {
        if (cancelled) return;
        setSales(sList);
        setReturns(rList);
        setError(null);
        setLoading(false);
      })
      .catch((err: unknown) => {
        if (cancelled) return;
        setError(err instanceof IpcError ? err.message : "Failed to load sales history.");
        setLoading(false);
      });
    return () => {
      cancelled = true;
    };
  }, [fetchHistory]);

  const handleOpenReprint = async (
    saleId: string,
    format?: "58mm" | "80mm" | "A4"
  ) => {
    try {
      const payload = await posApi.reprintReceipt(saleId, format);
      setReceipt(payload);
    } catch (err) {
      notify({
        tone: "error",
        title: "Receipt Reprint Failed",
        message: err instanceof IpcError ? err.message : "Operation failed.",
      });
    }
  };

  const openReturnDialog = (s: Sale) => {
    const firstReturnable = s.items.find((i) => i.returnableQty > 0);
    setReturnSale(s);
    setRetItemId(firstReturnable?.id ?? "");
    setRetQty("1");
    setRetAction("RESTOCK");
    setRetMethod(s.balanceDueMinor > 0 ? "CREDIT_ADJUSTMENT" : "CASH");
    setRetReason("");
    setRetErr(null);
  };

  const handleSubmitReturn = async (e: FormEvent) => {
    e.preventDefault();
    if (!returnSale) return;
    setRetErr(null);
    const qty = Number.parseInt(retQty, 10);
    if (!retItemId || !Number.isFinite(qty) || qty <= 0) {
      setRetErr("Select an eligible item and positive return quantity.");
      return;
    }
    if (retReason.trim().length < 3) {
      setRetErr("Return reason (at least 3 characters) is required.");
      return;
    }
    setRetBusy(true);
    try {
      const ret = await posApi.createSalesReturn({
        idempotencyKey: `sret-${Date.now()}-${Math.random().toString(36).slice(2, 8)}`,
        originalSaleId: returnSale.id,
        refundMethod: retMethod,
        reason: retReason.trim(),
        items: [{ saleItemId: retItemId, quantity: qty, restockAction: retAction }],
      });
      notify({
        tone: "success",
        title: "Return & Refund Processed",
        message: `${ret.returnNumber} (${formatMoneyMinor(ret.totalRefundMinor, currencySymbol)})`,
      });
      setReturnSale(null);
      await loadHistory();
      await onSaleChanged();
    } catch (err) {
      setRetErr(err instanceof IpcError ? err.message : "Return failed.");
    } finally {
      setRetBusy(false);
    }
  };

  const cols: ColumnDef<Sale>[] = [
    {
      key: "inv",
      header: "Receipt #",
      sortValue: (s) => s.invoiceNumber,
      render: (s) => <span className="font-mono font-medium">{s.invoiceNumber}</span>,
    },
    {
      key: "date",
      header: "Date",
      sortValue: (s) => s.saleDate,
      render: (s) => <span className="font-mono text-2xs">{s.saleDate}</span>,
    },
    {
      key: "cust",
      header: "Customer / Cashier",
      render: (s) => (
        <div className="text-2xs">
          <div className="font-medium text-ink">{s.customerName}</div>
          <div className="text-ink-muted">{s.cashierName}</div>
        </div>
      ),
    },
    {
      key: "pay",
      header: "Payments",
      render: (s) => (
        <div className="flex flex-wrap gap-1">
          {s.payments.map((p) => (
            <Badge key={p.id} tone="neutral">
              {p.paymentMethod}
            </Badge>
          ))}
        </div>
      ),
    },
    {
      key: "status",
      header: "Status",
      render: (s) => (
        <Badge
          tone={
            s.status === "COMPLETED"
              ? "green"
              : s.status === "PARTIAL_RETURN"
                ? "amber"
                : "red"
          }
        >
          {s.status}
        </Badge>
      ),
    },
    {
      key: "total",
      header: "Total / Due",
      align: "right",
      sortValue: (s) => s.totalMinor,
      render: (s) => (
        <div className="text-2xs">
          <div className="font-mono font-semibold">
            {formatMoneyMinor(s.totalMinor, currencySymbol)}
          </div>
          {s.balanceDueMinor > 0 && (
            <div className="font-mono text-amber-700">
              Due: {formatMoneyMinor(s.balanceDueMinor, currencySymbol)}
            </div>
          )}
        </div>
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
            onClick={() => setDetailSale(s)}
            title="View Sale Details"
          >
            <Eye className="h-3.5 w-3.5" />
          </Button>
          {canReprint && (
            <Button
              variant="ghost"
              size="sm"
              onClick={() => void handleOpenReprint(s.id)}
              title="Reprint Receipt"
            >
              <Printer className="h-3.5 w-3.5" />
            </Button>
          )}
          {canReturn &&
            (s.status === "COMPLETED" || s.status === "PARTIAL_RETURN") && (
              <Button
                variant="secondary"
                size="sm"
                onClick={() => openReturnDialog(s)}
              >
                <RotateCcw className="h-3 w-3" />
                Return
              </Button>
            )}
        </div>
      ),
    },
  ];

  const selectedReturnItem = returnSale?.items.find((i) => i.id === retItemId);

  useEffect(() => {
    if (!selectedReturnItem) {
      setRetMedPack(null);
      return;
    }
    let cancelled = false;
    void medicineApi
      .get(selectedReturnItem.medicineId)
      .then((m) => {
        if (cancelled) return;
        const pack = Math.max(1, m.packSize || 1);
        const strip = Math.max(1, m.tabletsPerStrip || pack);
        setRetMedPack({ packSize: pack, tabletsPerStrip: strip });
      })
      .catch(() => {
        if (!cancelled) setRetMedPack(null);
      });
    return () => {
      cancelled = true;
    };
  }, [selectedReturnItem?.medicineId]);

  return (
    <div className="space-y-3">
      <Card className="p-2.5">
        <div className="grid grid-cols-2 gap-2 sm:grid-cols-5">
          <Input
            label="From Date"
            type="date"
            value={dateFrom}
            onChange={(e) => setDateFrom(e.target.value)}
          />
          <Input
            label="To Date"
            type="date"
            value={dateTo}
            onChange={(e) => setDateTo(e.target.value)}
          />
          <Select
            label="Payment Method"
            value={payMethod}
            onChange={(e) => setPayMethod(e.target.value)}
            options={[
              { value: "", label: "All Methods" },
              { value: "CASH", label: "Cash" },
              { value: "CARD", label: "Card" },
              { value: "BANK", label: "Bank" },
              { value: "CREDIT", label: "Credit" },
            ]}
          />
          <Select
            label="Status"
            value={statusFilter}
            onChange={(e) => setStatusFilter(e.target.value)}
            options={[
              { value: "", label: "All Statuses" },
              { value: "COMPLETED", label: "Completed" },
              { value: "PARTIAL_RETURN", label: "Partial Return" },
              { value: "RETURNED", label: "Returned" },
            ]}
          />
          <div className="flex items-end">
            <Button
              variant="secondary"
              size="sm"
              className="w-full"
              onClick={() => {
                setSearch("");
                setDateFrom("");
                setDateTo("");
                setPayMethod("");
                setStatusFilter("");
              }}
            >
              Reset
            </Button>
          </div>
        </div>
      </Card>

      <DataTable
        rows={sales}
        columns={cols}
        rowKey={(s) => s.id}
        searchText={search}
        onSearchChange={setSearch}
        searchPlaceholder="Search by receipt # or customer..."
        loading={loading}
        error={error}
        emptyMessage="No sales recorded yet."
        pageSize={10}
      />

      {returns.length > 0 && (
        <DataTable
          rows={returns}
          rowKey={(r) => r.id}
          columns={[
            {
              key: "ret",
              header: "Return #",
              render: (r) => <span className="font-mono font-medium">{r.returnNumber}</span>,
            },
            {
              key: "orig",
              header: "Original Receipt",
              render: (r) => <span className="font-mono">{r.originalInvoiceNumber}</span>,
            },
            { key: "date", header: "Date", render: (r) => r.returnDate },
            { key: "reason", header: "Reason", render: (r) => r.reason },
            {
              key: "refund",
              header: "Refund",
              align: "right",
              render: (r) =>
                `${r.refundMethod} • ${formatMoneyMinor(r.totalRefundMinor, currencySymbol)}`,
            },
          ]}
          pageSize={6}
        />
      )}

      {/* Sale Detail Dialog */}
      <Dialog
        open={Boolean(detailSale)}
        title={detailSale ? `Sale ${detailSale.invoiceNumber}` : ""}
        subtitle={
          detailSale
            ? `${detailSale.customerName} • Cashier: ${detailSale.cashierName}`
            : undefined
        }
        onClose={() => setDetailSale(null)}
        widthClass="max-w-2xl"
      >
        {detailSale && (
          <div className="space-y-3 text-xs">
            <div className="overflow-auto rounded border border-border">
              <table className="w-full border-collapse text-left text-2xs">
                <thead className="bg-surface-muted font-semibold text-ink-muted">
                  <tr className="border-b border-border">
                    <th className="px-2 py-1.5">Medicine</th>
                    <th className="px-2 py-1.5">Batch / Exp</th>
                    <th className="px-2 py-1.5 text-right">Qty (Ret)</th>
                    <th className="px-2 py-1.5 text-right">Price</th>
                    <th className="px-2 py-1.5 text-right">Total</th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-border">
                  {detailSale.items.map((it) => (
                    <tr key={it.id}>
                      <td className="px-2 py-1 font-medium">{it.medicineName}</td>
                      <td className="px-2 py-1 font-mono text-ink-muted">
                        {it.batchNumber} ({it.expiryDate})
                      </td>
                      <td className="px-2 py-1 text-right font-mono">
                        {it.quantity} ({it.returnedQty})
                      </td>
                      <td className="px-2 py-1 text-right font-mono">
                        {formatMoneyMinor(it.unitPriceMinor, currencySymbol)}
                      </td>
                      <td className="px-2 py-1 text-right font-mono">
                        {formatMoneyMinor(it.lineTotalMinor, currencySymbol)}
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
            <div className="flex justify-between font-mono text-xs">
              <span>
                Total: <strong>{formatMoneyMinor(detailSale.totalMinor, currencySymbol)}</strong>
              </span>
              <span>
                Paid: <strong>{formatMoneyMinor(detailSale.paidMinor, currencySymbol)}</strong>
              </span>
            </div>
          </div>
        )}
      </Dialog>

      {/* Sales Return Modal */}
      <Dialog
        open={Boolean(returnSale)}
        title={`Return Items — ${returnSale?.invoiceNumber ?? ""}`}
        subtitle="Returns deduct/restock the exact original batch atomically"
        onClose={() => setReturnSale(null)}
      >
        {returnSale && (
          <form onSubmit={handleSubmitReturn} className="space-y-3">
            {retErr && (
              <div className="rounded border border-red-200 bg-red-50 px-3 py-1.5 text-xs text-red-700">
                {retErr}
              </div>
            )}
            <Select
              label="Sale Item *"
              value={retItemId}
              onChange={(e) => setRetItemId(e.target.value)}
              options={returnSale.items
                .filter((i) => i.returnableQty > 0)
                .map((i) => ({
                  value: i.id,
                  label: `${i.medicineName} (Lot ${i.batchNumber} • Returnable ${i.returnableQty})`,
                }))}
            />
            {selectedReturnItem && (() => {
              const qtyNum = Math.max(0, Number.parseInt(retQty, 10) || 0);
              const unitRefund =
                selectedReturnItem.quantity > 0
                  ? selectedReturnItem.lineTotalMinor / selectedReturnItem.quantity
                  : selectedReturnItem.unitPriceMinor;
              const estRefundMinor = Math.round(unitRefund * qtyNum);
              const packSize = retMedPack?.packSize ?? 1;
              const stripSize = retMedPack?.tabletsPerStrip ?? 1;
              return (
                <div className="space-y-2">
                  <div className="flex flex-wrap items-center justify-between gap-2 rounded border border-border bg-surface-muted px-2.5 py-1.5 text-2xs text-ink-secondary">
                    <div>
                      Sold: {selectedReturnItem.quantity} • Returned:{" "}
                      {selectedReturnItem.returnedQty} • Max Returnable:{" "}
                      <strong>{selectedReturnItem.returnableQty}</strong>
                    </div>
                    <div className="font-mono text-xs font-bold text-emerald-700">
                      Refund: {formatMoneyMinor(estRefundMinor, currencySymbol)}
                    </div>
                  </div>
                  <div className="flex flex-wrap items-center gap-1.5 text-xs">
                    <span className="text-[11px] font-medium text-ink-muted">Quick Select:</span>
                    <button
                      type="button"
                      onClick={() => setRetQty(String(selectedReturnItem.returnableQty))}
                      className={`rounded border px-2 py-0.5 text-[11px] font-medium ${
                        qtyNum === selectedReturnItem.returnableQty
                          ? "border-accent bg-accent text-white"
                          : "border-border bg-white text-ink-secondary hover:text-ink"
                      }`}
                    >
                      All ({selectedReturnItem.returnableQty})
                    </button>
                    {packSize > 1 && packSize <= selectedReturnItem.returnableQty && (
                      <button
                        type="button"
                        onClick={() => setRetQty(String(packSize))}
                        className={`rounded border px-2 py-0.5 text-[11px] font-medium ${
                          qtyNum === packSize
                            ? "border-accent bg-accent text-white"
                            : "border-border bg-white text-ink-secondary hover:text-ink"
                        }`}
                      >
                        Full Box ({packSize})
                      </button>
                    )}
                    {stripSize > 1 && stripSize <= selectedReturnItem.returnableQty && (
                      <button
                        type="button"
                        onClick={() => setRetQty(String(stripSize))}
                        className={`rounded border px-2 py-0.5 text-[11px] font-medium ${
                          qtyNum === stripSize
                            ? "border-accent bg-accent text-white"
                            : "border-border bg-white text-ink-secondary hover:text-ink"
                        }`}
                      >
                        1 Strip ({stripSize})
                      </button>
                    )}
                    <button
                      type="button"
                      onClick={() => setRetQty("1")}
                      className={`rounded border px-2 py-0.5 text-[11px] font-medium ${
                        qtyNum === 1
                          ? "border-accent bg-accent text-white"
                          : "border-border bg-white text-ink-secondary hover:text-ink"
                      }`}
                    >
                      1 Tablet / Unit
                    </button>
                  </div>
                </div>
              );
            })()}
            <div className="grid grid-cols-3 gap-2">
              <Input
                label="Return Qty *"
                type="number"
                min={1}
                value={retQty}
                onChange={(e) => setRetQty(e.target.value)}
                required
              />
              <Select
                label="Restock Policy"
                value={retAction}
                onChange={(e) =>
                  setRetAction(
                    e.target.value as "RESTOCK" | "QUARANTINE" | "DAMAGED"
                  )
                }
                options={[
                  { value: "RESTOCK", label: "Restock Original Batch" },
                  { value: "QUARANTINE", label: "Quarantine (Not Sellable)" },
                  { value: "DAMAGED", label: "Damaged Write-Off" },
                ]}
              />
              <Select
                label="Refund Method"
                value={retMethod}
                onChange={(e) => setRetMethod(e.target.value)}
                options={[
                  { value: "CASH", label: "Cash" },
                  { value: "CARD", label: "Card" },
                  { value: "BANK", label: "Bank" },
                  ...(returnSale.customerId &&
                  returnSale.customerId !== "cust-walk-in"
                    ? [{ value: "CREDIT_ADJUSTMENT", label: "Credit Adjustment" }]
                    : []),
                ]}
              />
            </div>
            <Textarea
              label="Return Reason *"
              value={retReason}
              onChange={(e) => setRetReason(e.target.value)}
              rows={2}
              required
            />
            <div className="flex justify-end gap-2 border-t border-border pt-3">
              <Button variant="secondary" size="sm" onClick={() => setReturnSale(null)}>
                Cancel
              </Button>
              <Button type="submit" size="sm" disabled={retBusy}>
                {retBusy ? "Processing..." : "Confirm Return & Refund"}
              </Button>
            </div>
          </form>
        )}
      </Dialog>

      <ReceiptPreviewDialog
        open={Boolean(receipt)}
        receipt={receipt}
        onChangeFormat={(fmt) => {
          if (!receipt) return;
          void posApi
            .getReceipt(
              sales.find((s) => s.invoiceNumber === receipt.invoiceNumber)?.id ?? "",
              fmt
            )
            .then(setReceipt);
        }}
        onClose={() => setReceipt(null)}
      />
    </div>
  );
}
