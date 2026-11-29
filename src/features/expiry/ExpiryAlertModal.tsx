import { AlertTriangle, CalendarClock, ArrowRight } from "lucide-react";
import { Badge } from "@/components/ui/Badge";
import { Button } from "@/components/ui/Button";
import { Dialog } from "@/components/ui/Dialog";
import type { Batch } from "@/types/inventory";

export function ExpiryAlertModal({
  open,
  batches,
  onClose,
  onViewExpiryTab,
}: {
  open: boolean;
  batches: Batch[];
  onClose: () => void;
  onViewExpiryTab: () => void;
}) {
  const expiredCount = batches.filter((b) => b.expiryState === "EXPIRED").length;
  const nearCount = batches.filter((b) => b.expiryState === "NEAR_EXPIRY").length;

  return (
    <Dialog
      open={open}
      onClose={onClose}
      title="3-Month Expiry Alert"
      subtitle="Medicines expiring within the next 90 days (3 months) or already expired."
      widthClass="max-w-2xl"
    >
      <div className="space-y-3">
        <div className="flex flex-wrap items-center justify-between gap-2 rounded border border-amber-200 bg-amber-50 px-3 py-2 text-xs text-amber-900">
          <div className="flex items-center gap-2 font-medium">
            <AlertTriangle className="h-4 w-4 text-amber-600" />
            <span>
              {nearCount} batch(es) expiring within 3 months
              {expiredCount > 0 ? ` · ${expiredCount} already expired` : ""}
            </span>
          </div>
          <Badge tone="amber">Auto-detected (90 days)</Badge>
        </div>

        <div className="max-h-72 overflow-y-auto rounded border border-border">
          <table className="w-full text-left text-xs">
            <thead className="sticky top-0 bg-surface-subtle text-ink-secondary">
              <tr>
                <th className="px-3 py-2 font-medium">Medicine</th>
                <th className="px-3 py-2 font-medium">Batch #</th>
                <th className="px-3 py-2 font-medium">Expiry Date</th>
                <th className="px-3 py-2 font-medium">Time Left</th>
                <th className="px-3 py-2 text-right font-medium">In Stock</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-border">
              {batches.map((b) => (
                <tr key={b.id} className="hover:bg-surface-muted">
                  <td className="px-3 py-2 font-medium text-ink">{b.medicineName}</td>
                  <td className="px-3 py-2 font-mono text-ink-secondary">{b.batchNumber}</td>
                  <td className="px-3 py-2 font-mono text-ink-secondary">{b.expiryDate}</td>
                  <td className="px-3 py-2">
                    {b.expiryState === "EXPIRED" || b.daysToExpiry <= 0 ? (
                      <Badge tone="red">EXPIRED</Badge>
                    ) : (
                      <Badge tone={b.daysToExpiry <= 30 ? "red" : "amber"}>
                        {b.daysToExpiry}d left
                      </Badge>
                    )}
                  </td>
                  <td className="px-3 py-2 text-right font-mono">{b.quantityOnHand}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>

        <div className="flex items-center justify-end gap-2 border-t border-border pt-2">
          <Button variant="secondary" onClick={onClose}>
            Dismiss
          </Button>
          <Button onClick={onViewExpiryTab}>
            <CalendarClock className="h-3.5 w-3.5" />
            Open Expiry Tab
            <ArrowRight className="h-3.5 w-3.5" />
          </Button>
        </div>
      </div>
    </Dialog>
  );
}
