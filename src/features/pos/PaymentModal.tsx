import { useState, type FormEvent } from "react";
import { Plus, Trash2 } from "lucide-react";
import { Button } from "@/components/ui/Button";
import { Dialog } from "@/components/ui/Dialog";
import { Input } from "@/components/ui/Input";
import { Select } from "@/components/ui/Select";
import { formatMoneyMinor, minorToInputString, parseMoneyToMinor } from "@/lib/format";
import type { CheckoutPaymentPayload, PosCustomer } from "@/types/pos";

interface PaymentLineDraft {
  key: string;
  method: CheckoutPaymentPayload["paymentMethod"];
  amountStr: string;
  referenceNo: string;
}

export function PaymentModal({
  open,
  totalMinor,
  currencySymbol,
  customer,
  canCredit,
  submitting,
  error,
  onClose,
  onConfirm,
}: {
  open: boolean;
  totalMinor: number;
  currencySymbol: string;
  customer: PosCustomer | null;
  canCredit: boolean;
  submitting: boolean;
  error: string | null;
  onClose: () => void;
  onConfirm: (payments: CheckoutPaymentPayload[]) => Promise<void>;
}) {
  const [lines, setLines] = useState<PaymentLineDraft[]>(() => [
    {
      key: "p-0",
      method: "CASH",
      amountStr: minorToInputString(totalMinor),
      referenceNo: "",
    },
  ]);
  const [localError, setLocalError] = useState<string | null>(null);

  const parsedAmounts = lines.map((l) => parseMoneyToMinor(l.amountStr));
  const anyInvalid = parsedAmounts.some((a) => a === null || a <= 0);
  const totalTenderedMinor = parsedAmounts.reduce<number>(
    (acc, a) => acc + (a ?? 0),
    0
  );
  const cashTenderedMinor = lines.reduce(
    (acc, l, idx) => acc + (l.method === "CASH" ? parsedAmounts[idx] ?? 0 : 0),
    0
  );
  const remainingDueMinor = Math.max(0, totalMinor - totalTenderedMinor);
  const changeDueMinor = Math.max(0, totalTenderedMinor - totalMinor);

  const addPaymentLine = () => {
    const rem = Math.max(0, totalMinor - totalTenderedMinor);
    setLines((prev) => [
      ...prev,
      {
        key: `p-${Date.now()}-${prev.length}`,
        method: "CARD",
        amountStr: minorToInputString(rem),
        referenceNo: "",
      },
    ]);
  };

  const handleSubmit = async (e: FormEvent) => {
    e.preventDefault();
    setLocalError(null);

    if (anyInvalid) {
      setLocalError("All payment lines must have a valid positive amount.");
      return;
    }
    if (totalTenderedMinor < totalMinor) {
      setLocalError("Total payment allocation is less than the grand total.");
      return;
    }
    if (changeDueMinor > cashTenderedMinor) {
      setLocalError("Non-cash/credit payments cannot exceed the grand total.");
      return;
    }

    const payload: CheckoutPaymentPayload[] = lines.map((l, idx) => ({
      paymentMethod: l.method,
      amountMinor: parsedAmounts[idx] ?? 0,
      referenceNo: l.referenceNo.trim() || undefined,
    }));
    await onConfirm(payload);
  };

  return (
    <Dialog
      open={open}
      title="Checkout & Payment"
      subtitle={
        customer
          ? `Customer: ${customer.name}${customer.isWalkIn ? "" : ` (Credit Limit: ${formatMoneyMinor(customer.creditLimitMinor, currencySymbol)})`}`
          : undefined
      }
      onClose={onClose}
      widthClass="max-w-lg"
    >
      <form onSubmit={handleSubmit} className="space-y-3">
        {(localError || error) && (
          <div className="rounded border border-red-200 bg-red-50 px-3 py-2 text-xs text-red-700">
            {localError ?? error}
          </div>
        )}

        <div className="flex items-center justify-between rounded border border-border bg-surface-muted px-3 py-2">
          <span className="text-xs font-medium text-ink-secondary">Grand Total</span>
          <span className="font-mono text-base font-bold text-ink">
            {formatMoneyMinor(totalMinor, currencySymbol)}
          </span>
        </div>

        <div className="space-y-2">
          <div className="flex items-center justify-between">
            <span className="text-xs font-semibold text-ink">Payment Allocations</span>
            <Button type="button" variant="secondary" size="sm" onClick={addPaymentLine}>
              <Plus className="h-3 w-3" />
              Split Payment
            </Button>
          </div>

          {lines.map((line, idx) => (
            <div
              key={line.key}
              className="grid grid-cols-12 gap-2 rounded border border-border bg-white p-2"
            >
              <div className="col-span-4">
                <Select
                  label="Method"
                  value={line.method}
                  onChange={(e) =>
                    setLines((prev) =>
                      prev.map((r, i) =>
                        i === idx
                          ? {
                              ...r,
                              method: e.target.value as CheckoutPaymentPayload["paymentMethod"],
                            }
                          : r
                      )
                    )
                  }
                  options={[
                    { value: "CASH", label: "Cash" },
                    { value: "CARD", label: "Card" },
                    { value: "BANK", label: "Bank Transfer" },
                    { value: "OTHER", label: "Other" },
                    ...(canCredit && customer && !customer.isWalkIn
                      ? [{ value: "CREDIT", label: "Credit Sale" }]
                      : []),
                  ]}
                />
              </div>
              <div className="col-span-4">
                <Input
                  label={`Amount (${currencySymbol})`}
                  value={line.amountStr}
                  onChange={(e) =>
                    setLines((prev) =>
                      prev.map((r, i) =>
                        i === idx ? { ...r, amountStr: e.target.value } : r
                      )
                    )
                  }
                  autoFocus={idx === 0}
                  required
                />
              </div>
              <div className="col-span-3">
                <Input
                  label="Ref #"
                  value={line.referenceNo}
                  onChange={(e) =>
                    setLines((prev) =>
                      prev.map((r, i) =>
                        i === idx ? { ...r, referenceNo: e.target.value } : r
                      )
                    )
                  }
                  placeholder="Optional"
                />
              </div>
              <div className="col-span-1 flex items-end justify-end">
                {lines.length > 1 && (
                  <Button
                    type="button"
                    variant="ghost"
                    size="sm"
                    onClick={() =>
                      setLines((prev) => prev.filter((_, i) => i !== idx))
                    }
                  >
                    <Trash2 className="h-3.5 w-3.5 text-red-600" />
                  </Button>
                )}
              </div>
            </div>
          ))}

          {lines[0]?.method === "CASH" && (
            <div className="flex flex-wrap items-center gap-1.5">
              <span className="text-2xs text-ink-muted">Quick Cash:</span>
              {[0, 10000, 50000, 100000, 500000].map((addMinor) => (
                <button
                  key={addMinor}
                  type="button"
                  onClick={() => {
                    const target = addMinor === 0 ? totalMinor : totalMinor + addMinor;
                    setLines((prev) =>
                      prev.map((r, i) =>
                        i === 0 ? { ...r, amountStr: minorToInputString(target) } : r
                      )
                    );
                  }}
                  className="rounded border border-border bg-white px-2 py-0.5 text-2xs font-medium text-ink-secondary hover:bg-surface-subtle"
                >
                  {addMinor === 0
                    ? "Exact"
                    : `+${formatMoneyMinor(addMinor, currencySymbol)}`}
                </button>
              ))}
            </div>
          )}
        </div>

        <div className="flex items-center justify-between rounded border border-border bg-surface-muted px-3 py-2 text-xs">
          <div>
            Remaining:{" "}
            <strong className={remainingDueMinor > 0 ? "text-red-700" : "text-ink"}>
              {formatMoneyMinor(remainingDueMinor, currencySymbol)}
            </strong>
          </div>
          <div>
            Change Due:{" "}
            <strong className="text-emerald-700">
              {formatMoneyMinor(changeDueMinor, currencySymbol)}
            </strong>
          </div>
        </div>

        <div className="flex justify-end gap-2 border-t border-border pt-3">
          <Button variant="secondary" size="sm" onClick={onClose}>
            Cancel
          </Button>
          <Button type="submit" size="sm" disabled={submitting}>
            {submitting ? "Completing Sale..." : "Complete Sale & Print"}
          </Button>
        </div>
      </form>
    </Dialog>
  );
}
