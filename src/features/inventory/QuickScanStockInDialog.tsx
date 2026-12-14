import { useEffect, useMemo, useState, type FormEvent } from "react";
import { QrCode, Search, Sparkles } from "lucide-react";
import { Badge } from "@/components/ui/Badge";
import { Button } from "@/components/ui/Button";
import { Dialog } from "@/components/ui/Dialog";
import { Input } from "@/components/ui/Input";
import { Select } from "@/components/ui/Select";
import { useToast } from "@/components/ui/Toast";
import { parseMoneyToMinor } from "@/lib/format";
import { inventoryApi, IpcError, medicineApi, referenceApi, taxonomyApi } from "@/lib/ipc";
import {
  parseMedicineScanPayload,
  searchOfflineMedicineTemplates,
  type MedicineTemplateMatch,
} from "@/lib/medicineQrParser";
import type { Category, Medicine } from "@/types/inventory";

export function QuickScanStockInDialog({
  open,
  medicines,
  onClose,
  onSaved,
}: {
  open: boolean;
  medicines: Medicine[];
  onClose: () => void;
  onSaved: () => Promise<void>;
}) {
  const { notify } = useToast();

  const [scanText, setScanText] = useState("");
  const [nameQuery, setNameQuery] = useState("");
  const [existingMedId, setExistingMedId] = useState<string | null>(null);

  const [name, setName] = useState("");
  const [brandName, setBrandName] = useState("");
  const [categoryName, setCategoryName] = useState("General");
  const [dosageForm, setDosageForm] = useState("Tablet");
  const [strength, setStrength] = useState("");
  const [stripsPerBox, setStripsPerBox] = useState("1");
  const [tabletsPerStrip, setTabletsPerStrip] = useState("10");
  const [packSize, setPackSize] = useState("10");
  const [barcode, setBarcode] = useState("");
  const [rackLocation, setRackLocation] = useState("");
  const [prescriptionType, setPrescriptionType] = useState<"OTC" | "RX" | "CONTROLLED">("OTC");

  const [batchNumber, setBatchNumber] = useState("");
  const [mfgDate, setMfgDate] = useState("");
  const [expiryDate, setExpiryDate] = useState("");
  const [purchasePrice, setPurchasePrice] = useState("0.00");
  const [sellingPrice, setSellingPrice] = useState("0.00");
  const [supplierDiscountPct, setSupplierDiscountPct] = useState("");
  const [quantity, setQuantity] = useState("1");
  const [looseStrips, setLooseStrips] = useState("0");
  const [looseUnits, setLooseUnits] = useState("0");
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [refCsvMatches, setRefCsvMatches] = useState<MedicineTemplateMatch[]>([]);

  useEffect(() => {
    const q = nameQuery.trim();
    if (!q) return;
    let cancelled = false;
    void referenceApi
      .search(q)
      .then((rows) => {
        if (cancelled) return;
        setRefCsvMatches(
          rows.map((r) => ({
            source: "REFERENCE_CSV" as const,
            name: r.name,
            brandName: r.brandName ?? undefined,
            genericName: r.genericName ?? undefined,
            categoryName: r.categoryName ?? "General",
            dosageForm: r.dosageForm ?? "Tablet",
            strength: r.strength ?? "",
            packSize: r.packSize || 1,
            stripsPerBox: r.stripsPerBox || 1,
            tabletsPerStrip: r.tabletsPerStrip || r.packSize || 1,
            barcode: r.barcode ?? undefined,
            defaultPurchasePrice: (r.defaultPurchasePriceMinor / 100).toFixed(2),
            defaultSellingPrice: (r.defaultSellingPriceMinor / 100).toFixed(2),
            prescriptionType:
              r.prescriptionType === "RX" || r.prescriptionType === "CONTROLLED"
                ? r.prescriptionType
                : "OTC",
          }))
        );
      })
      .catch(() => {
        if (!cancelled) setRefCsvMatches([]);
      });
    return () => {
      cancelled = true;
    };
  }, [nameQuery]);

  const nameMatches = useMemo(() => {
    const localAndBuiltIn = searchOfflineMedicineTemplates(nameQuery, medicines);
    if (!nameQuery.trim()) return [];
    const local = localAndBuiltIn.filter((m) => m.source === "LOCAL_CATALOG");
    const seen = new Set(local.map((m) => m.name.toLowerCase()));
    const csvFiltered = refCsvMatches.filter((m) => !seen.has(m.name.toLowerCase()));
    csvFiltered.forEach((m) => seen.add(m.name.toLowerCase()));
    const builtIn = localAndBuiltIn.filter(
      (m) => m.source === "OFFLINE_REFERENCE" && !seen.has(m.name.toLowerCase())
    );
    return [...local, ...csvFiltered, ...builtIn];
  }, [medicines, nameQuery, refCsvMatches]);

  const applyTemplate = (tpl: MedicineTemplateMatch) => {
    setExistingMedId(tpl.existingMedicineId ?? null);
    setName(tpl.name);
    setBrandName(tpl.brandName ?? tpl.name);
    setCategoryName(tpl.categoryName);
    setDosageForm(tpl.dosageForm);
    setStrength(tpl.strength);
    const s = Math.max(1, tpl.stripsPerBox ?? 1);
    const t = Math.max(1, tpl.tabletsPerStrip ?? (tpl.packSize || 1));
    setStripsPerBox(String(s));
    setTabletsPerStrip(String(t));
    setPackSize(String(s * t));
    if (tpl.barcode) setBarcode(tpl.barcode);
    setPurchasePrice(tpl.defaultPurchasePrice);
    setSellingPrice(tpl.defaultSellingPrice);
    setPrescriptionType(tpl.prescriptionType);
    setNameQuery("");
    notify({
      tone: "info",
      title: `Auto-filled ${tpl.name}`,
      message:
        tpl.source === "LOCAL_CATALOG"
          ? "Loaded from your shop catalog"
          : tpl.source === "REFERENCE_CSV"
            ? "Loaded from uploaded Reference CSV"
            : "Loaded from offline medicine reference",
    });
  };

  const handleScanApply = async (e?: FormEvent) => {
    e?.preventDefault();
    const parsed = parseMedicineScanPayload(scanText);
    if (!parsed.raw) return;

    if (parsed.barcode) {
      setBarcode(parsed.barcode);
      const localMatch = searchOfflineMedicineTemplates(parsed.barcode, medicines).find(
        (m) => m.source === "LOCAL_CATALOG"
      );
      if (localMatch) {
        applyTemplate(localMatch);
      } else {
        let csvMatchApplied = false;
        try {
          const csvRows = await referenceApi.search(parsed.barcode);
          const first = csvRows[0];
          if (first) {
            applyTemplate({
              source: "REFERENCE_CSV",
              name: first.name,
              brandName: first.brandName ?? undefined,
              genericName: first.genericName ?? undefined,
              categoryName: first.categoryName ?? "General",
              dosageForm: first.dosageForm ?? "Tablet",
              strength: first.strength ?? "",
              packSize: first.packSize || 1,
              stripsPerBox: first.stripsPerBox || 1,
              tabletsPerStrip: first.tabletsPerStrip || first.packSize || 1,
              barcode: first.barcode ?? parsed.barcode,
              defaultPurchasePrice: (first.defaultPurchasePriceMinor / 100).toFixed(2),
              defaultSellingPrice: (first.defaultSellingPriceMinor / 100).toFixed(2),
              prescriptionType:
                first.prescriptionType === "RX" || first.prescriptionType === "CONTROLLED"
                  ? first.prescriptionType
                  : "OTC",
            });
            csvMatchApplied = true;
          }
        } catch {
          // ignore
        }
        if (!csvMatchApplied && !parsed.name) {
          const alphaTokens = (parsed.raw.match(/[A-Za-z]{5,}/g) ?? [])
            .map((t) => t.replace(/(TAB|CAP|SYP|INJ)$/i, ""))
            .filter((t) => t.length >= 5 && !/^rs$/i.test(t));
          for (const tok of alphaTokens) {
            for (const q of [tok, tok.slice(0, 7)]) {
              if (q.length < 5) continue;
              try {
                const rows = await referenceApi.search(q);
                const first = rows[0];
                if (first) {
                  applyTemplate({
                    source: "REFERENCE_CSV",
                    name: first.name,
                    brandName: first.brandName ?? undefined,
                    genericName: first.genericName ?? undefined,
                    categoryName: first.categoryName ?? "General",
                    dosageForm: first.dosageForm ?? "Tablet",
                    strength: first.strength ?? "",
                    packSize: first.packSize || 1,
                    stripsPerBox: first.stripsPerBox || 1,
                    tabletsPerStrip: first.tabletsPerStrip || first.packSize || 1,
                    barcode: first.barcode ?? parsed.barcode,
                    defaultPurchasePrice: (first.defaultPurchasePriceMinor / 100).toFixed(2),
                    defaultSellingPrice: (first.defaultSellingPriceMinor / 100).toFixed(2),
                    prescriptionType:
                      first.prescriptionType === "RX" || first.prescriptionType === "CONTROLLED"
                        ? first.prescriptionType
                        : "OTC",
                  });
                  csvMatchApplied = true;
                  break;
                }
              } catch {
                // ignore
              }
            }
            if (csvMatchApplied) break;
          }
        }
        if (!csvMatchApplied) {
          const builtIn = searchOfflineMedicineTemplates(parsed.barcode, medicines)[0];
          if (builtIn) applyTemplate(builtIn);
        }
      }
    }
    if (!parsed.sellingPrice) {
      const mrpMatch = parsed.raw.match(/(?:MRP|Rs|PKR|Price)\s*[:.=]?\s*(\d+(?:\.\d{1,2})?)/i);
      if (mrpMatch?.[1]) {
        setSellingPrice(mrpMatch[1]);
      }
    }
    if (parsed.name) setName(parsed.name);
    if (parsed.brandName) setBrandName(parsed.brandName);
    if (parsed.categoryName) setCategoryName(parsed.categoryName);
    if (parsed.dosageForm) setDosageForm(parsed.dosageForm);
    if (parsed.strength) setStrength(parsed.strength);
    if (parsed.packSize) {
      const s = Math.max(1, parsed.stripsPerBox ?? 1);
      const t = Math.max(1, parsed.tabletsPerStrip ?? parsed.packSize);
      setStripsPerBox(String(s));
      setTabletsPerStrip(String(t));
      setPackSize(String(s * t));
    }
    if (parsed.batchNumber) setBatchNumber(parsed.batchNumber);
    if (parsed.expiryDate) setExpiryDate(parsed.expiryDate);
    if (parsed.manufacturingDate) setMfgDate(parsed.manufacturingDate);
    if (parsed.purchasePrice) setPurchasePrice(parsed.purchasePrice);
    if (parsed.sellingPrice) setSellingPrice(parsed.sellingPrice);
    if (parsed.quantity) setQuantity(String(parsed.quantity));

    notify({
      tone: "success",
      title: `Scanned (${parsed.format})`,
      message: "Fields auto-filled from scan payload. Review and click Save Stock.",
    });
  };

  const handleSave = async (e: FormEvent) => {
    e.preventDefault();
    setError(null);
    if (name.trim().length < 2) {
      setError("Medicine name is required.");
      return;
    }
    if (!batchNumber.trim() || !expiryDate) {
      setError("Batch number and expiry date are required.");
      return;
    }
    const qtyBoxes = Math.max(0, Number.parseInt(quantity, 10) || 0);
    const qtyLooseStrips = Math.max(0, Number.parseInt(looseStrips, 10) || 0);
    const qtyLooseUnits = Math.max(0, Number.parseInt(looseUnits, 10) || 0);
    const parsedStripsCheck = Math.max(1, Number.parseInt(stripsPerBox, 10) || 1);
    const parsedTabsCheck = Math.max(1, Number.parseInt(tabletsPerStrip, 10) || 1);
    const totalCheck =
      qtyBoxes * parsedStripsCheck * parsedTabsCheck +
      qtyLooseStrips * parsedTabsCheck +
      qtyLooseUnits;
    if (totalCheck <= 0) {
      setError("Enter at least 1 Full Box, Loose Strip, or Loose Tablet/Unit.");
      return;
    }

    setSaving(true);
    try {
      const parsedStrips = Math.max(1, Number.parseInt(stripsPerBox, 10) || 1);
      const parsedTabsPerStrip = Math.max(1, Number.parseInt(tabletsPerStrip, 10) || 1);
      const parsedPackSize = parsedStrips * parsedTabsPerStrip;
      const rawCostMinor = parseMoneyToMinor(purchasePrice);
      const rawSellMinor = parseMoneyToMinor(sellingPrice);
      if (rawCostMinor === null || rawSellMinor === null) {
        setError("Enter valid numeric purchase and selling prices.");
        setSaving(false);
        return;
      }
      const effectiveQty =
        qtyBoxes * parsedPackSize + qtyLooseStrips * parsedTabsPerStrip + qtyLooseUnits;
      const qty = qtyBoxes;
      const costMinor = Math.round(rawCostMinor / parsedPackSize);
      const sellMinor = Math.round(rawSellMinor / parsedPackSize);
      let medicineId = existingMedId;

      // Resolve or create category offline
      let categoryId: string | undefined;
      const catTrim = categoryName.trim();
      if (catTrim) {
        const cats: Category[] = await taxonomyApi.listCategories();
        const found = cats.find((c) => c.name.toLowerCase() === catTrim.toLowerCase());
        if (found) {
          categoryId = found.id;
        } else {
          const createdCat = await taxonomyApi.upsertCategory({
            name: catTrim,
            isActive: true,
          });
          categoryId = createdCat.id;
        }
      }

      const savedMed = await medicineApi.upsert({
        id: medicineId ?? undefined,
        name: name.trim(),
        brandName: brandName.trim() || undefined,
        categoryId,
        dosageForm: dosageForm.trim() || undefined,
        strength: strength.trim() || undefined,
        packSize: parsedPackSize,
        stripsPerBox: parsedStrips,
        tabletsPerStrip: parsedTabsPerStrip,
        barcode: barcode.trim() || undefined,
        rackLocation: rackLocation.trim() || undefined,
        defaultPurchasePriceMinor: costMinor,
        defaultSellingPriceMinor: sellMinor,
        reorderLevel: 10,
        prescriptionType,
        isActive: true,
      });
      medicineId = savedMed.id;

      const existingBatches = await inventoryApi.listBatches({ medicineId });
      const matchingBatch = existingBatches.find(
        (b) =>
          b.batchNumber.trim().toLowerCase() === batchNumber.trim().toLowerCase() &&
          b.expiryDate === expiryDate
      );

      if (matchingBatch) {
        await inventoryApi.createAdjustment({
          medicineId,
          batchId: matchingBatch.id,
          quantityDelta: effectiveQty,
          reasonCode: "OPENING_BALANCE",
          notes:
            parsedPackSize > 1
              ? `Restocked via Quick Stock-In (+${qty} Box × ${parsedPackSize} = +${effectiveQty} units)`
              : `Restocked via Quick QR / Auto-Fill Stock-In (+${effectiveQty} units)`,
        });
        await inventoryApi.updateBatch({
          batchId: matchingBatch.id,
          manufacturingDate: mfgDate || undefined,
          sellingPriceMinor: sellMinor,
        });
        notify({
          tone: "success",
          title: "Existing Batch Restocked",
          message: `Added +${effectiveQty} units to ${name.trim()} (Batch ${batchNumber.trim()}).`,
        });
      } else {
        await inventoryApi.createBatch({
          medicineId,
          batchNumber: batchNumber.trim(),
          manufacturingDate: mfgDate || undefined,
          expiryDate,
          purchaseCostMinor: costMinor,
          sellingPriceMinor: sellMinor,
          initialQuantity: effectiveQty,
          notes:
            parsedPackSize > 1
              ? `Added via Quick Stock-In (${qty} Box × ${parsedPackSize} = ${effectiveQty} units)`
              : "Added via Quick QR / Auto-Fill Stock-In",
        });

        notify({
          tone: "success",
          title: "Stock Saved",
          message: `${name.trim()} (Batch ${batchNumber.trim()}, Qty ${effectiveQty}) added to inventory.`,
        });
      }
      setScanText("");
      setBatchNumber("");
      setExpiryDate("");
      setQuantity("1");
      setLooseStrips("0");
      setLooseUnits("0");
      await onSaved();
      onClose();
    } catch (err) {
      setError(err instanceof IpcError ? err.message : "Failed to save scanned stock.");
    } finally {
      setSaving(false);
    }
  };

  return (
    <Dialog
      open={open}
      onClose={onClose}
      title="Scan QR / 1-Click Auto-Fill Stock-In"
      subtitle="Scan medicine pack QR/GS1/barcode or search medicine name for 1-click auto-fill."
      widthClass="max-w-2xl"
    >
      <div className="space-y-3">
        {/* 1. QR / GS1 / Barcode Scan Input */}
        <form onSubmit={handleScanApply} className="rounded border border-border bg-surface-muted p-2.5">
          <div className="mb-1 flex items-center justify-between text-xs font-semibold text-ink">
            <span className="flex items-center gap-1.5">
              <QrCode className="h-3.5 w-3.5 text-accent" />
              1. Scan Back-Side QR / GS1 DataMatrix / Barcode
            </span>
            <Badge tone="neutral">Supports GS1, JSON, Key=Val, EAN</Badge>
          </div>
          <div className="flex gap-2">
            <input
              type="text"
              value={scanText}
              onChange={(e) => setScanText(e.target.value)}
              placeholder="Scan QR/barcode here & press Enter (e.g. (01)08901001001(17)270630(10)B102)"
              className="h-8 flex-1 rounded border border-border bg-white px-2.5 font-mono text-xs text-ink"
              autoFocus
            />
            <Button type="submit" size="sm" variant="secondary">
              Parse Scan
            </Button>
          </div>
        </form>

        {/* 2. 1-Click Medicine Name Auto-Fill Search */}
        <div className="rounded border border-border bg-white p-2.5">
          <div className="mb-1 flex items-center gap-1.5 text-xs font-semibold text-ink">
            <Search className="h-3.5 w-3.5 text-accent" />
            2. Or Search Medicine Name (1-Click Auto-Fill)
          </div>
          <input
            type="text"
            value={nameQuery}
            onChange={(e) => setNameQuery(e.target.value)}
            placeholder="Type medicine or generic name (e.g. Panadol, Augmentin, Risek)..."
            className="h-8 w-full rounded border border-border px-2.5 text-xs text-ink"
          />
          {nameMatches.length > 0 && (
            <div className="mt-2 max-h-36 space-y-1 overflow-y-auto">
              {nameMatches.map((m) => (
                <button
                  key={`${m.source}-${m.name}`}
                  type="button"
                  onClick={() => applyTemplate(m)}
                  className="flex w-full items-center justify-between rounded border border-border bg-surface-muted px-2.5 py-1.5 text-left text-xs hover:border-accent hover:bg-white"
                >
                  <div>
                    <div className="font-semibold text-ink">
                      {m.name} {m.strength ? `· ${m.strength}` : ""}
                    </div>
                    <div className="text-[11px] text-ink-muted">
                      {m.genericName ?? "—"} · {m.categoryName} · {m.dosageForm}
                    </div>
                  </div>
                  <div className="flex items-center gap-1.5">
                    <Badge
                      tone={
                        m.source === "LOCAL_CATALOG"
                          ? "green"
                          : m.source === "REFERENCE_CSV"
                            ? "amber"
                            : "blue"
                      }
                    >
                      {m.source === "LOCAL_CATALOG"
                        ? "In Shop"
                        : m.source === "REFERENCE_CSV"
                          ? "Reference CSV"
                          : "Offline Ref"}
                    </Badge>
                    <span className="inline-flex items-center gap-1 font-medium text-accent">
                      <Sparkles className="h-3 w-3" />
                      Auto-Fill
                    </span>
                  </div>
                </button>
              ))}
            </div>
          )}
        </div>

        {/* 3. Auto-Filled Medicine + Batch Form */}
        <form onSubmit={handleSave} className="space-y-2.5 border-t border-border pt-2">
          {error && (
            <div className="rounded border border-red-200 bg-red-50 px-3 py-2 text-xs text-red-700">
              {error}
            </div>
          )}
          <div className="grid grid-cols-2 gap-2.5 sm:grid-cols-3">
            <Input
              label="Medicine Name *"
              value={name}
              onChange={(e) => {
                setName(e.target.value);
                setExistingMedId(null);
              }}
              required
            />
            <Input
              label="Category"
              value={categoryName}
              onChange={(e) => setCategoryName(e.target.value)}
            />
            <Input
              label="Barcode / GTIN"
              value={barcode}
              onChange={(e) => setBarcode(e.target.value)}
            />
            <Input
              label="Rack / Shelf Location"
              value={rackLocation}
              onChange={(e) => setRackLocation(e.target.value)}
              placeholder="e.g. Rack A-3, Fridge 1"
            />
            <Input
              label="Dosage Form"
              value={dosageForm}
              onChange={(e) => setDosageForm(e.target.value)}
            />
            <Input
              label="Strength"
              value={strength}
              onChange={(e) => setStrength(e.target.value)}
            />
            <Select
              label="Rx Type"
              value={prescriptionType}
              onChange={(e) =>
                setPrescriptionType(e.target.value as "OTC" | "RX" | "CONTROLLED")
              }
              options={[
                { value: "OTC", label: "OTC" },
                { value: "RX", label: "RX" },
                { value: "CONTROLLED", label: "Controlled" },
              ]}
            />
            <div>
              <div className="mb-1 flex items-center justify-between">
                <label className="block text-xs font-medium text-ink-secondary">
                  Batch / Lot # *
                </label>
                <button
                  type="button"
                  onClick={() => {
                    const stamp = new Date().toISOString().slice(0, 10).replace(/-/g, "");
                    const rand = Math.random().toString(36).slice(2, 6).toUpperCase();
                    setBatchNumber(`LOT-${stamp}-${rand}`);
                  }}
                  className="text-[11px] font-medium text-accent hover:underline"
                >
                  Auto-Generate
                </button>
              </div>
              <input
                type="text"
                value={batchNumber}
                onChange={(e) => setBatchNumber(e.target.value)}
                placeholder="e.g. B24091 or click Auto-Generate"
                className="h-8 w-full rounded border border-border bg-white px-2.5 text-xs text-ink focus:border-accent focus:outline-none focus:ring-2 focus:ring-accent/20"
                required
              />
            </div>
            <Input
              label="Expiry Date *"
              type="date"
              value={expiryDate}
              onChange={(e) => setExpiryDate(e.target.value)}
              required
            />
            <div className="col-span-2 grid grid-cols-3 gap-2 sm:col-span-3">
              <Input
                label="Full Boxes (Stock)"
                type="number"
                min={0}
                value={quantity}
                onChange={(e) => setQuantity(e.target.value)}
              />
              <Input
                label="Loose Strips (Khuli Patti)"
                type="number"
                min={0}
                value={looseStrips}
                onChange={(e) => setLooseStrips(e.target.value)}
              />
              <Input
                label="Loose Tablets / Caps"
                type="number"
                min={0}
                value={looseUnits}
                onChange={(e) => setLooseUnits(e.target.value)}
              />
            </div>
            <Input
              label="Box / Pack Purchase Price *"
              type="number"
              step="0.01"
              value={purchasePrice}
              onChange={(e) => {
                setPurchasePrice(e.target.value);
                setSupplierDiscountPct("");
              }}
              required
            />
            <Input
              label="Box / Pack Selling Price (MRP) *"
              type="number"
              step="0.01"
              value={sellingPrice}
              onChange={(e) => {
                const nextSell = e.target.value;
                setSellingPrice(nextSell);
                const pct = Number.parseFloat(supplierDiscountPct);
                const sellNum = Number.parseFloat(nextSell);
                if (Number.isFinite(pct) && pct > 0 && pct <= 100 && Number.isFinite(sellNum) && sellNum >= 0) {
                  setPurchasePrice((sellNum * (1 - pct / 100)).toFixed(2));
                }
              }}
              required
            />
            <div className="col-span-2 flex flex-wrap items-center justify-between gap-2 rounded border border-border bg-surface-muted px-2.5 py-1.5 text-xs sm:col-span-3">
              <div className="flex flex-wrap items-center gap-1.5">
                <span className="font-medium text-ink">Supplier Discount %:</span>
                {[10, 12, 14.5, 15, 20].map((pct) => {
                  const active = Number.parseFloat(supplierDiscountPct) === pct;
                  return (
                    <button
                      key={pct}
                      type="button"
                      onClick={() => {
                        setSupplierDiscountPct(String(pct));
                        const sellNum = Number.parseFloat(sellingPrice) || 0;
                        setPurchasePrice((sellNum * (1 - pct / 100)).toFixed(2));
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
                  value={supplierDiscountPct}
                  onChange={(e) => {
                    const v = e.target.value;
                    setSupplierDiscountPct(v);
                    const pct = Number.parseFloat(v);
                    const sellNum = Number.parseFloat(sellingPrice) || 0;
                    if (Number.isFinite(pct) && pct >= 0 && pct <= 100) {
                      setPurchasePrice((sellNum * (1 - pct / 100)).toFixed(2));
                    }
                  }}
                  className="h-6 w-20 rounded border border-border bg-white px-1.5 text-right font-mono text-xs text-ink"
                />
                <span className="text-ink-muted">%</span>
              </div>
              <span className="text-[11px] text-ink-muted">
                Auto-calculates Purchase Price (bill always prints MRP)
              </span>
            </div>
            <div className="col-span-2 grid grid-cols-3 gap-2 sm:col-span-3">
              <Input
                label="Strips in 1 Box"
                type="number"
                min={1}
                value={stripsPerBox}
                onChange={(e) => {
                  const v = e.target.value;
                  setStripsPerBox(v);
                  const s = Math.max(1, Number.parseInt(v, 10) || 1);
                  const t = Math.max(1, Number.parseInt(tabletsPerStrip, 10) || 1);
                  setPackSize(String(s * t));
                }}
              />
              <Input
                label="Units in 1 Strip"
                type="number"
                min={1}
                value={tabletsPerStrip}
                onChange={(e) => {
                  const v = e.target.value;
                  setTabletsPerStrip(v);
                  const s = Math.max(1, Number.parseInt(stripsPerBox, 10) || 1);
                  const t = Math.max(1, Number.parseInt(v, 10) || 1);
                  setPackSize(String(s * t));
                }}
              />
              <Input
                label="Total Units / Box"
                type="number"
                min={1}
                value={packSize}
                readOnly
              />
            </div>
          </div>

          {name.trim() !== "" &&
            (Number.parseInt(stripsPerBox, 10) || 1) <= 1 &&
            (Number.parseInt(tabletsPerStrip, 10) || 1) <= 1 && (
              <div className="rounded border border-amber-300 bg-amber-50 px-3 py-2 text-xs text-amber-900">
                <span className="font-semibold">Pack info not found:</span> Please enter how many{" "}
                <span className="font-semibold">Strips in 1 Box</span> and{" "}
                <span className="font-semibold">Units in 1 Strip</span> this medicine has above.
              </div>
            )}

          <div className="flex items-center justify-between gap-2 rounded border border-border bg-surface-muted px-3 py-2 text-xs text-ink-muted">
            <span>Total stock to add (you can sell by Box, Strip, or Unit at POS):</span>
            <span className="shrink-0 font-mono text-[11px] font-medium text-ink">
              {(() => {
                const s = Math.max(1, Number.parseInt(stripsPerBox, 10) || 1);
                const t = Math.max(1, Number.parseInt(tabletsPerStrip, 10) || 1);
                const mult = s * t;
                const q = Math.max(0, Number.parseInt(quantity, 10) || 0);
                const ls = Math.max(0, Number.parseInt(looseStrips, 10) || 0);
                const lu = Math.max(0, Number.parseInt(looseUnits, 10) || 0);
                const totalU = q * mult + ls * t + lu;
                const sell = Number.parseFloat(sellingPrice) || 0;
                const parts: string[] = [];
                if (q > 0) parts.push(`${q} ${q === 1 ? "Box" : "Boxes"}`);
                if (ls > 0) parts.push(`${ls} ${ls === 1 ? "Strip" : "Strips"}`);
                if (lu > 0) parts.push(`${lu} Loose`);
                const label = parts.length > 0 ? parts.join(" + ") : "0";
                return `${label} = ${totalU} units (${(sell / mult).toFixed(2)}/unit)`;
              })()}
            </span>
          </div>

          <div className="flex justify-end gap-2 border-t border-border pt-2">
            <Button type="button" variant="secondary" onClick={onClose}>
              Cancel
            </Button>
            <Button type="submit" disabled={saving}>
              {saving ? "Saving Stock..." : "Save Scanned Stock"}
            </Button>
          </div>
        </form>
      </div>
    </Dialog>
  );
}
