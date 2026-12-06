import { useState } from "react";
import { Printer, Zap } from "lucide-react";
import { Button } from "@/components/ui/Button";
import { Dialog } from "@/components/ui/Dialog";
import { useToast } from "@/components/ui/Toast";
import { cn } from "@/lib/cn";
import { formatMoneyMinor } from "@/lib/format";
import { hardwareApi, IpcError } from "@/lib/ipc";
import type { ReceiptPayload } from "@/types/pos";

export function ReceiptPreviewDialog({
  open,
  saleId,
  receipt,
  onChangeFormat,
  onClose,
}: {
  open: boolean;
  saleId?: string | null;
  receipt: ReceiptPayload | null;
  onChangeFormat: (fmt: "58mm" | "80mm" | "A4") => void;
  onClose: () => void;
}) {
  const { notify } = useToast();
  const [printing, setPrinting] = useState(false);
  const [silentPrinting, setSilentPrinting] = useState(false);

  if (!receipt) return null;

  const handlePrint = async () => {
    if (saleId && receipt.format !== "A4") {
      setPrinting(true);
      try {
        const res = await hardwareApi.printEscPos(saleId, undefined, false);
        notify({ tone: "success", title: "Receipt Printed", message: res.message });
        return;
      } catch {
        // Fall back to system print dialog if direct thermal print fails
      } finally {
        setPrinting(false);
      }
    }
    setPrinting(true);
    try {
      window.print();
    } finally {
      setPrinting(false);
    }
  };

  const handleSilentEscPos = async () => {
    if (!saleId) return;
    setSilentPrinting(true);
    try {
      const res = await hardwareApi.printEscPos(saleId, undefined, false);
      notify({ tone: "success", title: "Thermal Receipt Sent", message: res.message });
    } catch (err) {
      notify({
        tone: "error",
        title: "Thermal Print Failed",
        message: err instanceof IpcError ? err.message : "Could not send ESC/POS bytes.",
      });
    } finally {
      setSilentPrinting(false);
    }
  };

  return (
    <Dialog
      open={open}
      title={`Receipt Preview — ${receipt.invoiceNumber}`}
      subtitle={`Format: ${receipt.format}`}
      onClose={onClose}
      widthClass={receipt.format === "A4" ? "max-w-2xl" : "max-w-lg"}
    >
      <div className="space-y-3">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div className="flex items-center gap-1">
            {(["58mm", "80mm", "A4"] as const).map((fmt) => (
              <button
                key={fmt}
                type="button"
                onClick={() => onChangeFormat(fmt)}
                className={cn(
                  "rounded px-2.5 py-1 text-xs font-medium whitespace-nowrap",
                  receipt.format === fmt
                    ? "bg-accent text-white"
                    : "border border-border bg-white text-ink-secondary hover:bg-surface-subtle"
                )}
              >
                {fmt}
              </button>
            ))}
          </div>

          <div className="flex items-center gap-1.5">
            {saleId && (
              <Button
                size="sm"
                variant="secondary"
                className="whitespace-nowrap"
                onClick={() => void handleSilentEscPos()}
                disabled={silentPrinting}
                title="Send raw ESC/POS directly to configured thermal printer with no print dialog"
              >
                <Zap className="h-3.5 w-3.5 shrink-0" />
                {silentPrinting ? "Sending..." : "Thermal Print"}
              </Button>
            )}
            <Button
              size="sm"
              className="whitespace-nowrap"
              onClick={handlePrint}
              disabled={printing}
            >
              <Printer className="h-3.5 w-3.5 shrink-0" />
              Print Receipt
            </Button>
          </div>
        </div>

        {receipt.format === "A4" ? (
          <div className="max-h-[60vh] overflow-y-auto rounded border border-border bg-white p-5 text-xs">
            <div className="flex items-start justify-between border-b border-border pb-3">
              <div>
                <div className="text-base font-bold text-ink">{receipt.pharmacyName}</div>
                {receipt.pharmacyAddress && (
                  <div className="text-ink-secondary">{receipt.pharmacyAddress}</div>
                )}
                {receipt.pharmacyPhone && (
                  <div className="text-ink-secondary">Tel: {receipt.pharmacyPhone}</div>
                )}
                {receipt.pharmacyLicense && (
                  <div className="text-2xs text-ink-muted">
                    License: {receipt.pharmacyLicense}
                  </div>
                )}
              </div>
              <div className="text-right">
                <div className="font-mono text-sm font-semibold">{receipt.invoiceNumber}</div>
                <div className="text-2xs text-ink-secondary">Date: {receipt.saleDate}</div>
                <div className="text-2xs text-ink-secondary">
                  Cashier: {receipt.cashierName}
                </div>
                <div className="text-2xs text-ink-secondary">
                  Customer: {receipt.customerName}
                </div>
              </div>
            </div>

            <table className="mt-3 w-full border-collapse text-left text-xs">
              <thead>
                <tr className="border-b border-border text-2xs uppercase text-ink-muted">
                  <th className="py-1.5">Medicine / Batch</th>
                  <th className="py-1.5 text-right">Qty</th>
                  <th className="py-1.5 text-right">Price</th>
                  <th className="py-1.5 text-right">Disc</th>
                  <th className="py-1.5 text-right">Total</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-border">
                {receipt.items.map((it, idx) => (
                  <tr key={idx}>
                    <td className="py-1.5">
                      <div className="font-medium">{it.medicineName}</div>
                      <div className="font-mono text-2xs text-ink-muted">
                        Lot {it.batchNumber} • Exp {it.expiryDate}
                      </div>
                    </td>
                    <td className="py-1.5 text-right font-mono">{it.quantity}</td>
                    <td className="py-1.5 text-right font-mono">
                      {formatMoneyMinor(it.unitPriceMinor, receipt.currencySymbol)}
                    </td>
                    <td className="py-1.5 text-right font-mono">
                      {formatMoneyMinor(it.discountMinor, receipt.currencySymbol)}
                    </td>
                    <td className="py-1.5 text-right font-mono font-medium">
                      {formatMoneyMinor(it.lineTotalMinor, receipt.currencySymbol)}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>

            <div className="mt-3 flex flex-col items-end space-y-1 border-t border-border pt-2.5">
              <div>
                Subtotal:{" "}
                <span className="font-mono">
                  {formatMoneyMinor(receipt.subtotalMinor, receipt.currencySymbol)}
                </span>
              </div>
              {receipt.discountMinor > 0 && (
                <div>
                  Discount:{" "}
                  <span className="font-mono">
                    -{formatMoneyMinor(receipt.discountMinor, receipt.currencySymbol)}
                  </span>
                </div>
              )}
              {receipt.taxMinor > 0 && (
                <div>
                  Tax:{" "}
                  <span className="font-mono">
                    {formatMoneyMinor(receipt.taxMinor, receipt.currencySymbol)}
                  </span>
                </div>
              )}
              <div className="text-sm font-bold">
                Grand Total:{" "}
                <span className="font-mono">
                  {formatMoneyMinor(receipt.totalMinor, receipt.currencySymbol)}
                </span>
              </div>
              {receipt.payments.map((p) => (
                <div key={p.id} className="text-2xs text-ink-secondary">
                  {p.paymentMethod}:{" "}
                  {formatMoneyMinor(p.amountMinor, receipt.currencySymbol)}
                </div>
              ))}
              {receipt.changeMinor > 0 && (
                <div className="text-2xs">
                  Change: {formatMoneyMinor(receipt.changeMinor, receipt.currencySymbol)}
                </div>
              )}
              {receipt.balanceDueMinor > 0 && (
                <div className="text-2xs font-semibold text-amber-700">
                  Balance Due (Credit):{" "}
                  {formatMoneyMinor(receipt.balanceDueMinor, receipt.currencySymbol)}
                </div>
              )}
            </div>

            <div className="mt-4 border-t border-border pt-2 text-center text-2xs text-ink-muted">
              {receipt.footerText}
            </div>
          </div>
        ) : (
          <div
            className={cn(
              "mx-auto max-h-[60vh] overflow-y-auto rounded-md border border-border bg-white p-4 text-xs text-ink shadow-sm",
              receipt.format === "58mm" ? "max-w-[270px]" : "max-w-[360px]"
            )}
          >
            {/* Header */}
            <div className="text-center">
              <div className="text-sm font-bold tracking-wide text-ink uppercase">
                {receipt.pharmacyName}
              </div>
              {receipt.pharmacyAddress && (
                <div className="text-[11px] text-ink-secondary">{receipt.pharmacyAddress}</div>
              )}
              {receipt.pharmacyPhone && (
                <div className="text-[11px] text-ink-secondary">Tel: {receipt.pharmacyPhone}</div>
              )}
              {receipt.pharmacyLicense && (
                <div className="text-[10px] text-ink-muted">Lic: {receipt.pharmacyLicense}</div>
              )}
            </div>

            <div className="my-2.5 border-t border-dashed border-slate-300" />

            {/* Meta */}
            <div className="space-y-0.5 text-[11px]">
              <div className="flex justify-between">
                <span className="text-ink-muted">Receipt #</span>
                <span className="font-mono font-semibold text-ink">{receipt.invoiceNumber}</span>
              </div>
              <div className="flex justify-between">
                <span className="text-ink-muted">Date</span>
                <span className="font-mono text-ink">{receipt.saleDate}</span>
              </div>
              <div className="flex justify-between">
                <span className="text-ink-muted">Cashier</span>
                <span className="text-ink">{receipt.cashierName}</span>
              </div>
              <div className="flex justify-between">
                <span className="text-ink-muted">Customer</span>
                <span className="text-ink">{receipt.customerName}</span>
              </div>
            </div>

            <div className="my-2.5 border-t border-dashed border-slate-300" />

            {/* Items */}
            <div className="space-y-2">
              {receipt.items.map((it, idx) => (
                <div key={idx} className="text-[11px]">
                  <div className="flex items-start justify-between gap-2">
                    <span className="font-semibold text-ink">
                      {it.medicineName} <span className="font-mono font-normal">× {it.quantity}</span>
                    </span>
                    <span className="shrink-0 font-mono font-semibold text-ink">
                      {formatMoneyMinor(it.lineTotalMinor, receipt.currencySymbol)}
                    </span>
                  </div>
                </div>
              ))}
            </div>

            <div className="my-2.5 border-t border-dashed border-slate-300" />

            {/* Totals */}
            <div className="space-y-1 text-[11px]">
              <div className="flex justify-between text-ink-secondary">
                <span>Subtotal</span>
                <span className="font-mono">
                  {formatMoneyMinor(receipt.subtotalMinor, receipt.currencySymbol)}
                </span>
              </div>
              {receipt.discountMinor > 0 && (
                <div className="flex justify-between text-ink-secondary">
                  <span>Discount</span>
                  <span className="font-mono">
                    -{formatMoneyMinor(receipt.discountMinor, receipt.currencySymbol)}
                  </span>
                </div>
              )}
              {receipt.taxMinor > 0 && (
                <div className="flex justify-between text-ink-secondary">
                  <span>Tax</span>
                  <span className="font-mono">
                    {formatMoneyMinor(receipt.taxMinor, receipt.currencySymbol)}
                  </span>
                </div>
              )}
              <div className="flex justify-between border-t border-dashed border-slate-300 pt-1 text-xs font-bold text-ink">
                <span>TOTAL</span>
                <span className="font-mono">
                  {formatMoneyMinor(receipt.totalMinor, receipt.currencySymbol)}
                </span>
              </div>
              {receipt.payments.map((p) => (
                <div key={p.id} className="flex justify-between text-[11px] text-ink-secondary">
                  <span>Paid ({p.paymentMethod})</span>
                  <span className="font-mono">
                    {formatMoneyMinor(p.amountMinor, receipt.currencySymbol)}
                  </span>
                </div>
              ))}
              {receipt.changeMinor > 0 && (
                <div className="flex justify-between text-[11px] font-medium text-ink">
                  <span>Change</span>
                  <span className="font-mono">
                    {formatMoneyMinor(receipt.changeMinor, receipt.currencySymbol)}
                  </span>
                </div>
              )}
              {receipt.balanceDueMinor > 0 && (
                <div className="flex justify-between text-[11px] font-semibold text-amber-700">
                  <span>Balance Due</span>
                  <span className="font-mono">
                    {formatMoneyMinor(receipt.balanceDueMinor, receipt.currencySymbol)}
                  </span>
                </div>
              )}
            </div>

            <div className="my-2.5 border-t border-dashed border-slate-300" />

            <div className="text-center text-[11px] text-ink-muted">
              {receipt.footerText}
            </div>
          </div>
        )}
      </div>
    </Dialog>
  );
}
