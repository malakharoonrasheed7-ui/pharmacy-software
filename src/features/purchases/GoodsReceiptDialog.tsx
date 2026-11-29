import { useState, type FormEvent } from "react";
import { Plus, Trash2 } from "lucide-react";
import { Button } from "@/components/ui/Button";
import { Dialog } from "@/components/ui/Dialog";
import { Input } from "@/components/ui/Input";
import { Select } from "@/components/ui/Select";
import { useToast } from "@/components/ui/Toast";
import { formatMoneyMinor, minorToInputString, parseMoneyToMinor } from "@/lib/format";
import { IpcError, purchasingApi } from "@/lib/ipc";
import type { Medicine } from "@/types/inventory";
import type { PurchaseOrder, Supplier } from "@/types/purchasing";

interface GrnLineDraft {
  key: string;
  poItemId?: string;
  medicineId: string;
  batchNumber: string;
  manufacturingDate: string;
  expiryDate: string;
  quantityReceived: string;
  bonusQuantity: string;
  unitCost: string;
  sellingPrice: string;
}

function newIdempotencyKey(): string {
  return `grn-${Date.now()}-${Math.random().toString(36).slice(2, 9)}`;
}

export function GoodsReceiptDialog({
  open,
  currencySymbol,
  suppliers,
  medicines,
  orders,
  initialPo,
  onClose,
  onReceived,
}: {
  open: boolean;
  currencySymbol: string;
  suppliers: Supplier[];
  medicines: Medicine[];
  orders: PurchaseOrder[];
  initialPo: PurchaseOrder | null;
  onClose: () => void;
  onReceived: () => Promise<void>;
}) {
  const { notify } = useToast();
  const today = new Date().toISOString().slice(0, 10);

  const [supplierId, setSupplierId] = useState(
    () => initialPo?.supplierId ?? suppliers[0]?.id ?? ""
  );
  const [poId, setPoId] = useState(() => initialPo?.id ?? "");
  const [supplierInvoiceNo, setSupplierInvoiceNo] = useState("");
  const [receivedDate, setReceivedDate] = useState(today);
  const [dueDate, setDueDate] = useState("");
  const [createInvoice, setCreateInvoice] = useState(true);
  const [notes, setNotes] = useState("");
  const [lines, setLines] = useState<GrnLineDraft[]>(() => {
    if (initialPo) {
      return initialPo.items
        .filter((i) => i.remainingQty > 0)
        .map((i, idx) => ({
          key: `po-${idx}`,
          poItemId: i.id,
          medicineId: i.medicineId,
          batchNumber: "",
          manufacturingDate: "",
          expiryDate: "",
          quantityReceived: String(i.remainingQty),
          bonusQuantity: "0",
          unitCost: minorToInputString(i.unitCostMinor),
          sellingPrice: minorToInputString(
            medicines.find((m) => m.id === i.medicineId)?.defaultSellingPriceMinor ??
              i.unitCostMinor
          ),
        }));
    }
    const firstMed = medicines[0];
    return [
      {
        key: "line-0",
        medicineId: firstMed?.id ?? "",
        batchNumber: "",
        manufacturingDate: "",
        expiryDate: "",
        quantityReceived: "1",
        bonusQuantity: "0",
        unitCost: firstMed ? minorToInputString(firstMed.defaultPurchasePriceMinor) : "0.00",
        sellingPrice: firstMed ? minorToInputString(firstMed.defaultSellingPriceMinor) : "0.00",
      },
    ];
  });
  const [error, setError] = useState<string | null>(null);
  const [submitting, setSubmitting] = useState(false);

  const eligibleOrders = orders.filter(
    (o) =>
      (o.status === "ORDERED" || o.status === "PARTIAL") &&
      (!supplierId || o.supplierId === supplierId)
  );

  const handleSelectPo = (nextPoId: string) => {
    setPoId(nextPoId);
    const po = orders.find((o) => o.id === nextPoId);
    if (!po) return;
    setSupplierId(po.supplierId);
    setLines(
      po.items
        .filter((i) => i.remainingQty > 0)
        .map((i, idx) => ({
          key: `po-${idx}-${Date.now()}`,
          poItemId: i.id,
          medicineId: i.medicineId,
          batchNumber: "",
          manufacturingDate: "",
          expiryDate: "",
          quantityReceived: String(i.remainingQty),
          bonusQuantity: "0",
          unitCost: minorToInputString(i.unitCostMinor),
          sellingPrice: minorToInputString(
            medicines.find((m) => m.id === i.medicineId)?.defaultSellingPriceMinor ??
              i.unitCostMinor
          ),
        }))
    );
  };

  const addEmptyLine = () => {
    const firstMed = medicines[0];
    setLines((prev) => [
      ...prev,
      {
        key: `line-${Date.now()}-${prev.length}`,
        medicineId: firstMed?.id ?? "",
        batchNumber: "",
        manufacturingDate: "",
        expiryDate: "",
        quantityReceived: "1",
        bonusQuantity: "0",
        unitCost: firstMed ? minorToInputString(firstMed.defaultPurchasePriceMinor) : "0.00",
        sellingPrice: firstMed ? minorToInputString(firstMed.defaultSellingPriceMinor) : "0.00",
      },
    ]);
  };

  const computedTotalMinor = lines.reduce((acc, l) => {
    const qty = Number.parseInt(l.quantityReceived, 10) || 0;
    const cost = parseMoneyToMinor(l.unitCost) ?? 0;
    return acc + qty * cost;
  }, 0);

  const handleSubmit = async (e: FormEvent) => {
    e.preventDefault();
    setError(null);

    if (!supplierId) {
      setError("Select a supplier.");
      return;
    }
    if (lines.length === 0) {
      setError("Add at least one medicine item.");
      return;
    }

    const parsedItems = [];
    for (const l of lines) {
      const qty = Number.parseInt(l.quantityReceived, 10);
      const bonus = Number.parseInt(l.bonusQuantity || "0", 10);
      const costMinor = parseMoneyToMinor(l.unitCost);
      const sellMinor = parseMoneyToMinor(l.sellingPrice);
      if (!l.medicineId || !l.batchNumber.trim() || !l.expiryDate) {
        setError("Every item requires medicine, batch number, and expiry date.");
        return;
      }
      if (!Number.isFinite(qty) || qty <= 0) {
        setError("Received quantity must be positive.");
        return;
      }
      if (costMinor === null || sellMinor === null) {
        setError("Enter valid decimal unit cost and selling price.");
        return;
      }
      parsedItems.push({
        poItemId: l.poItemId,
        medicineId: l.medicineId,
        batchNumber: l.batchNumber.trim(),
        manufacturingDate: l.manufacturingDate || undefined,
        expiryDate: l.expiryDate,
        quantityReceived: qty,
        bonusQuantity: Number.isFinite(bonus) ? bonus : 0,
        unitCostMinor: costMinor,
        sellingPriceMinor: sellMinor,
      });
    }

    setSubmitting(true);
    try {
      const grn = await purchasingApi.receiveGoods({
        idempotencyKey: newIdempotencyKey(),
        supplierId,
        poId: poId || undefined,
        supplierInvoiceNo: supplierInvoiceNo.trim() || undefined,
        receivedDate,
        dueDate: dueDate || undefined,
        createInvoice,
        notes: notes.trim() || undefined,
        items: parsedItems,
      });
      notify({
        tone: "success",
        title: "Goods Received",
        message: `${grn.grnNumber} posted (${formatMoneyMinor(grn.totalMinor, currencySymbol)}).`,
      });
      onClose();
      await onReceived();
    } catch (err) {
      setError(err instanceof IpcError ? err.message : "Goods receiving failed.");
    } finally {
      setSubmitting(false);
    }
  };

  return (
    <Dialog
      open={open}
      title="Receive Goods (GRN)"
      subtitle="Atomically creates/updates batches, stock movements, purchase invoice, and supplier ledger"
      onClose={onClose}
      widthClass="max-w-4xl"
    >
      <form onSubmit={handleSubmit} className="space-y-3">
        {error && (
          <div className="rounded border border-red-200 bg-red-50 px-3 py-2 text-xs text-red-700">
            {error}
          </div>
        )}

        <div className="grid grid-cols-1 gap-2.5 sm:grid-cols-4">
          <Select
            label="Supplier *"
            value={supplierId}
            onChange={(e) => {
              setSupplierId(e.target.value);
              setPoId("");
            }}
            options={[
              { value: "", label: "— Select Supplier —" },
              ...suppliers.filter((s) => s.isActive).map((s) => ({ value: s.id, label: s.name })),
            ]}
          />
          <Select
            label="Purchase Order (Optional)"
            value={poId}
            onChange={(e) => handleSelectPo(e.target.value)}
            options={[
              { value: "", label: "Direct Receipt (No PO)" },
              ...eligibleOrders.map((o) => ({
                value: o.id,
                label: `${o.poNumber} (${o.status})`,
              })),
            ]}
          />
          <Input
            label="Supplier Invoice #"
            value={supplierInvoiceNo}
            onChange={(e) => setSupplierInvoiceNo(e.target.value)}
            placeholder="e.g. INV-8842"
          />
          <Input
            label="Received Date *"
            type="date"
            value={receivedDate}
            onChange={(e) => setReceivedDate(e.target.value)}
            required
          />
        </div>

        <div className="space-y-2 rounded border border-border bg-surface-muted p-2.5">
          <div className="flex items-center justify-between">
            <span className="text-xs font-semibold text-ink">Received Batch Lines</span>
            {!poId && (
              <Button type="button" variant="secondary" size="sm" onClick={addEmptyLine}>
                <Plus className="h-3 w-3" />
                Add Line
              </Button>
            )}
          </div>

          <div className="max-h-64 space-y-2 overflow-y-auto">
            {lines.map((line, index) => (
              <div
                key={line.key}
                className="grid grid-cols-2 gap-2 rounded border border-border bg-white p-2 sm:grid-cols-8"
              >
                <div className="sm:col-span-2">
                  <Select
                    label="Medicine"
                    value={line.medicineId}
                    disabled={Boolean(line.poItemId)}
                    onChange={(e) => {
                      const medId = e.target.value;
                      const m = medicines.find((item) => item.id === medId);
                      setLines((prev) =>
                        prev.map((row, idx) =>
                          idx === index
                            ? {
                                ...row,
                                medicineId: medId,
                                unitCost: m
                                  ? minorToInputString(m.defaultPurchasePriceMinor)
                                  : row.unitCost,
                                sellingPrice: m
                                  ? minorToInputString(m.defaultSellingPriceMinor)
                                  : row.sellingPrice,
                              }
                            : row
                        )
                      );
                    }}
                    options={medicines.map((m) => ({
                      value: m.id,
                      label: `${m.name}${m.strength ? ` (${m.strength})` : ""}`,
                    }))}
                  />
                </div>
                <Input
                  label="Batch # *"
                  value={line.batchNumber}
                  onChange={(e) =>
                    setLines((prev) =>
                      prev.map((r, i) => (i === index ? { ...r, batchNumber: e.target.value } : r))
                    )
                  }
                  required
                />
                <Input
                  label="Expiry *"
                  type="date"
                  value={line.expiryDate}
                  onChange={(e) =>
                    setLines((prev) =>
                      prev.map((r, i) => (i === index ? { ...r, expiryDate: e.target.value } : r))
                    )
                  }
                  required
                />
                <Input
                  label="Qty *"
                  type="number"
                  min={1}
                  value={line.quantityReceived}
                  onChange={(e) =>
                    setLines((prev) =>
                      prev.map((r, i) =>
                        i === index ? { ...r, quantityReceived: e.target.value } : r
                      )
                    )
                  }
                  required
                />
                <Input
                  label="Unit Cost *"
                  value={line.unitCost}
                  onChange={(e) =>
                    setLines((prev) =>
                      prev.map((r, i) => (i === index ? { ...r, unitCost: e.target.value } : r))
                    )
                  }
                  required
                />
                <Input
                  label="Sell Price *"
                  value={line.sellingPrice}
                  onChange={(e) =>
                    setLines((prev) =>
                      prev.map((r, i) => (i === index ? { ...r, sellingPrice: e.target.value } : r))
                    )
                  }
                  required
                />
                <div className="flex items-end justify-end">
                  {lines.length > 1 && !line.poItemId && (
                    <Button
                      type="button"
                      variant="ghost"
                      size="sm"
                      onClick={() => setLines((prev) => prev.filter((_, i) => i !== index))}
                    >
                      <Trash2 className="h-3.5 w-3.5 text-red-600" />
                    </Button>
                  )}
                </div>
              </div>
            ))}
          </div>
        </div>

        <div className="grid grid-cols-1 gap-2.5 sm:grid-cols-3">
          <Input
            label="Invoice Due Date"
            type="date"
            value={dueDate}
            onChange={(e) => setDueDate(e.target.value)}
          />
          <Input
            label="Notes"
            value={notes}
            onChange={(e) => setNotes(e.target.value)}
            placeholder="Delivery notes"
          />
          <div className="flex flex-col justify-end">
            <label className="flex items-center gap-2 text-xs text-ink-secondary">
              <input
                type="checkbox"
                checked={createInvoice}
                onChange={(e) => setCreateInvoice(e.target.checked)}
              />
              Create Purchase Invoice & post to Supplier Ledger
            </label>
          </div>
        </div>

        <div className="flex items-center justify-between border-t border-border pt-3">
          <div className="text-xs font-semibold text-ink">
            Receipt Total:{" "}
            <span className="font-mono">{formatMoneyMinor(computedTotalMinor, currencySymbol)}</span>
          </div>
          <div className="flex gap-2">
            <Button variant="secondary" size="sm" onClick={onClose}>
              Cancel
            </Button>
            <Button type="submit" size="sm" disabled={submitting}>
              {submitting ? "Posting Receipt..." : "Confirm Goods Receipt"}
            </Button>
          </div>
        </div>
      </form>
    </Dialog>
  );
}
