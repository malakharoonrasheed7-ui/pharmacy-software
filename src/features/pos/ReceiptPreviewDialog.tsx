import { useState } from "react";
import { Printer } from "lucide-react";
import { Button } from "@/components/ui/Button";
import { Dialog } from "@/components/ui/Dialog";
import { cn } from "@/lib/cn";
import { formatMoneyMinor } from "@/lib/format";
import type { ReceiptPayload } from "@/types/pos";

export function ReceiptPreviewDialog({
  open,
  receipt,
  onChangeFormat,
  onClose,
}: {
  open: boolean;
  receipt: ReceiptPayload | null;
  onChangeFormat: (fmt: "58mm" | "80mm" | "A4") => void;
  onClose: () => void;
}) {
  const [printing, setPrinting] = useState(false);

  if (!receipt) return null;

  const handlePrint = () => {
    setPrinting(true);
    try {
      window.print();
    } finally {
      setPrinting(false);
    }
  };

  return (
    <Dialog
      open={open}
      title={`Receipt Preview — ${receipt.invoiceNumber}`}
      subtitle={`Format: ${receipt.format}`}
      onClose={onClose}
      widthClass={receipt.format === "A4" ? "max-w-2xl" : "max-w-md"}
    >
      <div className="space-y-3">
        <div className="flex items-center justify-between gap-2">
          <div className="flex items-center gap-1">
            {(["58mm", "80mm", "A4"] as const).map((fmt) => (
              <button
                key={fmt}
                type="button"
                onClick={() => onChangeFormat(fmt)}
                className={cn(
                  "rounded px-2.5 py-1 text-xs font-medium",
                  receipt.format === fmt
                    ? "bg-accent text-white"
                    : "border border-border bg-white text-ink-secondary hover:bg-surface-subtle"
                )}
              >
                {fmt}
              </button>
            ))}
          </div>

          <Button size="sm" onClick={handlePrint} disabled={printing}>
            <Printer className="h-3.5 w-3.5" />
            Print Receipt
          </Button>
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
          <pre
            className={cn(
              "mx-auto max-h-[60vh] overflow-y-auto rounded border border-border bg-surface-muted p-3 font-mono text-2xs leading-relaxed text-ink whitespace-pre-wrap",
              receipt.format === "58mm" ? "max-w-[260px]" : "max-w-[360px]"
            )}
          >
            {receipt.thermalText}
          </pre>
        )}
      </div>
    </Dialog>
  );
}
