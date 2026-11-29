import { useState, type ChangeEvent } from "react";
import { Upload } from "lucide-react";
import { Badge } from "@/components/ui/Badge";
import { Button } from "@/components/ui/Button";
import { Dialog } from "@/components/ui/Dialog";
import { useToast } from "@/components/ui/Toast";
import { formatMoneyMinor } from "@/lib/format";
import { IpcError, medicineApi } from "@/lib/ipc";
import type { CsvImportPreview } from "@/types/inventory";

export function CsvImportDialog({
  open,
  currencySymbol,
  onClose,
  onImported,
}: {
  open: boolean;
  currencySymbol: string;
  onClose: () => void;
  onImported: () => Promise<void>;
}) {
  const { notify } = useToast();
  const [fileName, setFileName] = useState<string | null>(null);
  const [preview, setPreview] = useState<CsvImportPreview | null>(null);
  const [skipDuplicates, setSkipDuplicates] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  const handleFileChange = async (e: ChangeEvent<HTMLInputElement>) => {
    const file = e.target.files?.[0];
    if (!file) return;
    setError(null);
    setBusy(true);
    try {
      const text = await file.text();
      const res = await medicineApi.previewCsv(text);
      setFileName(file.name);
      setPreview(res);
    } catch (err) {
      setError(err instanceof IpcError ? err.message : "Failed to parse CSV file.");
      setPreview(null);
    } finally {
      setBusy(false);
    }
  };

  const handleCommit = async () => {
    if (!preview || preview.validRows.length === 0) return;
    setError(null);
    setBusy(true);
    try {
      const summary = await medicineApi.commitCsv(preview.validRows, skipDuplicates);
      notify({
        tone: "success",
        title: "CSV Import Completed",
        message: `Imported ${summary.importedCount} medicine(s); skipped ${summary.skippedDuplicates} duplicate(s).`,
      });
      setPreview(null);
      setFileName(null);
      onClose();
      await onImported();
    } catch (err) {
      setError(err instanceof IpcError ? err.message : "Import failed.");
    } finally {
      setBusy(false);
    }
  };

  return (
    <Dialog
      open={open}
      title="Import Medicines from CSV"
      subtitle="Expected columns: name, brand_name, generic_name, manufacturer_name, category_name, dosage_form, strength, unit_name, pack_size, barcode, purchase_price, selling_price, reorder_level, prescription_type"
      onClose={onClose}
      widthClass="max-w-3xl"
    >
      <div className="space-y-3">
        {error && (
          <div className="rounded border border-red-200 bg-red-50 px-3 py-2 text-xs text-red-700">
            {error}
          </div>
        )}

        <div className="flex flex-wrap items-center justify-between gap-2 rounded border border-dashed border-border bg-surface-muted p-3">
          <div>
            <div className="text-xs font-medium text-ink">
              {fileName ?? "Select a local .csv file to validate and preview"}
            </div>
            <div className="text-2xs text-ink-muted">
              Invalid rows are never silently imported.
            </div>
          </div>
          <label className="inline-flex cursor-pointer items-center gap-1.5 rounded border border-border bg-white px-3 py-1.5 text-xs font-medium text-ink hover:bg-surface-subtle">
            <Upload className="h-3.5 w-3.5" />
            Choose CSV
            <input
              type="file"
              accept=".csv,text/csv"
              onChange={(e) => void handleFileChange(e)}
              className="hidden"
            />
          </label>
        </div>

        {preview && (
          <div className="space-y-3">
            <div className="flex flex-wrap items-center gap-2 text-xs">
              <Badge tone="neutral">Total Rows: {preview.totalRows}</Badge>
              <Badge tone="green">Valid: {preview.validRows.length}</Badge>
              <Badge tone="amber">Duplicates: {preview.duplicateRows.length}</Badge>
              <Badge tone="red">Invalid: {preview.invalidRows.length}</Badge>
            </div>

            {preview.invalidRows.length > 0 && (
              <div className="max-h-32 overflow-y-auto rounded border border-red-200 bg-red-50/50 p-2 text-2xs">
                <div className="mb-1 font-semibold text-red-700">Invalid Rows</div>
                {preview.invalidRows.map((r) => (
                  <div key={`inv-${r.rowNumber}`} className="text-red-700">
                    Row {r.rowNumber} ({r.name || "Unnamed"}): {r.reason}
                  </div>
                ))}
              </div>
            )}

            {preview.duplicateRows.length > 0 && (
              <div className="max-h-28 overflow-y-auto rounded border border-amber-200 bg-amber-50/50 p-2 text-2xs">
                <div className="mb-1 font-semibold text-amber-800">Duplicate Rows (Excluded)</div>
                {preview.duplicateRows.map((r) => (
                  <div key={`dup-${r.rowNumber}`} className="text-amber-800">
                    Row {r.rowNumber} ({r.name}): {r.reason}
                  </div>
                ))}
              </div>
            )}

            {preview.validRows.length > 0 && (
              <div className="max-h-48 overflow-auto rounded border border-border">
                <table className="w-full border-collapse text-left text-2xs">
                  <thead className="bg-surface-muted font-semibold text-ink-muted">
                    <tr className="border-b border-border">
                      <th className="px-2 py-1.5">Row</th>
                      <th className="px-2 py-1.5">Medicine</th>
                      <th className="px-2 py-1.5">Strength</th>
                      <th className="px-2 py-1.5">Barcode</th>
                      <th className="px-2 py-1.5 text-right">Purchase</th>
                      <th className="px-2 py-1.5 text-right">Selling</th>
                      <th className="px-2 py-1.5">Rx</th>
                    </tr>
                  </thead>
                  <tbody className="divide-y divide-border">
                    {preview.validRows.slice(0, 50).map((r) => (
                      <tr key={`val-${r.rowNumber}`}>
                        <td className="px-2 py-1 text-ink-muted">{r.rowNumber}</td>
                        <td className="px-2 py-1 font-medium">{r.name}</td>
                        <td className="px-2 py-1">{r.strength ?? "—"}</td>
                        <td className="px-2 py-1 font-mono">{r.barcode ?? "—"}</td>
                        <td className="px-2 py-1 text-right font-mono">
                          {formatMoneyMinor(r.defaultPurchasePriceMinor, currencySymbol)}
                        </td>
                        <td className="px-2 py-1 text-right font-mono">
                          {formatMoneyMinor(r.defaultSellingPriceMinor, currencySymbol)}
                        </td>
                        <td className="px-2 py-1">{r.prescriptionType}</td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            )}

            <label className="flex items-center gap-2 text-xs text-ink-secondary">
              <input
                type="checkbox"
                checked={skipDuplicates}
                onChange={(e) => setSkipDuplicates(e.target.checked)}
              />
              Skip any rows that conflict with existing catalog records during transactional commit
            </label>
          </div>
        )}

        <div className="flex justify-end gap-2 border-t border-border pt-3">
          <Button variant="secondary" size="sm" onClick={onClose}>
            Cancel
          </Button>
          <Button
            size="sm"
            disabled={busy || !preview || preview.validRows.length === 0}
            onClick={() => void handleCommit()}
          >
            {busy
              ? "Importing..."
              : `Import ${preview?.validRows.length ?? 0} Valid Record(s)`}
          </Button>
        </div>
      </div>
    </Dialog>
  );
}
