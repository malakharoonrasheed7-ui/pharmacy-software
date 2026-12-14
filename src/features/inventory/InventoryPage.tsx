import { useCallback, useEffect, useMemo, useState, type FormEvent } from "react";
import { ArrowLeftRight, Database, Pencil, Plus, QrCode, SlidersHorizontal } from "lucide-react";
import { QuickScanStockInDialog } from "./QuickScanStockInDialog";
import { ReferenceCsvDialog } from "./ReferenceCsvDialog";
import { Badge } from "@/components/ui/Badge";
import { Button } from "@/components/ui/Button";
import { Card, CardHeader } from "@/components/ui/Card";
import { DataTable, type ColumnDef } from "@/components/ui/DataTable";
import { Dialog } from "@/components/ui/Dialog";
import { Input } from "@/components/ui/Input";
import { Select } from "@/components/ui/Select";
import { Textarea } from "@/components/ui/Textarea";
import { useToast } from "@/components/ui/Toast";
import { cn } from "@/lib/cn";
import {
  formatDateTime,
  formatMoneyMinor,
  minorToInputString,
  parseMoneyToMinor,
} from "@/lib/format";
import { inventoryApi, IpcError, medicineApi, taxonomyApi } from "@/lib/ipc";
import type { PharmacyProfile, SessionUser } from "@/types/core";
import type {
  Batch,
  Branch,
  ExpiryState,
  InventoryValuation,
  Medicine,
  StockAdjustment,
  StockMovement,
  StockTransfer,
} from "@/types/inventory";

type InvTab = "batches" | "adjustments" | "movements" | "transfers" | "valuation";

function expiryBadgeTone(state: ExpiryState): "green" | "amber" | "red" | "neutral" {
  switch (state) {
    case "SELLABLE":
      return "green";
    case "NEAR_EXPIRY":
      return "amber";
    case "EXPIRED":
    case "WRITTEN_OFF":
      return "red";
    default:
      return "neutral";
  }
}

export function InventoryPage({
  pharmacy,
  session,
}: {
  pharmacy: PharmacyProfile | null;
  session: SessionUser;
}) {
  const { notify } = useToast();
  const perms = useMemo(() => new Set(session.permissions), [session.permissions]);
  const canAdjust = perms.has("inventory.adjust");
  const canTransfer = perms.has("inventory.transfer") || canAdjust;
  const currencySymbol = pharmacy?.currencySymbol ?? "Rs.";
  const tz = pharmacy?.timezone ?? "Asia/Karachi";

  const [tab, setTab] = useState<InvTab>("batches");
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);

  const [batches, setBatches] = useState<Batch[]>([]);
  const [medicines, setMedicines] = useState<Medicine[]>([]);
  const [branches, setBranches] = useState<Branch[]>([]);
  const [adjustments, setAdjustments] = useState<StockAdjustment[]>([]);
  const [movements, setMovements] = useState<StockMovement[]>([]);
  const [transfers, setTransfers] = useState<StockTransfer[]>([]);
  const [valuation, setValuation] = useState<InventoryValuation | null>(null);

  // Batch filters
  const [batchSearch, setBatchSearch] = useState("");
  const [expiryFilter, setExpiryFilter] = useState("ALL");

  // Add Batch Dialog
  const [addBatchOpen, setAddBatchOpen] = useState(false);
  const [quickScanOpen, setQuickScanOpen] = useState(false);
  const [refCsvOpen, setRefCsvOpen] = useState(false);
  const [reorderOpen, setReorderOpen] = useState(false);
  const [bMedId, setBMedId] = useState("");
  const [bNumber, setBNumber] = useState("");
  const [bMfgDate, setBMfgDate] = useState("");
  const [bExpDate, setBExpDate] = useState("");
  const [bCost, setBCost] = useState("0.00");
  const [bSell, setBSell] = useState("0.00");
  const [bSupplierDiscPct, setBSupplierDiscPct] = useState("");
  const [bQty, setBQty] = useState("1");
  const [bLooseStrips, setBLooseStrips] = useState("0");
  const [bLooseUnits, setBLooseUnits] = useState("0");
  const [bNotes, setBNotes] = useState("");
  const [bErr, setBErr] = useState<string | null>(null);

  // Edit Batch Dialog
  const [editBatch, setEditBatch] = useState<Batch | null>(null);
  const [ebMfgDate, setEbMfgDate] = useState("");
  const [ebSell, setEbSell] = useState("0.00");
  const [ebErr, setEbErr] = useState<string | null>(null);

  // Stock Adjustment Form / Dialog
  const [adjMedId, setAdjMedId] = useState("");
  const [adjBatchId, setAdjBatchId] = useState("");
  const [adjDelta, setAdjDelta] = useState("");
  const [adjReasonCode, setAdjReasonCode] = useState("COUNT_VARIANCE");
  const [adjNotes, setAdjNotes] = useState("");
  const [adjErr, setAdjErr] = useState<string | null>(null);
  const [adjSaving, setAdjSaving] = useState(false);

  // Movement filter
  const [movTypeFilter, setMovTypeFilter] = useState("");

  // Transfer Dialog
  const [trfOpen, setTrfOpen] = useState(false);
  const [trfFrom, setTrfFrom] = useState("");
  const [trfTo, setTrfTo] = useState("");
  const [trfBatchId, setTrfBatchId] = useState("");
  const [trfQty, setTrfQty] = useState("1");
  const [trfNotes, setTrfNotes] = useState("");
  const [trfErr, setTrfErr] = useState<string | null>(null);

  const fetchInventorySnapshot = useCallback(
    () =>
      Promise.all([
        inventoryApi.listBatches({
          search: batchSearch.trim() || undefined,
          expiryFilter: expiryFilter === "ALL" ? undefined : expiryFilter,
        }),
        medicineApi.list({ isActive: true }),
        taxonomyApi.listBranches(),
        inventoryApi.listAdjustments(),
        inventoryApi.listMovements({
          movementType: movTypeFilter || undefined,
          limit: 250,
        }),
        inventoryApi.listTransfers(),
        inventoryApi.getValuation(),
      ]),
    [batchSearch, expiryFilter, movTypeFilter]
  );

  const loadAll = useCallback(async () => {
    setError(null);
    setLoading(true);
    try {
      const [bList, mList, brList, adjList, movList, trfList, val] =
        await fetchInventorySnapshot();
      setBatches(bList);
      setMedicines(mList);
      setBranches(brList);
      setAdjustments(adjList);
      setMovements(movList);
      setTransfers(trfList);
      setValuation(val);
    } catch (err) {
      setError(err instanceof IpcError ? err.message : "Failed to load inventory.");
    } finally {
      setLoading(false);
    }
  }, [fetchInventorySnapshot]);

  useEffect(() => {
    let cancelled = false;
    void fetchInventorySnapshot()
      .then(([bList, mList, brList, adjList, movList, trfList, val]) => {
        if (cancelled) return;
        setBatches(bList);
        setMedicines(mList);
        setBranches(brList);
        setAdjustments(adjList);
        setMovements(movList);
        setTransfers(trfList);
        setValuation(val);
        setError(null);
        setLoading(false);
      })
      .catch((err: unknown) => {
        if (cancelled) return;
        setError(err instanceof IpcError ? err.message : "Failed to load inventory.");
        setLoading(false);
      });
    return () => {
      cancelled = true;
    };
  }, [fetchInventorySnapshot]);

  const handleOpenAddBatch = () => {
    const firstMed = medicines[0];
    if (!firstMed) {
      setQuickScanOpen(true);
      notify({
        tone: "info",
        title: "Add First Medicine & Opening Batch",
        message: "Search Reference CSV, scan QR, or enter medicine details manually below.",
      });
      return;
    }
    setBMedId(firstMed.id);
    setBNumber("");
    setBMfgDate("");
    setBExpDate("");
    const firstPack = Math.max(1, firstMed?.packSize ?? 1);
    setBCost(firstMed ? minorToInputString(firstMed.defaultPurchasePriceMinor * firstPack) : "0.00");
    setBSell(firstMed ? minorToInputString(firstMed.defaultSellingPriceMinor * firstPack) : "0.00");
    setBSupplierDiscPct("");
    setBQty("1");
    setBLooseStrips("0");
    setBLooseUnits("0");
    setBNotes("");
    setBErr(null);
    setAddBatchOpen(true);
  };

  const handleCreateBatch = async (e: FormEvent) => {
    e.preventDefault();
    setBErr(null);
    const rawCostMinor = parseMoneyToMinor(bCost);
    const rawSellMinor = parseMoneyToMinor(bSell);
    const qtyBoxes = Math.max(0, Number.parseInt(bQty, 10) || 0);
    const qtyLooseStrips = Math.max(0, Number.parseInt(bLooseStrips, 10) || 0);
    const qtyLooseUnits = Math.max(0, Number.parseInt(bLooseUnits, 10) || 0);
    if (rawCostMinor === null || rawSellMinor === null) {
      setBErr("Enter valid decimal prices.");
      return;
    }
    const selectedMed = medicines.find((m) => m.id === bMedId);
    const medPack = Math.max(1, selectedMed?.packSize ?? 1);
    const medStrip = Math.max(1, selectedMed?.tabletsPerStrip ?? medPack);
    const effectiveQty = qtyBoxes * medPack + qtyLooseStrips * medStrip + qtyLooseUnits;
    if (effectiveQty <= 0) {
      setBErr("Enter at least 1 Full Box, Loose Strip, or Loose Tablet/Unit.");
      return;
    }
    const costMinor = Math.round(rawCostMinor / medPack);
    const sellMinor = Math.round(rawSellMinor / medPack);
    try {
      await inventoryApi.createBatch({
        medicineId: bMedId,
        batchNumber: bNumber,
        manufacturingDate: bMfgDate || undefined,
        expiryDate: bExpDate,
        purchaseCostMinor: costMinor,
        sellingPriceMinor: sellMinor,
        initialQuantity: effectiveQty,
        notes: bNotes || undefined,
      });
      notify({ tone: "success", title: "Batch Created", message: `Batch ${bNumber} added.` });
      setAddBatchOpen(false);
      await loadAll();
    } catch (err) {
      setBErr(err instanceof IpcError ? err.message : "Failed to create batch.");
    }
  };

  const handleSaveBatchEdit = async (e: FormEvent) => {
    e.preventDefault();
    if (!editBatch) return;
    setEbErr(null);
    const sellMinor = parseMoneyToMinor(ebSell);
    if (sellMinor === null) {
      setEbErr("Invalid selling price.");
      return;
    }
    try {
      await inventoryApi.updateBatch({
        batchId: editBatch.id,
        manufacturingDate: ebMfgDate || undefined,
        sellingPriceMinor: sellMinor,
      });
      notify({ tone: "success", title: "Batch updated", message: editBatch.batchNumber });
      setEditBatch(null);
      await loadAll();
    } catch (err) {
      setEbErr(err instanceof IpcError ? err.message : "Update failed.");
    }
  };

  const adjBatchesForMed = useMemo(
    () => batches.filter((b) => !adjMedId || b.medicineId === adjMedId),
    [batches, adjMedId]
  );
  const selectedAdjBatch = useMemo(
    () => batches.find((b) => b.id === adjBatchId) ?? null,
    [batches, adjBatchId]
  );

  const handleSubmitAdjustment = async (e: FormEvent) => {
    e.preventDefault();
    setAdjErr(null);
    const delta = Number.parseInt(adjDelta, 10);
    if (!adjMedId || !adjBatchId) {
      setAdjErr("Select both a medicine and a batch.");
      return;
    }
    if (!Number.isFinite(delta) || delta === 0) {
      setAdjErr("Quantity change must be a non-zero integer (e.g. -2 or +5).");
      return;
    }
    if (adjNotes.trim().length < 3) {
      setAdjErr("Mandatory adjustment notes (at least 3 characters) required.");
      return;
    }

    setAdjSaving(true);
    try {
      await inventoryApi.createAdjustment({
        medicineId: adjMedId,
        batchId: adjBatchId,
        quantityDelta: delta,
        reasonCode: adjReasonCode,
        notes: adjNotes.trim(),
      });
      notify({
        tone: "success",
        title: "Stock Adjusted",
        message: `Batch ${selectedAdjBatch?.batchNumber ?? ""} changed by ${delta > 0 ? `+${delta}` : delta}.`,
      });
      setAdjDelta("");
      setAdjNotes("");
      await loadAll();
    } catch (err) {
      setAdjErr(err instanceof IpcError ? err.message : "Adjustment failed.");
    } finally {
      setAdjSaving(false);
    }
  };

  const handleCreateTransfer = async (e: FormEvent) => {
    e.preventDefault();
    setTrfErr(null);
    const batch = batches.find((b) => b.id === trfBatchId);
    const qty = Number.parseInt(trfQty, 10);
    if (!batch || !Number.isFinite(qty) || qty <= 0) {
      setTrfErr("Select a valid batch and positive quantity.");
      return;
    }
    try {
      await inventoryApi.createTransfer({
        fromBranchId: trfFrom,
        toBranchId: trfTo,
        notes: trfNotes || undefined,
        items: [{ medicineId: batch.medicineId, batchId: batch.id, quantity: qty }],
      });
      notify({ tone: "success", title: "Draft stock transfer created" });
      setTrfOpen(false);
      await loadAll();
    } catch (err) {
      setTrfErr(err instanceof IpcError ? err.message : "Transfer creation failed.");
    }
  };

  const handleTransitionTransfer = async (id: string, action: string) => {
    try {
      await inventoryApi.transitionTransfer(id, action);
      notify({ tone: "success", title: `Transfer ${action.toLowerCase()} completed` });
      await loadAll();
    } catch (err) {
      notify({
        tone: "error",
        title: "Transfer action failed",
        message: err instanceof IpcError ? err.message : "Action failed.",
      });
    }
  };

  const batchCols: ColumnDef<Batch>[] = [
    {
      key: "medicine",
      header: "Medicine",
      sortValue: (b) => b.medicineName,
      render: (b) => (
        <div>
          <div className="font-medium text-ink">{b.medicineName}</div>
          <div className="text-2xs text-ink-muted">
            {b.medicineSku} • {b.branchName}
          </div>
        </div>
      ),
    },
    {
      key: "batch",
      header: "Batch #",
      sortValue: (b) => b.batchNumber,
      render: (b) => <span className="font-mono font-medium">{b.batchNumber}</span>,
    },
    {
      key: "expiry",
      header: "Expiry Date",
      sortValue: (b) => b.expiryDate,
      render: (b) => (
        <div className="font-mono text-2xs">
          <div>{b.expiryDate}</div>
          <div className="text-ink-muted">
            {b.daysToExpiry >= 0 ? `${b.daysToExpiry}d left` : `${Math.abs(b.daysToExpiry)}d ago`}
          </div>
        </div>
      ),
    },
    {
      key: "state",
      header: "Status",
      render: (b) => <Badge tone={expiryBadgeTone(b.expiryState)}>{b.expiryState}</Badge>,
    },
    {
      key: "qty",
      header: "On Hand / Avail",
      align: "right",
      sortValue: (b) => b.quantityOnHand,
      render: (b) => (
        <span className="font-mono">
          {b.quantityOnHand} / <span className="text-ink-muted">{b.availableQuantity}</span>
        </span>
      ),
    },
    {
      key: "cost",
      header: "Cost / Sell",
      align: "right",
      sortValue: (b) => b.costValueMinor,
      render: (b) => (
        <div className="text-2xs">
          <div>{formatMoneyMinor(b.purchaseCostMinor, currencySymbol)}</div>
          <div className="text-ink-muted">
            Sell: {formatMoneyMinor(b.sellingPriceMinor, currencySymbol)}
          </div>
        </div>
      ),
    },
    {
      key: "value",
      header: "Cost Value",
      align: "right",
      sortValue: (b) => b.costValueMinor,
      render: (b) => formatMoneyMinor(b.costValueMinor, currencySymbol),
    },
    ...(canAdjust
      ? [
          {
            key: "actions",
            header: "Actions",
            align: "right" as const,
            render: (b: Batch) => (
              <div className="inline-flex items-center gap-1">
                <Button
                  variant="ghost"
                  size="sm"
                  onClick={() => {
                    setEditBatch(b);
                    setEbMfgDate(b.manufacturingDate ?? "");
                    setEbSell(minorToInputString(b.sellingPriceMinor));
                    setEbErr(null);
                  }}
                  title="Edit Batch Price/Mfg"
                >
                  <Pencil className="h-3.5 w-3.5" />
                </Button>
                <Button
                  variant="ghost"
                  size="sm"
                  onClick={() => {
                    setAdjMedId(b.medicineId);
                    setAdjBatchId(b.id);
                    setTab("adjustments");
                  }}
                  title="Adjust Batch Stock"
                >
                  <SlidersHorizontal className="h-3.5 w-3.5" />
                </Button>
              </div>
            ),
          },
        ]
      : []),
  ];

  const tabs: { id: InvTab; label: string }[] = [
    { id: "batches", label: `Batch Stock (${batches.length})` },
    { id: "adjustments", label: `Stock Adjustments (${adjustments.length})` },
    { id: "movements", label: `Movement Ledger (${movements.length})` },
    { id: "transfers", label: `Stock Transfers (${transfers.length})` },
    { id: "valuation", label: "Inventory Valuation" },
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

        {tab === "batches" && canAdjust && (
          <div className="flex flex-wrap items-center gap-2">
            <Button size="sm" variant="secondary" onClick={() => setReorderOpen(true)}>
              Reorder List ({medicines.filter((m) => m.isActive && m.sellableStock <= m.reorderLevel).length})
            </Button>
            <Button size="sm" variant="secondary" onClick={() => setRefCsvOpen(true)}>
              <Database className="h-3.5 w-3.5" />
              Reference CSV
            </Button>
            <Button size="sm" variant="secondary" onClick={() => setQuickScanOpen(true)}>
              <QrCode className="h-3.5 w-3.5" />
              Scan QR / Quick Stock-In
            </Button>
            <Button size="sm" onClick={handleOpenAddBatch}>
              <Plus className="h-3.5 w-3.5" />
              Add Opening Batch
            </Button>
          </div>
        )}
      </div>

      {tab === "batches" && (
        <div className="space-y-3">
          {(() => {
            const sellable = batches.filter(
              (b) =>
                (b.expiryState === "SELLABLE" || b.expiryState === "NEAR_EXPIRY") &&
                b.availableQuantity > 0
            );
            const medCount = new Set(sellable.map((b) => b.medicineId)).size;
            const totalUnits = sellable.reduce((s, b) => s + b.availableQuantity, 0);
            const totalPurchaseMinor = sellable.reduce(
              (s, b) => s + b.availableQuantity * b.purchaseCostMinor,
              0
            );
            const totalSellingMinor = sellable.reduce(
              (s, b) => s + b.availableQuantity * b.sellingPriceMinor,
              0
            );
            const expectedProfitMinor = totalSellingMinor - totalPurchaseMinor;
            return (
              <div className="grid grid-cols-2 gap-2.5 lg:grid-cols-4">
                <Card className="p-3">
                  <div className="text-[11px] font-medium text-ink-muted">
                    Total Medicines in Stock
                  </div>
                  <div className="mt-0.5 font-mono text-base font-bold text-ink">
                    {medCount} Medicines
                  </div>
                  <div className="text-[11px] text-ink-secondary">
                    {totalUnits.toLocaleString()} total units remaining
                  </div>
                </Card>
                <Card className="p-3">
                  <div className="text-[11px] font-medium text-ink-muted">
                    Total Purchase Value (Cost)
                  </div>
                  <div className="mt-0.5 font-mono text-base font-bold text-ink">
                    {formatMoneyMinor(totalPurchaseMinor, currencySymbol)}
                  </div>
                  <div className="text-[11px] text-ink-secondary">
                    Remaining stock at purchase price
                  </div>
                </Card>
                <Card className="p-3">
                  <div className="text-[11px] font-medium text-ink-muted">
                    Total Selling Value (Retail)
                  </div>
                  <div className="mt-0.5 font-mono text-base font-bold text-accent">
                    {formatMoneyMinor(totalSellingMinor, currencySymbol)}
                  </div>
                  <div className="text-[11px] text-ink-secondary">
                    Total value if all stock is sold
                  </div>
                </Card>
                <Card className="p-3">
                  <div className="text-[11px] font-medium text-ink-muted">
                    Expected Profit
                  </div>
                  <div
                    className={`mt-0.5 font-mono text-base font-bold ${
                      expectedProfitMinor >= 0 ? "text-emerald-600" : "text-red-600"
                    }`}
                  >
                    {formatMoneyMinor(expectedProfitMinor, currencySymbol)}
                  </div>
                  <div className="text-[11px] text-ink-secondary">
                    Auto-updates after every daily sale
                  </div>
                </Card>
              </div>
            );
          })()}

          <DataTable
            rows={batches}
            columns={batchCols}
            rowKey={(b) => b.id}
            searchText={batchSearch}
            onSearchChange={setBatchSearch}
            searchPlaceholder="Search medicine, batch #, SKU, barcode..."
            loading={loading}
            error={error}
            emptyMessage="No inventory batches recorded. Add an opening batch or receive stock via Purchases."
            toolbarRight={
              <select
                value={expiryFilter}
                onChange={(e) => setExpiryFilter(e.target.value)}
                className="h-7 rounded border border-border bg-white px-2 text-xs text-ink"
              >
                <option value="ALL">All Batch States</option>
                <option value="SELLABLE">Sellable (incl. Near Expiry)</option>
                <option value="NEAR_EXPIRY">Near Expiry</option>
                <option value="EXPIRED">Expired</option>
                <option value="QUARANTINED">Quarantined</option>
                <option value="WRITTEN_OFF">Written Off</option>
              </select>
            }
            pageSize={12}
          />
        </div>
      )}

      {tab === "adjustments" && (
        <div className="grid grid-cols-1 gap-3 lg:grid-cols-3">
          <Card className="lg:col-span-1">
            <CardHeader
              title="New Stock Adjustment"
              subtitle="Every adjustment records an immutable movement"
            />
            {canAdjust ? (
              <form onSubmit={handleSubmitAdjustment} className="space-y-3 p-3.5">
                {adjErr && (
                  <div className="rounded border border-red-200 bg-red-50 px-2.5 py-1.5 text-xs text-red-700">
                    {adjErr}
                  </div>
                )}

                <Select
                  label="Medicine *"
                  value={adjMedId}
                  onChange={(e) => {
                    setAdjMedId(e.target.value);
                    setAdjBatchId("");
                  }}
                  options={[
                    { value: "", label: "— Select Medicine —" },
                    ...medicines.map((m) => ({
                      value: m.id,
                      label: `${m.name}${m.strength ? ` (${m.strength})` : ""}`,
                    })),
                  ]}
                />

                <Select
                  label="Batch *"
                  value={adjBatchId}
                  onChange={(e) => setAdjBatchId(e.target.value)}
                  options={[
                    { value: "", label: "— Select Batch —" },
                    ...adjBatchesForMed.map((b) => ({
                      value: b.id,
                      label: `${b.batchNumber} (Exp ${b.expiryDate} • Qty ${b.quantityOnHand})`,
                    })),
                  ]}
                />

                {selectedAdjBatch && (
                  <div className="rounded border border-border bg-surface-muted px-2.5 py-1.5 text-2xs text-ink-secondary">
                    Current Quantity: <strong>{selectedAdjBatch.quantityOnHand}</strong> • Status:{" "}
                    <strong>{selectedAdjBatch.expiryState}</strong>
                  </div>
                )}

                <div className="grid grid-cols-2 gap-2">
                  <Input
                    label="Qty Change (+/-) *"
                    type="number"
                    placeholder="-2 or +5"
                    value={adjDelta}
                    onChange={(e) => setAdjDelta(e.target.value)}
                    required
                  />
                  <Select
                    label="Reason Code *"
                    value={adjReasonCode}
                    onChange={(e) => setAdjReasonCode(e.target.value)}
                    options={[
                      { value: "COUNT_VARIANCE", label: "Physical Count Variance" },
                      { value: "DAMAGE", label: "Damaged Goods" },
                      { value: "OPENING_BALANCE", label: "Opening Balance" },
                      { value: "EXPIRY_WRITEOFF", label: "Expiry Write-Off" },
                      { value: "OTHER", label: "Other Authorized Reason" },
                    ]}
                  />
                </div>

                <Textarea
                  label="Mandatory Notes / Reason *"
                  placeholder="Describe why stock is changing..."
                  value={adjNotes}
                  onChange={(e) => setAdjNotes(e.target.value)}
                  rows={2}
                  required
                />

                <Button type="submit" className="w-full" disabled={adjSaving}>
                  {adjSaving ? "Applying..." : "Apply Stock Adjustment"}
                </Button>
              </form>
            ) : (
              <div className="p-4 text-xs text-ink-muted">
                You do not have `inventory.adjust` permission to modify stock quantities.
              </div>
            )}
          </Card>

          <div className="lg:col-span-2">
            <DataTable
              rows={adjustments}
              rowKey={(a) => a.id}
              columns={[
                {
                  key: "no",
                  header: "Adj #",
                  render: (a) => <span className="font-mono text-2xs">{a.adjustmentNo}</span>,
                },
                {
                  key: "med",
                  header: "Medicine / Batch",
                  render: (a) => (
                    <div>
                      <div className="font-medium">{a.medicineName}</div>
                      <div className="font-mono text-2xs text-ink-muted">{a.batchNumber}</div>
                    </div>
                  ),
                },
                {
                  key: "delta",
                  header: "Delta",
                  align: "right",
                  render: (a) => (
                    <Badge tone={a.quantityDelta > 0 ? "green" : "red"}>
                      {a.quantityDelta > 0 ? `+${a.quantityDelta}` : a.quantityDelta}
                    </Badge>
                  ),
                },
                {
                  key: "reason",
                  header: "Reason",
                  render: (a) => (
                    <div className="text-2xs">
                      <div className="font-medium">{a.reasonCode}</div>
                      <div className="text-ink-muted">{a.notes ?? "—"}</div>
                    </div>
                  ),
                },
                {
                  key: "by",
                  header: "User / Time",
                  render: (a) => (
                    <div className="text-2xs text-ink-muted">
                      <div>@{a.createdByUsername}</div>
                      <div>{formatDateTime(a.createdAt, tz)}</div>
                    </div>
                  ),
                },
              ]}
              emptyMessage="No stock adjustments recorded yet."
              pageSize={10}
            />
          </div>
        </div>
      )}

      {tab === "movements" && (
        <DataTable
          rows={movements}
          rowKey={(m) => m.id}
          toolbarRight={
            <select
              value={movTypeFilter}
              onChange={(e) => setMovTypeFilter(e.target.value)}
              className="h-7 rounded border border-border bg-white px-2 text-xs text-ink"
            >
              <option value="">All Movement Types</option>
              <option value="OPENING_STOCK">OPENING_STOCK</option>
              <option value="PURCHASE_RECEIPT">PURCHASE_RECEIPT</option>
              <option value="SALE">SALE</option>
              <option value="SALE_RETURN">SALE_RETURN</option>
              <option value="PURCHASE_RETURN">PURCHASE_RETURN</option>
              <option value="ADJUSTMENT_IN">ADJUSTMENT_IN</option>
              <option value="ADJUSTMENT_OUT">ADJUSTMENT_OUT</option>
              <option value="TRANSFER_IN">TRANSFER_IN</option>
              <option value="TRANSFER_OUT">TRANSFER_OUT</option>
              <option value="EXPIRED_WRITEOFF">EXPIRED_WRITEOFF</option>
            </select>
          }
          columns={[
            {
              key: "time",
              header: "Timestamp",
              render: (m) => (
                <span className="text-2xs text-ink-secondary">
                  {formatDateTime(m.createdAt, tz)}
                </span>
              ),
            },
            {
              key: "med",
              header: "Medicine / Batch",
              render: (m) => (
                <div>
                  <div className="font-medium">{m.medicineName}</div>
                  <div className="font-mono text-2xs text-ink-muted">{m.batchNumber}</div>
                </div>
              ),
            },
            {
              key: "type",
              header: "Type",
              render: (m) => <Badge tone="blue">{m.movementType}</Badge>,
            },
            {
              key: "qty",
              header: "Prev → Delta → After",
              align: "right",
              render: (m) => (
                <span className="font-mono text-2xs">
                  {m.previousQuantity} →{" "}
                  <strong className={m.quantityDelta > 0 ? "text-emerald-700" : "text-red-700"}>
                    {m.quantityDelta > 0 ? `+${m.quantityDelta}` : m.quantityDelta}
                  </strong>{" "}
                  → <strong>{m.balanceAfter}</strong>
                </span>
              ),
            },
            {
              key: "reason",
              header: "Reason / Ref",
              render: (m) => (
                <div className="text-2xs">
                  <div>{m.reason}</div>
                  <div className="font-mono text-ink-muted">
                    {m.referenceType} • @{m.createdByUsername}
                  </div>
                </div>
              ),
            },
          ]}
          emptyMessage="No stock movements recorded yet."
          pageSize={15}
        />
      )}

      {tab === "transfers" && (
        <div className="space-y-2.5">
          {branches.length < 2 ? (
            <Card className="p-5 text-center">
              <ArrowLeftRight className="mx-auto h-6 w-6 text-ink-muted" />
              <div className="mt-2 text-xs font-semibold text-ink">
                Single-Branch Installation
              </div>
              <p className="mt-1 text-2xs text-ink-muted">
                Only one active branch ({branches[0]?.name ?? "Main Branch"}) is configured. Branch stock transfers require at least one additional destination branch.
              </p>
            </Card>
          ) : (
            <DataTable
              rows={transfers}
              rowKey={(t) => t.id}
              toolbarRight={
                canTransfer && (
                  <Button
                    size="sm"
                    onClick={() => {
                      setTrfFrom(branches[0]?.id ?? "");
                      setTrfTo(branches[1]?.id ?? "");
                      setTrfBatchId(batches[0]?.id ?? "");
                      setTrfQty("1");
                      setTrfNotes("");
                      setTrfErr(null);
                      setTrfOpen(true);
                    }}
                  >
                    <Plus className="h-3.5 w-3.5" />
                    New Transfer
                  </Button>
                )
              }
              columns={[
                {
                  key: "no",
                  header: "Transfer #",
                  render: (t) => <span className="font-mono font-medium">{t.transferNo}</span>,
                },
                {
                  key: "route",
                  header: "From → To",
                  render: (t) => `${t.fromBranchName} → ${t.toBranchName}`,
                },
                {
                  key: "items",
                  header: "Items",
                  render: (t) =>
                    t.items
                      .map((i) => `${i.medicineName} (${i.batchNumber}) ×${i.quantity}`)
                      .join(", "),
                },
                {
                  key: "status",
                  header: "Status",
                  render: (t) => <Badge tone="blue">{t.status}</Badge>,
                },
                {
                  key: "actions",
                  header: "Workflow",
                  align: "right",
                  render: (t) => (
                    <div className="inline-flex items-center gap-1">
                      {t.status === "DRAFT" && canTransfer && (
                        <Button
                          size="sm"
                          variant="secondary"
                          onClick={() => void handleTransitionTransfer(t.id, "APPROVE")}
                        >
                          Approve
                        </Button>
                      )}
                      {t.status === "APPROVED" && canTransfer && (
                        <Button
                          size="sm"
                          onClick={() => void handleTransitionTransfer(t.id, "DISPATCH")}
                        >
                          Dispatch
                        </Button>
                      )}
                      {t.status === "IN_TRANSIT" && canTransfer && (
                        <Button
                          size="sm"
                          onClick={() => void handleTransitionTransfer(t.id, "RECEIVE")}
                        >
                          Receive
                        </Button>
                      )}
                      {["DRAFT", "APPROVED", "IN_TRANSIT"].includes(t.status) && canTransfer && (
                        <Button
                          size="sm"
                          variant="ghost"
                          onClick={() => void handleTransitionTransfer(t.id, "CANCEL")}
                        >
                          Cancel
                        </Button>
                      )}
                    </div>
                  ),
                },
              ]}
              emptyMessage="No stock transfers created yet."
              pageSize={10}
            />
          )}
        </div>
      )}

      {tab === "valuation" && valuation && (
        <div className="space-y-3">
          <div className="grid grid-cols-2 gap-2.5 lg:grid-cols-4">
            <Card className="p-3">
              <div className="text-2xs text-ink-muted">Sellable Cost Valuation</div>
              <div className="mt-1 font-mono text-sm font-semibold text-ink">
                {formatMoneyMinor(valuation.totalSellableCostMinor, currencySymbol)}
              </div>
              <div className="text-2xs text-ink-secondary">
                {valuation.totalSellableQty} sellable units
              </div>
            </Card>
            <Card className="p-3">
              <div className="text-2xs text-ink-muted">
                Near Expiry ({valuation.warningDays}d)
              </div>
              <div className="mt-1 font-mono text-sm font-semibold text-amber-700">
                {formatMoneyMinor(valuation.nearExpiryCostMinor, currencySymbol)}
              </div>
              <div className="text-2xs text-ink-secondary">{valuation.nearExpiryQty} units</div>
            </Card>
            <Card className="p-3">
              <div className="text-2xs text-ink-muted">Expired Cost Value</div>
              <div className="mt-1 font-mono text-sm font-semibold text-red-700">
                {formatMoneyMinor(valuation.expiredCostMinor, currencySymbol)}
              </div>
              <div className="text-2xs text-ink-secondary">{valuation.expiredQty} units</div>
            </Card>
            <Card className="p-3">
              <div className="text-2xs text-ink-muted">Quarantined Cost Value</div>
              <div className="mt-1 font-mono text-sm font-semibold text-ink">
                {formatMoneyMinor(valuation.quarantinedCostMinor, currencySymbol)}
              </div>
              <div className="text-2xs text-ink-secondary">{valuation.quarantinedQty} units</div>
            </Card>
          </div>

          <div className="grid grid-cols-1 gap-3 lg:grid-cols-2">
            <DataTable
              rows={valuation.medicineBreakdown}
              rowKey={(r) => r.medicineId}
              columns={[
                { key: "med", header: "Medicine", render: (r) => r.medicineName },
                {
                  key: "qty",
                  header: "Sellable Qty",
                  align: "right",
                  render: (r) => r.sellableQty,
                },
                {
                  key: "val",
                  header: "Sellable Cost",
                  align: "right",
                  render: (r) => formatMoneyMinor(r.sellableCostMinor, currencySymbol),
                },
                {
                  key: "exp",
                  header: "Expired Cost",
                  align: "right",
                  render: (r) => formatMoneyMinor(r.expiredCostMinor, currencySymbol),
                },
              ]}
              emptyMessage="No inventory batches to value."
              pageSize={10}
            />

            <DataTable
              rows={valuation.categoryBreakdown}
              rowKey={(r) => r.categoryName}
              columns={[
                { key: "cat", header: "Category", render: (r) => r.categoryName },
                {
                  key: "qty",
                  header: "Sellable Qty",
                  align: "right",
                  render: (r) => r.sellableQty,
                },
                {
                  key: "val",
                  header: "Sellable Cost",
                  align: "right",
                  render: (r) => formatMoneyMinor(r.sellableCostMinor, currencySymbol),
                },
                {
                  key: "quar",
                  header: "Quarantined Cost",
                  align: "right",
                  render: (r) => formatMoneyMinor(r.quarantinedCostMinor, currencySymbol),
                },
              ]}
              emptyMessage="No category valuation rows."
              pageSize={10}
            />
          </div>
        </div>
      )}

      {/* Add Opening Batch Dialog */}
      <Dialog
        open={addBatchOpen}
        title="Add Opening / Manual Batch"
        subtitle="Creates batch record + OPENING_STOCK movement atomically"
        onClose={() => setAddBatchOpen(false)}
      >
        <form onSubmit={handleCreateBatch} className="space-y-3">
          {bErr && (
            <div className="rounded border border-red-200 bg-red-50 px-3 py-1.5 text-xs text-red-700">
              {bErr}
            </div>
          )}

          <Select
            label="Medicine *"
            value={bMedId}
            onChange={(e) => {
              const id = e.target.value;
              setBMedId(id);
              const m = medicines.find((item) => item.id === id);
              if (m) {
                const pack = Math.max(1, m.packSize ?? 1);
                setBCost(minorToInputString(m.defaultPurchasePriceMinor * pack));
                setBSell(minorToInputString(m.defaultSellingPriceMinor * pack));
              }
            }}
            options={medicines.map((m) => ({
              value: m.id,
              label: `${m.name}${m.strength ? ` (${m.strength})` : ""}`,
            }))}
          />

          <div className="grid grid-cols-2 gap-2.5">
            <Input
              label="Batch Number *"
              value={bNumber}
              onChange={(e) => setBNumber(e.target.value)}
              required
            />
            <Input
              label="Full Boxes"
              type="number"
              min={0}
              value={bQty}
              onChange={(e) => setBQty(e.target.value)}
            />
            <Input
              label="Loose Strips (Khuli Patti)"
              type="number"
              min={0}
              value={bLooseStrips}
              onChange={(e) => setBLooseStrips(e.target.value)}
            />
            <Input
              label="Loose Tablets / Caps"
              type="number"
              min={0}
              value={bLooseUnits}
              onChange={(e) => setBLooseUnits(e.target.value)}
            />
            <Input
              label="Manufacturing Date"
              type="date"
              value={bMfgDate}
              onChange={(e) => setBMfgDate(e.target.value)}
            />
            <Input
              label="Expiry Date *"
              type="date"
              value={bExpDate}
              onChange={(e) => setBExpDate(e.target.value)}
              required
            />
            <Input
              label={`Box / Pack Purchase Cost (${currencySymbol}) *`}
              value={bCost}
              onChange={(e) => {
                setBCost(e.target.value);
                setBSupplierDiscPct("");
              }}
              required
            />
            <Input
              label={`Box / Pack Selling Price (MRP) (${currencySymbol}) *`}
              value={bSell}
              onChange={(e) => {
                const nextSell = e.target.value;
                setBSell(nextSell);
                const pct = Number.parseFloat(bSupplierDiscPct);
                const sellNum = Number.parseFloat(nextSell);
                if (Number.isFinite(pct) && pct > 0 && pct <= 100 && Number.isFinite(sellNum) && sellNum >= 0) {
                  setBCost((sellNum * (1 - pct / 100)).toFixed(2));
                }
              }}
              required
            />
          </div>

          <div className="flex flex-wrap items-center justify-between gap-2 rounded border border-border bg-surface-muted px-2.5 py-1.5 text-xs">
            <div className="flex flex-wrap items-center gap-1.5">
              <span className="font-medium text-ink">Supplier Discount %:</span>
              {[10, 12, 14.5, 15, 20].map((pct) => {
                const active = Number.parseFloat(bSupplierDiscPct) === pct;
                return (
                  <button
                    key={pct}
                    type="button"
                    onClick={() => {
                      setBSupplierDiscPct(String(pct));
                      const sellNum = Number.parseFloat(bSell) || 0;
                      setBCost((sellNum * (1 - pct / 100)).toFixed(2));
                    }}
                    className={`rounded border px-2 py-0.5 font-mono text-[11px] font-medium ${
                      active
                        ? "border-accent bg-accent text-white"
                        : "border-border bg-white text-ink-secondary hover:text-ink"
                    }`}
                  >
                    {pct}%
                  </button>
                );
              })}
              <input
                type="number"
                min={0}
                max={100}
                step="0.5"
                placeholder="Custom %"
                value={bSupplierDiscPct}
                onChange={(e) => {
                  const v = e.target.value;
                  setBSupplierDiscPct(v);
                  const pct = Number.parseFloat(v);
                  const sellNum = Number.parseFloat(bSell) || 0;
                  if (Number.isFinite(pct) && pct >= 0 && pct <= 100) {
                    setBCost((sellNum * (1 - pct / 100)).toFixed(2));
                  }
                }}
                className="h-6 w-20 rounded border border-border bg-white px-1.5 text-right font-mono text-xs text-ink"
              />
              <span className="text-ink-muted">%</span>
            </div>
            <span className="text-[11px] text-ink-muted">
              Internal Purchase Cost only (bill prints MRP)
            </span>
          </div>

          {(() => {
            const med = medicines.find((m) => m.id === bMedId);
            const medPack = Math.max(1, med?.packSize ?? 1);
            if (medPack <= 1) return null;
            const q = Math.max(0, Number.parseInt(bQty, 10) || 0);
            const sell = Number.parseFloat(bSell) || 0;
            return (
              <div className="flex items-center justify-between gap-2 rounded border border-border bg-surface-muted px-3 py-2 text-xs text-ink-muted">
                <span>Total stock to add (sell by Box, Strip, or Tablet/Capsule at POS):</span>
                <span className="shrink-0 font-mono text-[11px] font-medium text-ink">
                  {q} × {medPack} = {q * medPack} ({(sell / medPack).toFixed(2)}/unit)
                </span>
              </div>
            );
          })()}

          <Input
            label="Notes / Reason"
            value={bNotes}
            onChange={(e) => setBNotes(e.target.value)}
            placeholder="Opening stock balance"
          />

          <div className="flex justify-end gap-2 border-t border-border pt-3">
            <Button variant="secondary" size="sm" onClick={() => setAddBatchOpen(false)}>
              Cancel
            </Button>
            <Button type="submit" size="sm">
              Create Batch
            </Button>
          </div>
        </form>
      </Dialog>

      {/* Edit Batch Metadata / Price */}
      <Dialog
        open={Boolean(editBatch)}
        title={editBatch ? `Edit Batch ${editBatch.batchNumber}` : ""}
        subtitle="Batch quantity can only be changed through Stock Adjustments or Purchases/Sales"
        onClose={() => setEditBatch(null)}
      >
        <form onSubmit={handleSaveBatchEdit} className="space-y-3">
          {ebErr && (
            <div className="rounded border border-red-200 bg-red-50 px-3 py-1.5 text-xs text-red-700">
              {ebErr}
            </div>
          )}
          <Input
            label="Manufacturing Date"
            type="date"
            value={ebMfgDate}
            onChange={(e) => setEbMfgDate(e.target.value)}
          />
          <Input
            label={`Selling Price (${currencySymbol}) *`}
            value={ebSell}
            onChange={(e) => setEbSell(e.target.value)}
            required
          />
          <div className="flex justify-end gap-2 border-t border-border pt-3">
            <Button variant="secondary" size="sm" onClick={() => setEditBatch(null)}>
              Cancel
            </Button>
            <Button type="submit" size="sm">
              Save Changes
            </Button>
          </div>
        </form>
      </Dialog>

      {/* Create Transfer Dialog */}
      <Dialog
        open={trfOpen}
        title="New Branch Stock Transfer"
        onClose={() => setTrfOpen(false)}
      >
        <form onSubmit={handleCreateTransfer} className="space-y-3">
          {trfErr && (
            <div className="rounded border border-red-200 bg-red-50 px-3 py-1.5 text-xs text-red-700">
              {trfErr}
            </div>
          )}
          <div className="grid grid-cols-2 gap-2.5">
            <Select
              label="From Branch"
              value={trfFrom}
              onChange={(e) => setTrfFrom(e.target.value)}
              options={branches.map((br) => ({ value: br.id, label: br.name }))}
            />
            <Select
              label="To Branch"
              value={trfTo}
              onChange={(e) => setTrfTo(e.target.value)}
              options={branches.map((br) => ({ value: br.id, label: br.name }))}
            />
          </div>
          <Select
            label="Batch"
            value={trfBatchId}
            onChange={(e) => setTrfBatchId(e.target.value)}
            options={batches
              .filter((b) => b.branchId === trfFrom && b.availableQuantity > 0)
              .map((b) => ({
                value: b.id,
                label: `${b.medicineName} — ${b.batchNumber} (Avail ${b.availableQuantity})`,
              }))}
          />
          <Input
            label="Quantity *"
            type="number"
            min={1}
            value={trfQty}
            onChange={(e) => setTrfQty(e.target.value)}
            required
          />
          <Textarea
            label="Notes"
            value={trfNotes}
            onChange={(e) => setTrfNotes(e.target.value)}
            rows={2}
          />
          <div className="flex justify-end gap-2 border-t border-border pt-3">
            <Button variant="secondary" size="sm" onClick={() => setTrfOpen(false)}>
              Cancel
            </Button>
            <Button type="submit" size="sm">
              Create Draft Transfer
            </Button>
          </div>
        </form>
      </Dialog>
      <QuickScanStockInDialog
        open={quickScanOpen}
        medicines={medicines}
        onClose={() => setQuickScanOpen(false)}
        onSaved={loadAll}
      />
      <ReferenceCsvDialog
        open={refCsvOpen}
        onClose={() => setRefCsvOpen(false)}
      />

      <Dialog
        open={reorderOpen}
        title="Low-Stock & Reorder List"
        subtitle="Medicines at or below reorder level — copy for WhatsApp or print for supplier"
        onClose={() => setReorderOpen(false)}
        widthClass="max-w-2xl"
      >
        {(() => {
          const lowMeds = medicines.filter((m) => m.isActive && m.sellableStock <= m.reorderLevel);
          const buildText = () => {
            const lines = ["*Medicine Reorder List*", ""];
            lowMeds.forEach((m, idx) => {
              const pack = Math.max(1, m.packSize || 1);
              const suggestedBoxes = Math.max(5, Math.ceil((m.reorderLevel * 2 - m.sellableStock) / pack));
              lines.push(
                `${idx + 1}. ${m.name}${m.strength ? ` (${m.strength})` : ""} — Stock: ${m.sellableStock}, Order: ${suggestedBoxes} Box(es)`
              );
            });
            return lines.join("\n");
          };
          return (
            <div className="space-y-3 text-xs">
              {lowMeds.length === 0 ? (
                <div className="rounded border border-border bg-surface-muted p-4 text-center text-ink-muted">
                  All active medicines are above their reorder level.
                </div>
              ) : (
                <div className="max-h-[55vh] overflow-y-auto rounded border border-border">
                  <table className="w-full border-collapse text-left">
                    <thead className="bg-surface-muted text-[11px] uppercase text-ink-muted">
                      <tr>
                        <th className="px-3 py-2">Medicine</th>
                        <th className="px-3 py-2 text-right">Current Stock</th>
                        <th className="px-3 py-2 text-right">Reorder Level</th>
                        <th className="px-3 py-2 text-right">Suggested Order</th>
                      </tr>
                    </thead>
                    <tbody className="divide-y divide-border">
                      {lowMeds.map((m) => {
                        const pack = Math.max(1, m.packSize || 1);
                        const suggestedBoxes = Math.max(5, Math.ceil((m.reorderLevel * 2 - m.sellableStock) / pack));
                        return (
                          <tr key={m.id}>
                            <td className="px-3 py-2 font-medium text-ink">
                              {m.name} {m.strength ? `· ${m.strength}` : ""}
                            </td>
                            <td className="px-3 py-2 text-right font-mono text-red-600 font-semibold">
                              {m.sellableStock}
                            </td>
                            <td className="px-3 py-2 text-right font-mono text-ink-muted">
                              {m.reorderLevel}
                            </td>
                            <td className="px-3 py-2 text-right font-mono font-semibold text-accent">
                              {suggestedBoxes} Box(es)
                            </td>
                          </tr>
                        );
                      })}
                    </tbody>
                  </table>
                </div>
              )}
              <div className="flex justify-end gap-2 border-t border-border pt-2">
                <Button
                  type="button"
                  size="sm"
                  variant="secondary"
                  disabled={lowMeds.length === 0}
                  onClick={() => {
                    void navigator.clipboard.writeText(buildText());
                    notify({ tone: "success", title: "Copied for WhatsApp", message: `${lowMeds.length} items copied to clipboard.` });
                  }}
                >
                  Copy for WhatsApp
                </Button>
                <Button
                  type="button"
                  size="sm"
                  disabled={lowMeds.length === 0}
                  onClick={() => window.print()}
                >
                  Print List
                </Button>
              </div>
            </div>
          );
        })()}
      </Dialog>
    </div>
  );
}
