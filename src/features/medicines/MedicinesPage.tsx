import { useCallback, useEffect, useMemo, useState, type FormEvent } from "react";
import { Download, Eye, Pencil, Plus, Power, Search, Sparkles, Upload } from "lucide-react";
import { Badge } from "@/components/ui/Badge";
import { Button } from "@/components/ui/Button";
import { Card } from "@/components/ui/Card";
import { DataTable, type ColumnDef } from "@/components/ui/DataTable";
import { Dialog } from "@/components/ui/Dialog";
import { Input } from "@/components/ui/Input";
import { Select } from "@/components/ui/Select";
import { Textarea } from "@/components/ui/Textarea";
import { useToast } from "@/components/ui/Toast";
import { cn } from "@/lib/cn";
import { formatMoneyMinor, formatPackBreakdown, minorToInputString, parseMoneyToMinor } from "@/lib/format";
import { inventoryApi, IpcError, medicineApi, referenceApi, taxonomyApi } from "@/lib/ipc";
import {
  searchOfflineMedicineTemplates,
  type MedicineTemplateMatch,
} from "@/lib/medicineQrParser";
import type { PharmacyProfile, SessionUser } from "@/types/core";
import type {
  Batch,
  Category,
  GenericMedicine,
  Manufacturer,
  Medicine,
  MedicineUnit,
  TaxRate,
} from "@/types/inventory";
import { CsvImportDialog } from "./CsvImportDialog";
import { TaxonomyTab, type TaxonomyKind } from "./TaxonomyTab";

type SubTab = "catalog" | TaxonomyKind;

export function MedicinesPage({
  pharmacy,
  session,
  initialSearch = "",
}: {
  pharmacy: PharmacyProfile | null;
  session: SessionUser;
  initialSearch?: string;
}) {
  const { notify } = useToast();
  const perms = useMemo(() => new Set(session.permissions), [session.permissions]);
  const canManage = perms.has("medicine.manage");
  const canImport = perms.has("medicine.import") || canManage;
  const canExport = perms.has("medicine.export") || perms.has("medicine.view");
  const currencySymbol = pharmacy?.currencySymbol ?? "Rs.";

  const [tab, setTab] = useState<SubTab>("catalog");
  const [loading, setLoading] = useState(true);
  const [loadError, setLoadError] = useState<string | null>(null);

  const [medicines, setMedicines] = useState<Medicine[]>([]);
  const [categories, setCategories] = useState<Category[]>([]);
  const [manufacturers, setManufacturers] = useState<Manufacturer[]>([]);
  const [generics, setGenerics] = useState<GenericMedicine[]>([]);
  const [units, setUnits] = useState<MedicineUnit[]>([]);
  const [taxRates, setTaxRates] = useState<TaxRate[]>([]);

  // Catalog Filters
  const [search, setSearch] = useState(initialSearch);
  const [filterCategory, setFilterCategory] = useState("");
  const [filterManufacturer, setFilterManufacturer] = useState("");
  const [filterGeneric, setFilterGeneric] = useState("");
  const [filterDosageForm, setFilterDosageForm] = useState("");
  const [filterActive, setFilterActive] = useState<"ALL" | "ACTIVE" | "INACTIVE">("ALL");

  // Modals
  const [formOpen, setFormOpen] = useState(false);
  const [editingMed, setEditingMed] = useState<Medicine | null>(null);
  const [detailMed, setDetailMed] = useState<Medicine | null>(null);
  const [detailBatches, setDetailBatches] = useState<Batch[]>([]);
  const [csvOpen, setCsvOpen] = useState(false);

  // Medicine Form State
  const [fName, setFName] = useState("");
  const [fBrand, setFBrand] = useState("");
  const [fGenericId, setFGenericId] = useState("");
  const [fManufacturerId, setFManufacturerId] = useState("");
  const [fCategoryId, setFCategoryId] = useState("");
  const [fDosageForm, setFDosageForm] = useState("");
  const [fStrength, setFStrength] = useState("");
  const [fPackaging, setFPackaging] = useState("");
  const [fUnitId, setFUnitId] = useState("");
  const [fStripsPerBox, setFStripsPerBox] = useState("1");
  const [fTabletsPerStrip, setFTabletsPerStrip] = useState("1");
  const [fPackSize, setFPackSize] = useState("1");
  const [fPricePerBox, setFPricePerBox] = useState(false);
  const [fBarcode, setFBarcode] = useState("");
  const [fRackLocation, setFRackLocation] = useState("");
  const [fPurchasePrice, setFPurchasePrice] = useState("0.00");
  const [fSellingPrice, setFSellingPrice] = useState("0.00");
  const [fTaxRateId, setFTaxRateId] = useState("tax-exempt");
  const [fReorderLevel, setFReorderLevel] = useState("10");
  const [fRxType, setFRxType] = useState<"OTC" | "RX" | "CONTROLLED">("OTC");
  const [fActive, setFActive] = useState(true);
  const [fDescription, setFDescription] = useState("");
  const [formError, setFormError] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);
  const [refSearch, setRefSearch] = useState("");
  const [refCsvRows, setRefCsvRows] = useState<MedicineTemplateMatch[]>([]);

  useEffect(() => {
    const q = refSearch.trim();
    if (!q || !formOpen || editingMed) return;
    let cancelled = false;
    void referenceApi
      .search(q)
      .then((rows) => {
        if (cancelled) return;
        setRefCsvRows(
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
        if (!cancelled) setRefCsvRows([]);
      });
    return () => {
      cancelled = true;
    };
  }, [editingMed, formOpen, refSearch]);

  const refMatches = useMemo(() => {
    const q = refSearch.trim();
    if (!q) return [];
    const builtIn = searchOfflineMedicineTemplates(q, []).filter(
      (m) => m.source === "OFFLINE_REFERENCE"
    );
    const seen = new Set(refCsvRows.map((m) => m.name.toLowerCase()));
    return [...refCsvRows, ...builtIn.filter((b) => !seen.has(b.name.toLowerCase()))];
  }, [refCsvRows, refSearch]);

  const applyRefTemplate = (tpl: MedicineTemplateMatch) => {
    setFName(tpl.name);
    setFBrand(tpl.brandName ?? tpl.name);
    setFDosageForm(tpl.dosageForm);
    setFStrength(tpl.strength);
    const strips = Math.max(1, tpl.stripsPerBox ?? 1);
    const tablets = Math.max(1, tpl.tabletsPerStrip ?? (tpl.packSize || 1));
    setFStripsPerBox(String(strips));
    setFTabletsPerStrip(String(tablets));
    setFPackSize(String(strips * tablets));
    if (tpl.barcode) setFBarcode(tpl.barcode);
    setFPurchasePrice(tpl.defaultPurchasePrice);
    setFSellingPrice(tpl.defaultSellingPrice);
    setFRxType(tpl.prescriptionType);
    const matchedCat = categories.find(
      (c) => c.name.toLowerCase() === tpl.categoryName.toLowerCase()
    );
    if (matchedCat) setFCategoryId(matchedCat.id);
    setRefSearch("");
    notify({
      tone: "info",
      title: `Auto-filled ${tpl.name}`,
      message: tpl.source === "REFERENCE_CSV" ? "Loaded from Reference CSV" : "Loaded from offline reference",
    });
  };

  const fetchCatalogSnapshot = useCallback(
    () =>
      Promise.all([
        medicineApi.list({
          search: search.trim() || undefined,
          categoryId: filterCategory || undefined,
          manufacturerId: filterManufacturer || undefined,
          genericId: filterGeneric || undefined,
          dosageForm: filterDosageForm || undefined,
          isActive:
            filterActive === "ALL" ? undefined : filterActive === "ACTIVE",
        }),
        taxonomyApi.listCategories(),
        taxonomyApi.listManufacturers(),
        taxonomyApi.listGenerics(),
        taxonomyApi.listUnits(),
        taxonomyApi.listTaxRates(),
      ]),
    [search, filterCategory, filterManufacturer, filterGeneric, filterDosageForm, filterActive]
  );

  const loadAll = useCallback(async () => {
    setLoadError(null);
    setLoading(true);
    try {
      const [meds, cats, mfrs, gens, uns, taxes] = await fetchCatalogSnapshot();
      setMedicines(meds);
      setCategories(cats);
      setManufacturers(mfrs);
      setGenerics(gens);
      setUnits(uns);
      setTaxRates(taxes);
    } catch (err) {
      setLoadError(err instanceof IpcError ? err.message : "Failed to load medicines.");
    } finally {
      setLoading(false);
    }
  }, [fetchCatalogSnapshot]);

  useEffect(() => {
    let cancelled = false;
    void fetchCatalogSnapshot()
      .then(([meds, cats, mfrs, gens, uns, taxes]) => {
        if (cancelled) return;
        setMedicines(meds);
        setCategories(cats);
        setManufacturers(mfrs);
        setGenerics(gens);
        setUnits(uns);
        setTaxRates(taxes);
        setLoadError(null);
        setLoading(false);
      })
      .catch((err: unknown) => {
        if (cancelled) return;
        setLoadError(err instanceof IpcError ? err.message : "Failed to load medicines.");
        setLoading(false);
      });
    return () => {
      cancelled = true;
    };
  }, [fetchCatalogSnapshot]);

  const dosageForms = useMemo(() => {
    const set = new Set<string>();
    medicines.forEach((m) => {
      if (m.dosageForm) set.add(m.dosageForm);
    });
    return Array.from(set).sort();
  }, [medicines]);

  const openCreate = () => {
    setEditingMed(null);
    setFName("");
    setFBrand("");
    setFGenericId("");
    setFManufacturerId("");
    setFCategoryId("");
    setFDosageForm("");
    setFStrength("");
    setFPackaging("");
    setFUnitId("");
    setFStripsPerBox("1");
    setFTabletsPerStrip("1");
    setFPackSize("1");
    setFPricePerBox(false);
    setFBarcode("");
    setFRackLocation("");
    setFPurchasePrice("0.00");
    setFSellingPrice("0.00");
    setFTaxRateId(taxRates.find((t) => t.isDefault)?.id ?? "tax-exempt");
    setFReorderLevel("10");
    setFRxType("OTC");
    setFActive(true);
    setFDescription("");
    setFormError(null);
    setFormOpen(true);
  };

  const openEdit = (m: Medicine) => {
    setEditingMed(m);
    setFName(m.name);
    setFBrand(m.brandName ?? "");
    setFGenericId(m.genericId ?? "");
    setFManufacturerId(m.manufacturerId ?? "");
    setFCategoryId(m.categoryId ?? "");
    setFDosageForm(m.dosageForm ?? "");
    setFStrength(m.strength ?? "");
    setFPackaging(m.packaging ?? "");
    setFUnitId(m.baseUnitId ?? "");
    const strips = Math.max(1, m.stripsPerBox ?? 1);
    const tablets = Math.max(1, m.tabletsPerStrip ?? (m.packSize || 1));
    setFStripsPerBox(String(strips));
    setFTabletsPerStrip(String(tablets));
    setFPackSize(String(m.packSize));
    setFPricePerBox(false);
    setFBarcode(m.barcode ?? "");
    setFRackLocation(m.rackLocation ?? "");
    setFPurchasePrice(minorToInputString(m.defaultPurchasePriceMinor));
    setFSellingPrice(minorToInputString(m.defaultSellingPriceMinor));
    setFTaxRateId(m.taxRateId ?? "tax-exempt");
    setFReorderLevel(String(m.reorderLevel));
    setFRxType(m.prescriptionType);
    setFActive(m.isActive);
    setFDescription(m.description ?? "");
    setFormError(null);
    setFormOpen(true);
  };

  const openDetail = async (m: Medicine) => {
    setDetailMed(m);
    setDetailBatches([]);
    try {
      const batches = await inventoryApi.listBatches({ medicineId: m.id });
      setDetailBatches(batches);
    } catch {
      // keep empty if user lacks inventory.view
    }
  };

  const handleSaveMedicine = async (e: FormEvent) => {
    e.preventDefault();
    setFormError(null);

    const rawPurchaseMinor = parseMoneyToMinor(fPurchasePrice);
    const rawSellingMinor = parseMoneyToMinor(fSellingPrice);
    const stripsPerBox = Math.max(1, Number.parseInt(fStripsPerBox, 10) || 1);
    const tabletsPerStrip = Math.max(1, Number.parseInt(fTabletsPerStrip, 10) || 1);
    const packSize = stripsPerBox * tabletsPerStrip;
    const reorderLevel = Number.parseInt(fReorderLevel, 10);

    if (rawPurchaseMinor === null || rawSellingMinor === null) {
      setFormError("Prices must be valid non-negative decimals (e.g. 125.50).");
      return;
    }
    const purchaseMinor = fPricePerBox && packSize > 1 ? Math.round(rawPurchaseMinor / packSize) : rawPurchaseMinor;
    const sellingMinor = fPricePerBox && packSize > 1 ? Math.round(rawSellingMinor / packSize) : rawSellingMinor;
    if (!Number.isFinite(packSize) || packSize <= 0) {
      setFormError("Pack size must be a positive integer.");
      return;
    }
    if (!Number.isFinite(reorderLevel) || reorderLevel < 0) {
      setFormError("Reorder level must be 0 or greater.");
      return;
    }

    setSaving(true);
    try {
      await medicineApi.upsert({
        id: editingMed?.id,
        name: fName,
        brandName: fBrand || undefined,
        genericId: fGenericId || undefined,
        manufacturerId: fManufacturerId || undefined,
        categoryId: fCategoryId || undefined,
        dosageForm: fDosageForm || undefined,
        strength: fStrength || undefined,
        packaging: fPackaging || undefined,
        baseUnitId: fUnitId || undefined,
        packSize,
        stripsPerBox,
        tabletsPerStrip,
        barcode: fBarcode || undefined,
        rackLocation: fRackLocation.trim() || undefined,
        defaultPurchasePriceMinor: purchaseMinor,
        defaultSellingPriceMinor: sellingMinor,
        taxRateId: fTaxRateId || undefined,
        reorderLevel,
        prescriptionType: fRxType,
        isActive: fActive,
        description: fDescription || undefined,
      });
      notify({
        tone: "success",
        title: editingMed ? "Medicine updated" : "Medicine added",
        message: fName,
      });
      setFormOpen(false);
      await loadAll();
    } catch (err) {
      setFormError(err instanceof IpcError ? err.message : "Failed to save medicine.");
    } finally {
      setSaving(false);
    }
  };

  const handleToggleActive = async (m: Medicine) => {
    try {
      await medicineApi.setActive(m.id, !m.isActive);
      notify({
        tone: "info",
        title: m.isActive ? "Medicine deactivated" : "Medicine activated",
        message: m.name,
      });
      await loadAll();
    } catch (err) {
      notify({
        tone: "error",
        title: "Status update failed",
        message: err instanceof IpcError ? err.message : "Operation failed.",
      });
    }
  };

  const handleExportCsv = async () => {
    try {
      const csv = await medicineApi.exportCsv({
        search: search.trim() || undefined,
        categoryId: filterCategory || undefined,
        manufacturerId: filterManufacturer || undefined,
        genericId: filterGeneric || undefined,
        dosageForm: filterDosageForm || undefined,
        isActive: filterActive === "ALL" ? undefined : filterActive === "ACTIVE",
      });
      const blob = new Blob([csv], { type: "text/csv;charset=utf-8" });
      const url = URL.createObjectURL(blob);
      const a = document.createElement("a");
      a.href = url;
      a.download = `pharmadesk-medicines-${new Date().toISOString().slice(0, 10)}.csv`;
      a.click();
      URL.revokeObjectURL(url);
      notify({ tone: "success", title: "Medicine catalog exported to CSV" });
    } catch (err) {
      notify({
        tone: "error",
        title: "Export failed",
        message: err instanceof IpcError ? err.message : "Failed to export CSV.",
      });
    }
  };

  const columns: ColumnDef<Medicine>[] = [
    {
      key: "name",
      header: "Medicine",
      sortValue: (m) => m.name,
      render: (m) => (
        <div>
          <div className="font-medium text-ink">
            {m.name} {m.strength ? <span className="text-ink-secondary">{m.strength}</span> : null}
          </div>
          <div className="text-2xs text-ink-muted">
            {m.genericName ?? "No generic"} • {m.dosageForm ?? "—"}
          </div>
        </div>
      ),
    },
    {
      key: "category",
      header: "Category / Mfr",
      render: (m) => (
        <div className="text-2xs">
          <div>{m.categoryName ?? "—"}</div>
          <div className="text-ink-muted">{m.manufacturerName ?? "—"}</div>
        </div>
      ),
    },
    {
      key: "barcode",
      header: "Barcode / SKU",
      render: (m) => (
        <div className="font-mono text-2xs">
          <div>{m.barcode ?? "—"}</div>
          <div className="text-ink-muted">{m.sku}</div>
          {m.rackLocation && (
            <div className="mt-0.5 inline-block rounded border border-blue-200 bg-blue-50 px-1 text-[10px] font-sans font-semibold text-blue-700">
              {m.rackLocation}
            </div>
          )}
        </div>
      ),
    },
    {
      key: "prices",
      header: "Purchase / Sell",
      align: "right",
      sortValue: (m) => m.defaultSellingPriceMinor,
      render: (m) => (
        <div className="text-2xs">
          <div className="font-medium text-ink">
            {formatMoneyMinor(m.defaultSellingPriceMinor, currencySymbol)}
          </div>
          <div className="text-ink-muted">
            Cost: {formatMoneyMinor(m.defaultPurchasePriceMinor, currencySymbol)}
          </div>
        </div>
      ),
    },
    {
      key: "stock",
      header: "Sellable Stock",
      align: "right",
      sortValue: (m) => m.sellableStock,
      render: (m) => {
        const low = m.sellableStock <= m.reorderLevel;
        return (
          <div className="inline-flex flex-col items-end">
            <div className="inline-flex items-center gap-1.5">
              <span className={cn("font-mono font-medium", low && "text-amber-700")}>
                {m.sellableStock}
              </span>
              {low && <Badge tone="amber">Low</Badge>}
            </div>
            {m.packSize > 1 && (
              <span className="text-[10px] text-ink-muted">
                {formatPackBreakdown(m.sellableStock, m.packSize, m.tabletsPerStrip)}
              </span>
            )}
          </div>
        );
      },
    },
    {
      key: "rx",
      header: "Class",
      render: (m) => (
        <Badge
          tone={
            m.prescriptionType === "CONTROLLED"
              ? "red"
              : m.prescriptionType === "RX"
                ? "blue"
                : "neutral"
          }
        >
          {m.prescriptionType}
        </Badge>
      ),
    },
    {
      key: "status",
      header: "Status",
      render: (m) => (
        <Badge tone={m.isActive ? "green" : "neutral"}>
          {m.isActive ? "Active" : "Inactive"}
        </Badge>
      ),
    },
    {
      key: "actions",
      header: "Actions",
      align: "right",
      render: (m) => (
        <div className="inline-flex items-center gap-1">
          <Button
            variant="ghost"
            size="sm"
            onClick={() => void openDetail(m)}
            title="View Details"
          >
            <Eye className="h-3.5 w-3.5" />
          </Button>
          {canManage && (
            <>
              <Button
                variant="ghost"
                size="sm"
                onClick={() => openEdit(m)}
                title="Edit Medicine"
              >
                <Pencil className="h-3.5 w-3.5" />
              </Button>
              <Button
                variant="ghost"
                size="sm"
                onClick={() => void handleToggleActive(m)}
                title={m.isActive ? "Deactivate" : "Activate"}
              >
                <Power className="h-3.5 w-3.5" />
              </Button>
            </>
          )}
        </div>
      ),
    },
  ];

  const tabs: { id: SubTab; label: string }[] = [
    { id: "catalog", label: `Catalog (${medicines.length})` },
    { id: "category", label: `Categories (${categories.length})` },
    { id: "manufacturer", label: `Manufacturers (${manufacturers.length})` },
    { id: "generic", label: `Generics (${generics.length})` },
    { id: "unit", label: `Units (${units.length})` },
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
                  : "bg-white text-ink-secondary hover:bg-surface-subtle hover:text-ink border border-border"
              )}
            >
              {t.label}
            </button>
          ))}
        </div>

        {tab === "catalog" && (
          <div className="flex flex-wrap items-center gap-1.5">
            {canImport && (
              <Button variant="secondary" size="sm" onClick={() => setCsvOpen(true)}>
                <Upload className="h-3.5 w-3.5" />
                Import CSV
              </Button>
            )}
            {canExport && (
              <Button variant="secondary" size="sm" onClick={() => void handleExportCsv()}>
                <Download className="h-3.5 w-3.5" />
                Export CSV
              </Button>
            )}
            {canManage && (
              <Button size="sm" onClick={openCreate}>
                <Plus className="h-3.5 w-3.5" />
                Add Medicine
              </Button>
            )}
          </div>
        )}
      </div>

      {tab === "catalog" ? (
        <div className="space-y-2.5">
          <Card className="p-2.5">
            <div className="grid grid-cols-2 gap-2 sm:grid-cols-3 lg:grid-cols-6">
              <Select
                label="Category"
                value={filterCategory}
                onChange={(e) => setFilterCategory(e.target.value)}
                options={[
                  { value: "", label: "All Categories" },
                  ...categories.map((c) => ({ value: c.id, label: c.name })),
                ]}
              />
              <Select
                label="Manufacturer"
                value={filterManufacturer}
                onChange={(e) => setFilterManufacturer(e.target.value)}
                options={[
                  { value: "", label: "All Manufacturers" },
                  ...manufacturers.map((m) => ({ value: m.id, label: m.name })),
                ]}
              />
              <Select
                label="Generic"
                value={filterGeneric}
                onChange={(e) => setFilterGeneric(e.target.value)}
                options={[
                  { value: "", label: "All Generics" },
                  ...generics.map((g) => ({ value: g.id, label: g.name })),
                ]}
              />
              <Select
                label="Dosage Form"
                value={filterDosageForm}
                onChange={(e) => setFilterDosageForm(e.target.value)}
                options={[
                  { value: "", label: "All Forms" },
                  ...dosageForms.map((f) => ({ value: f, label: f })),
                ]}
              />
              <Select
                label="Status"
                value={filterActive}
                onChange={(e) =>
                  setFilterActive(e.target.value as "ALL" | "ACTIVE" | "INACTIVE")
                }
                options={[
                  { value: "ALL", label: "All Statuses" },
                  { value: "ACTIVE", label: "Active Only" },
                  { value: "INACTIVE", label: "Inactive Only" },
                ]}
              />
              <div className="flex items-end">
                <Button
                  variant="secondary"
                  size="sm"
                  className="w-full"
                  onClick={() => {
                    setSearch("");
                    setFilterCategory("");
                    setFilterManufacturer("");
                    setFilterGeneric("");
                    setFilterDosageForm("");
                    setFilterActive("ALL");
                  }}
                >
                  Reset Filters
                </Button>
              </div>
            </div>
          </Card>

          <DataTable
            rows={medicines}
            columns={columns}
            rowKey={(m) => m.id}
            searchText={search}
            onSearchChange={setSearch}
            searchPlaceholder="Search by medicine, brand, generic, barcode, or SKU..."
            loading={loading}
            error={loadError}
            emptyMessage="No medicines match your criteria. Add a medicine or import from CSV."
            pageSize={12}
          />
        </div>
      ) : (
        <TaxonomyTab
          kind={tab}
          canManage={canManage}
          categories={categories}
          manufacturers={manufacturers}
          generics={generics}
          units={units}
          onRefresh={loadAll}
        />
      )}

      {/* Add / Edit Medicine Dialog */}
      <Dialog
        open={formOpen}
        title={editingMed ? `Edit Medicine — ${editingMed.name}` : "Add Medicine"}
        onClose={() => setFormOpen(false)}
        widthClass="max-w-2xl"
      >
        <form onSubmit={handleSaveMedicine} className="space-y-3">
          {formError && (
            <div className="rounded border border-red-200 bg-red-50 px-3 py-2 text-xs text-red-700">
              {formError}
            </div>
          )}

          {!editingMed && (
            <div className="rounded border border-border bg-surface-muted p-2.5">
              <div className="mb-1 flex items-center gap-1.5 text-xs font-semibold text-ink">
                <Search className="h-3.5 w-3.5 text-accent" />
                Search Reference CSV (1-Click Auto-Fill)
              </div>
              <input
                type="text"
                value={refSearch}
                onChange={(e) => setRefSearch(e.target.value)}
                placeholder="Type medicine or generic name to auto-fill from medicines.csv..."
                className="h-8 w-full rounded border border-border bg-white px-2.5 text-xs text-ink"
              />
              {refMatches.length > 0 && (
                <div className="mt-1.5 max-h-32 space-y-1 overflow-y-auto">
                  {refMatches.map((m) => (
                    <button
                      key={`${m.source}-${m.name}-${m.defaultSellingPrice}`}
                      type="button"
                      onClick={() => applyRefTemplate(m)}
                      className="flex w-full items-center justify-between rounded border border-border bg-white px-2.5 py-1 text-left text-xs hover:border-accent"
                    >
                      <span className="truncate font-medium text-ink">
                        {m.name} {m.genericName ? `(${m.genericName})` : ""} · {m.defaultSellingPrice}
                      </span>
                      <span className="ml-2 inline-flex shrink-0 items-center gap-1 text-[11px] font-medium text-accent">
                        <Sparkles className="h-3 w-3" />
                        Auto-Fill
                      </span>
                    </button>
                  ))}
                </div>
              )}
            </div>
          )}

          <div className="grid grid-cols-1 gap-2.5 sm:grid-cols-3">
            <Input
              label="Medicine Name *"
              value={fName}
              onChange={(e) => setFName(e.target.value)}
              required
              autoFocus
            />
            <Input
              label="Brand Name"
              value={fBrand}
              onChange={(e) => setFBrand(e.target.value)}
            />
            <Input
              label="Barcode"
              value={fBarcode}
              onChange={(e) => setFBarcode(e.target.value)}
              placeholder="Scan or type barcode"
            />
          </div>

          <div className="grid grid-cols-1 gap-2.5 sm:grid-cols-3">
            <Select
              label="Generic Medicine"
              value={fGenericId}
              onChange={(e) => setFGenericId(e.target.value)}
              options={[
                { value: "", label: "— Select Generic —" },
                ...generics
                  .filter((g) => g.isActive || g.id === fGenericId)
                  .map((g) => ({ value: g.id, label: g.name })),
              ]}
            />
            <Select
              label="Manufacturer"
              value={fManufacturerId}
              onChange={(e) => setFManufacturerId(e.target.value)}
              options={[
                { value: "", label: "— Select Manufacturer —" },
                ...manufacturers
                  .filter((m) => m.isActive || m.id === fManufacturerId)
                  .map((m) => ({ value: m.id, label: m.name })),
              ]}
            />
            <Select
              label="Category"
              value={fCategoryId}
              onChange={(e) => setFCategoryId(e.target.value)}
              options={[
                { value: "", label: "— Select Category —" },
                ...categories
                  .filter((c) => c.isActive || c.id === fCategoryId)
                  .map((c) => ({ value: c.id, label: c.name })),
              ]}
            />
          </div>

          <div className="grid grid-cols-2 gap-2.5 sm:grid-cols-4">
            <Input
              label="Dosage Form"
              placeholder="Tablet, Syrup..."
              value={fDosageForm}
              onChange={(e) => setFDosageForm(e.target.value)}
            />
            <Input
              label="Strength"
              placeholder="500mg, 120mg/5ml"
              value={fStrength}
              onChange={(e) => setFStrength(e.target.value)}
            />
            <Input
              label="Packaging"
              placeholder="10x10 Box"
              value={fPackaging}
              onChange={(e) => setFPackaging(e.target.value)}
            />
            <Select
              label="Base Unit"
              value={fUnitId}
              onChange={(e) => setFUnitId(e.target.value)}
              options={[
                { value: "", label: "— Select Unit —" },
                ...units
                  .filter((u) => u.isActive || u.id === fUnitId)
                  .map((u) => ({
                    value: u.id,
                    label: `${u.name} (${u.abbreviation})`,
                  })),
              ]}
            />
          </div>

          <div className="grid grid-cols-2 gap-2.5 sm:grid-cols-3">
            <Input
              label="Strips / Box"
              type="number"
              min={1}
              value={fStripsPerBox}
              onChange={(e) => {
                const v = e.target.value;
                setFStripsPerBox(v);
                const s = Math.max(1, Number.parseInt(v, 10) || 1);
                const t = Math.max(1, Number.parseInt(fTabletsPerStrip, 10) || 1);
                setFPackSize(String(s * t));
              }}
              required
            />
            <Input
              label="Tablets / Strip"
              type="number"
              min={1}
              value={fTabletsPerStrip}
              onChange={(e) => {
                const v = e.target.value;
                setFTabletsPerStrip(v);
                const s = Math.max(1, Number.parseInt(fStripsPerBox, 10) || 1);
                const t = Math.max(1, Number.parseInt(v, 10) || 1);
                setFPackSize(String(s * t));
              }}
              required
            />
            <Input
              label="Total Units / Box (Pack Size)"
              type="number"
              min={1}
              value={fPackSize}
              readOnly
            />
          </div>

          <div className="grid grid-cols-2 gap-2.5 sm:grid-cols-4">
            <Input
              label={`${fPricePerBox ? "Box " : ""}Purchase (${pharmacy?.currencyCode ?? "PKR"})`}
              value={fPurchasePrice}
              onChange={(e) => setFPurchasePrice(e.target.value)}
              required
            />
            <Input
              label={`${fPricePerBox ? "Box " : ""}Selling (${pharmacy?.currencyCode ?? "PKR"})`}
              value={fSellingPrice}
              onChange={(e) => setFSellingPrice(e.target.value)}
              required
            />
            <Select
              label="Tax Rate"
              value={fTaxRateId}
              onChange={(e) => setFTaxRateId(e.target.value)}
              options={taxRates.map((t) => ({ value: t.id, label: t.name }))}
            />
            <Input
              label="Reorder Level (Units)"
              type="number"
              min={0}
              value={fReorderLevel}
              onChange={(e) => setFReorderLevel(e.target.value)}
              required
            />
          </div>

          {(Number.parseInt(fPackSize, 10) || 1) > 1 && (
            <label className="flex items-center justify-between gap-2 rounded border border-border bg-surface-muted px-2.5 py-1.5 text-xs">
              <span className="flex items-center gap-2 font-medium text-ink">
                <input
                  type="checkbox"
                  checked={fPricePerBox}
                  onChange={(e) => setFPricePerBox(e.target.checked)}
                  className="h-3.5 w-3.5 rounded border-border"
                />
                Prices entered above are per Box (auto-divide by {fPackSize} units)
              </span>
              <span className="text-[11px] text-ink-muted">
                {(() => {
                  const s = Math.max(1, Number.parseInt(fStripsPerBox, 10) || 1);
                  const t = Math.max(1, Number.parseInt(fTabletsPerStrip, 10) || 1);
                  const p = s * t;
                  const sell = Number.parseFloat(fSellingPrice) || 0;
                  const unitSell = fPricePerBox ? sell / p : sell;
                  const stripSell = unitSell * t;
                  return `1 Strip (${t}) = ${stripSell.toFixed(2)} · 1 Unit = ${unitSell.toFixed(2)}`;
                })()}
              </span>
            </label>
          )}

          <div className="grid grid-cols-1 gap-2.5 sm:grid-cols-3">
            <Select
              label="Prescription Class"
              value={fRxType}
              onChange={(e) =>
                setFRxType(e.target.value as "OTC" | "RX" | "CONTROLLED")
              }
              options={[
                { value: "OTC", label: "OTC (Over the Counter)" },
                { value: "RX", label: "RX (Prescription)" },
                { value: "CONTROLLED", label: "CONTROLLED" },
              ]}
            />
            <Input
              label="Rack / Shelf Location"
              value={fRackLocation}
              onChange={(e) => setFRackLocation(e.target.value)}
              placeholder="e.g. Rack A-3, Fridge 1"
            />
            <Textarea
              label="Description"
              rows={2}
              value={fDescription}
              onChange={(e) => setFDescription(e.target.value)}
            />
          </div>

          <label className="flex items-center gap-2 text-xs text-ink-secondary">
            <input
              type="checkbox"
              checked={fActive}
              onChange={(e) => setFActive(e.target.checked)}
            />
            Active in catalog
          </label>

          <div className="flex justify-end gap-2 border-t border-border pt-3">
            <Button variant="secondary" size="sm" onClick={() => setFormOpen(false)}>
              Cancel
            </Button>
            <Button type="submit" size="sm" disabled={saving}>
              {saving ? "Saving..." : editingMed ? "Update Medicine" : "Create Medicine"}
            </Button>
          </div>
        </form>
      </Dialog>

      {/* Medicine Detail Dialog */}
      <Dialog
        open={Boolean(detailMed)}
        title={detailMed ? `${detailMed.name} ${detailMed.strength ?? ""}` : ""}
        subtitle={detailMed ? `SKU: ${detailMed.sku} • ${detailMed.prescriptionType}` : undefined}
        onClose={() => setDetailMed(null)}
        widthClass="max-w-2xl"
      >
        {detailMed && (
          <div className="space-y-3 text-xs">
            <div className="grid grid-cols-2 gap-2 rounded border border-border bg-surface-muted p-3 sm:grid-cols-3">
              <div>
                <div className="text-2xs text-ink-muted">Generic</div>
                <div className="font-medium">{detailMed.genericName ?? "—"}</div>
              </div>
              <div>
                <div className="text-2xs text-ink-muted">Manufacturer</div>
                <div className="font-medium">{detailMed.manufacturerName ?? "—"}</div>
              </div>
              <div>
                <div className="text-2xs text-ink-muted">Category</div>
                <div className="font-medium">{detailMed.categoryName ?? "—"}</div>
              </div>
              <div>
                <div className="text-2xs text-ink-muted">Barcode</div>
                <div className="font-mono">{detailMed.barcode ?? "—"}</div>
              </div>
              <div>
                <div className="text-2xs text-ink-muted">Default Cost / Sell</div>
                <div className="font-mono">
                  {formatMoneyMinor(detailMed.defaultPurchasePriceMinor, currencySymbol)} /{" "}
                  {formatMoneyMinor(detailMed.defaultSellingPriceMinor, currencySymbol)}
                </div>
              </div>
              <div>
                <div className="text-2xs text-ink-muted">Stock Summary</div>
                <div className="font-medium">
                  Sellable: {detailMed.sellableStock} • Expired: {detailMed.expiredStock} • Quar:{" "}
                  {detailMed.quarantinedStock}
                </div>
              </div>
            </div>

            <div>
              <div className="mb-1.5 text-xs font-semibold text-ink">
                Batch Inventory ({detailBatches.length})
              </div>
              {detailBatches.length === 0 ? (
                <div className="rounded border border-border p-3 text-center text-2xs text-ink-muted">
                  No batches recorded yet. Receive stock via Purchases or add an opening batch in Inventory.
                </div>
              ) : (
                <div className="max-h-52 overflow-auto rounded border border-border">
                  <table className="w-full border-collapse text-left text-2xs">
                    <thead className="bg-surface-muted font-semibold text-ink-muted">
                      <tr className="border-b border-border">
                        <th className="px-2 py-1.5">Batch #</th>
                        <th className="px-2 py-1.5">Expiry</th>
                        <th className="px-2 py-1.5">State</th>
                        <th className="px-2 py-1.5 text-right">Qty</th>
                        <th className="px-2 py-1.5 text-right">Cost</th>
                        <th className="px-2 py-1.5 text-right">Sell</th>
                      </tr>
                    </thead>
                    <tbody className="divide-y divide-border">
                      {detailBatches.map((b) => (
                        <tr key={b.id}>
                          <td className="px-2 py-1 font-mono font-medium">{b.batchNumber}</td>
                          <td className="px-2 py-1 font-mono">{b.expiryDate}</td>
                          <td className="px-2 py-1">{b.expiryState}</td>
                          <td className="px-2 py-1 text-right font-mono">{b.quantityOnHand}</td>
                          <td className="px-2 py-1 text-right font-mono">
                            {formatMoneyMinor(b.purchaseCostMinor, currencySymbol)}
                          </td>
                          <td className="px-2 py-1 text-right font-mono">
                            {formatMoneyMinor(b.sellingPriceMinor, currencySymbol)}
                          </td>
                        </tr>
                      ))}
                    </tbody>
                  </table>
                </div>
              )}
            </div>
          </div>
        )}
      </Dialog>

      <CsvImportDialog
        open={csvOpen}
        currencySymbol={currencySymbol}
        onClose={() => setCsvOpen(false)}
        onImported={loadAll}
      />
    </div>
  );
}
