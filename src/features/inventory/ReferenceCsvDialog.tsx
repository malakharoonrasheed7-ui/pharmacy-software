import { useEffect, useState, type ChangeEvent } from "react";
import { Database, Trash2, Upload } from "lucide-react";
import { Badge } from "@/components/ui/Badge";
import { Button } from "@/components/ui/Button";
import { Dialog } from "@/components/ui/Dialog";
import { useToast } from "@/components/ui/Toast";
import { formatDateTime } from "@/lib/format";
import { IpcError, referenceApi } from "@/lib/ipc";
import type { ReferenceCatalogStats } from "@/types/reference";

export function ReferenceCsvDialog({
  open,
  onClose,
}: {
  open: boolean;
  onClose: () => void;
}) {
  const { notify } = useToast();
  const [stats, setStats] = useState<ReferenceCatalogStats | null>(null);
  const [replaceExisting, setReplaceExisting] = useState(false);
  const [uploading, setUploading] = useState(false);
  const [clearing, setClearing] = useState(false);

  const loadStats = async () => {
    try {
      const s = await referenceApi.getStats();
      setStats(s);
    } catch {
      // ignore
    }
  };

  useEffect(() => {
    if (!open) return;
    let active = true;
    void referenceApi
      .getStats()
      .then((s) => {
        if (active) setStats(s);
      })
      .catch(() => undefined);
    return () => {
      active = false;
    };
  }, [open]);

  const handleFileChange = async (e: ChangeEvent<HTMLInputElement>) => {
    const file = e.target.files?.[0];
    if (!file) return;
    setUploading(true);
    try {
      const text = await file.text();
      const summary = await referenceApi.importCsv(text, replaceExisting);
      notify({
        tone: "success",
        title: "Reference CSV Imported",
        message: `${summary.insertedCount} added, ${summary.updatedCount} updated, ${summary.skippedCount} skipped.`,
      });
      await loadStats();
    } catch (err) {
      notify({
        tone: "error",
        title: "CSV Import Failed",
        message: err instanceof IpcError ? err.message : "Could not parse reference CSV.",
      });
    } finally {
      setUploading(false);
      e.target.value = "";
    }
  };

  const handleClear = async () => {
    setClearing(true);
    try {
      const removed = await referenceApi.clear();
      notify({
        tone: "info",
        title: "Reference Catalog Cleared",
        message: `Removed ${removed} reference records.`,
      });
      await loadStats();
    } catch (err) {
      notify({
        tone: "error",
        title: "Clear Failed",
        message: err instanceof IpcError ? err.message : "Failed to clear reference catalog.",
      });
    } finally {
      setClearing(false);
    }
  };

  return (
    <Dialog
      open={open}
      onClose={onClose}
      title="Global Reference Medicine CSV"
      subtitle="Upload a large external pharmacy CSV for auto-fill only. These medicines do NOT appear in POS until you scan & stock them."
      widthClass="max-w-lg"
    >
      <div className="space-y-3 text-xs">
        <div className="flex items-center justify-between rounded border border-border bg-surface-muted p-3">
          <div className="flex items-center gap-2">
            <Database className="h-4 w-4 text-accent" />
            <div>
              <div className="font-semibold text-ink">
                {stats?.totalCount ?? 0} Reference Medicine(s) Loaded
              </div>
              <div className="text-[11px] text-ink-muted">
                {stats?.lastUpdatedAt
                  ? `Last updated: ${formatDateTime(stats.lastUpdatedAt)}`
                  : "No external CSV uploaded yet"}
              </div>
            </div>
          </div>
          <Badge tone="blue">Isolated from POS</Badge>
        </div>

        <div className="rounded border border-border bg-white p-3 space-y-2">
          <div className="font-medium text-ink">Supported CSV Columns (flexible headers)</div>
          <div className="font-mono text-[11px] text-ink-secondary">
            name, barcode (or gtin), category, generic_name, brand_name, dosage_form, strength,
            pack_size, purchase_price, selling_price, prescription_type
          </div>

          <label className="flex items-center gap-2 pt-1 text-ink">
            <input
              type="checkbox"
              checked={replaceExisting}
              onChange={(e) => setReplaceExisting(e.target.checked)}
            />
            Replace existing Reference CSV records instead of merging
          </label>

          <label className="mt-2 inline-flex cursor-pointer items-center gap-1.5 rounded border border-accent bg-accent px-3 py-1.5 font-medium text-white hover:bg-accent-hover">
            <Upload className="h-3.5 w-3.5" />
            {uploading ? "Importing CSV..." : "Choose Reference CSV File"}
            <input
              type="file"
              accept=".csv,text/csv"
              className="hidden"
              disabled={uploading}
              onChange={(e) => void handleFileChange(e)}
            />
          </label>
        </div>

        <div className="flex items-center justify-between border-t border-border pt-2">
          <Button
            type="button"
            variant="danger"
            size="sm"
            disabled={clearing || (stats?.totalCount ?? 0) === 0}
            onClick={() => void handleClear()}
          >
            <Trash2 className="h-3.5 w-3.5" />
            Clear Reference CSV
          </Button>
          <Button type="button" variant="secondary" onClick={onClose}>
            Done
          </Button>
        </div>
      </div>
    </Dialog>
  );
}
