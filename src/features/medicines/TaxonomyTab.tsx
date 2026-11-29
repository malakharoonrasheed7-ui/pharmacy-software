import { useState, type FormEvent } from "react";
import { Plus, Pencil, Trash2 } from "lucide-react";
import { Badge } from "@/components/ui/Badge";
import { Button } from "@/components/ui/Button";
import { DataTable, type ColumnDef } from "@/components/ui/DataTable";
import { Dialog } from "@/components/ui/Dialog";
import { Input } from "@/components/ui/Input";
import { Textarea } from "@/components/ui/Textarea";
import { useToast } from "@/components/ui/Toast";
import { IpcError, taxonomyApi } from "@/lib/ipc";
import type {
  Category,
  GenericMedicine,
  Manufacturer,
  MedicineUnit,
} from "@/types/inventory";

export type TaxonomyKind = "category" | "manufacturer" | "generic" | "unit";

interface TaxonomyTabProps {
  kind: TaxonomyKind;
  canManage: boolean;
  categories: Category[];
  manufacturers: Manufacturer[];
  generics: GenericMedicine[];
  units: MedicineUnit[];
  onRefresh: () => Promise<void>;
}

export function TaxonomyTab({
  kind,
  canManage,
  categories,
  manufacturers,
  generics,
  units,
  onRefresh,
}: TaxonomyTabProps) {
  const { notify } = useToast();
  const [search, setSearch] = useState("");
  const [dialogOpen, setDialogOpen] = useState(false);
  const [editId, setEditId] = useState<string | undefined>(undefined);
  const [name, setName] = useState("");
  const [secondary, setSecondary] = useState("");
  const [tertiary, setTertiary] = useState("");
  const [address, setAddress] = useState("");
  const [conversion, setConversion] = useState("1");
  const [isActive, setIsActive] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);

  const label =
    kind === "category"
      ? "Category"
      : kind === "manufacturer"
        ? "Manufacturer"
        : kind === "generic"
          ? "Generic Medicine"
          : "Unit";

  const openCreate = () => {
    setEditId(undefined);
    setName("");
    setSecondary("");
    setTertiary("");
    setAddress("");
    setConversion("1");
    setIsActive(true);
    setError(null);
    setDialogOpen(true);
  };

  const handleDelete = async (id: string, itemName: string) => {
    try {
      await taxonomyApi.deleteRecord(kind, id);
      notify({ tone: "success", title: `${label} deleted`, message: itemName });
      await onRefresh();
    } catch (err) {
      notify({
        tone: "error",
        title: `Cannot delete ${label.toLowerCase()}`,
        message: err instanceof IpcError ? err.message : "Operation failed.",
      });
    }
  };

  const handleSubmit = async (e: FormEvent) => {
    e.preventDefault();
    setError(null);
    setSaving(true);
    try {
      if (kind === "category") {
        await taxonomyApi.upsertCategory({
          id: editId,
          name,
          description: secondary || undefined,
          isActive,
        });
      } else if (kind === "manufacturer") {
        await taxonomyApi.upsertManufacturer({
          id: editId,
          name,
          country: secondary || undefined,
          contactInfo: tertiary || undefined,
          address: address || undefined,
          isActive,
        });
      } else if (kind === "generic") {
        await taxonomyApi.upsertGeneric({
          id: editId,
          name,
          therapeuticClass: secondary || undefined,
          description: tertiary || undefined,
          isActive,
        });
      } else {
        const factor = Number.parseInt(conversion, 10);
        if (!Number.isFinite(factor) || factor <= 0) {
          setError("Conversion factor must be a positive integer.");
          setSaving(false);
          return;
        }
        await taxonomyApi.upsertUnit({
          id: editId,
          name,
          abbreviation: secondary,
          conversionFactor: factor,
          isActive,
        });
      }
      notify({ tone: "success", title: `${label} saved`, message: name });
      setDialogOpen(false);
      await onRefresh();
    } catch (err) {
      setError(err instanceof IpcError ? err.message : "Save failed.");
    } finally {
      setSaving(false);
    }
  };

  const q = search.trim().toLowerCase();

  type Row = {
    id: string;
    name: string;
    col2: string;
    col3: string;
    medicineCount: number;
    isActive: boolean;
    onEdit: () => void;
  };

  const rows: Row[] =
    kind === "category"
      ? categories
          .filter((c) => !q || c.name.toLowerCase().includes(q))
          .map((c) => ({
            id: c.id,
            name: c.name,
            col2: c.description ?? "—",
            col3: "",
            medicineCount: c.medicineCount,
            isActive: c.isActive,
            onEdit: () => {
              setEditId(c.id);
              setName(c.name);
              setSecondary(c.description ?? "");
              setIsActive(c.isActive);
              setError(null);
              setDialogOpen(true);
            },
          }))
      : kind === "manufacturer"
        ? manufacturers
            .filter((m) => !q || m.name.toLowerCase().includes(q))
            .map((m) => ({
              id: m.id,
              name: m.name,
              col2: [m.country, m.contactInfo].filter(Boolean).join(" • ") || "—",
              col3: m.address ?? "—",
              medicineCount: m.medicineCount,
              isActive: m.isActive,
              onEdit: () => {
                setEditId(m.id);
                setName(m.name);
                setSecondary(m.country ?? "");
                setTertiary(m.contactInfo ?? "");
                setAddress(m.address ?? "");
                setIsActive(m.isActive);
                setError(null);
                setDialogOpen(true);
              },
            }))
        : kind === "generic"
          ? generics
              .filter((g) => !q || g.name.toLowerCase().includes(q))
              .map((g) => ({
                id: g.id,
                name: g.name,
                col2: g.therapeuticClass ?? "—",
                col3: g.description ?? "—",
                medicineCount: g.medicineCount,
                isActive: g.isActive,
                onEdit: () => {
                  setEditId(g.id);
                  setName(g.name);
                  setSecondary(g.therapeuticClass ?? "");
                  setTertiary(g.description ?? "");
                  setIsActive(g.isActive);
                  setError(null);
                  setDialogOpen(true);
                },
              }))
          : units
              .filter((u) => !q || u.name.toLowerCase().includes(q))
              .map((u) => ({
                id: u.id,
                name: u.name,
                col2: u.abbreviation,
                col3: `×${u.conversionFactor}`,
                medicineCount: u.medicineCount,
                isActive: u.isActive,
                onEdit: () => {
                  setEditId(u.id);
                  setName(u.name);
                  setSecondary(u.abbreviation);
                  setConversion(String(u.conversionFactor));
                  setIsActive(u.isActive);
                  setError(null);
                  setDialogOpen(true);
                },
              }));

  const columns: ColumnDef<Row>[] = [
    {
      key: "name",
      header: "Name",
      sortValue: (r) => r.name,
      render: (r) => <span className="font-medium text-ink">{r.name}</span>,
    },
    {
      key: "col2",
      header:
        kind === "category"
          ? "Description"
          : kind === "manufacturer"
            ? "Country / Contact"
            : kind === "generic"
              ? "Therapeutic Class"
              : "Abbreviation",
      render: (r) => <span className="text-ink-secondary">{r.col2}</span>,
    },
    ...(kind !== "category"
      ? [
          {
            key: "col3",
            header:
              kind === "manufacturer"
                ? "Address"
                : kind === "generic"
                  ? "Description"
                  : "Pack Factor",
            render: (r: Row) => <span className="text-ink-secondary">{r.col3}</span>,
          },
        ]
      : []),
    {
      key: "medCount",
      header: "Medicines",
      align: "right",
      sortValue: (r) => r.medicineCount,
      render: (r) => r.medicineCount,
    },
    {
      key: "status",
      header: "Status",
      render: (r) => (
        <Badge tone={r.isActive ? "green" : "neutral"}>
          {r.isActive ? "Active" : "Inactive"}
        </Badge>
      ),
    },
    ...(canManage
      ? [
          {
            key: "actions",
            header: "Actions",
            align: "right" as const,
            render: (r: Row) => (
              <div className="inline-flex items-center gap-1">
                <Button variant="ghost" size="sm" onClick={r.onEdit}>
                  <Pencil className="h-3 w-3" />
                  Edit
                </Button>
                <Button
                  variant="ghost"
                  size="sm"
                  onClick={() => void handleDelete(r.id, r.name)}
                  title={
                    r.medicineCount > 0
                      ? "Referenced by medicines; deactivate via Edit"
                      : "Delete unreferenced record"
                  }
                >
                  <Trash2 className="h-3 w-3 text-red-600" />
                </Button>
              </div>
            ),
          },
        ]
      : []),
  ];

  return (
    <>
      <DataTable
        rows={rows}
        columns={columns}
        rowKey={(r) => r.id}
        searchText={search}
        onSearchChange={setSearch}
        searchPlaceholder={`Search ${label.toLowerCase()}...`}
        pageSize={12}
        toolbarRight={
          canManage && (
            <Button size="sm" onClick={openCreate}>
              <Plus className="h-3.5 w-3.5" />
              Add {label}
            </Button>
          )
        }
      />

      <Dialog
        open={dialogOpen}
        title={editId ? `Edit ${label}` : `Add ${label}`}
        onClose={() => setDialogOpen(false)}
      >
        <form onSubmit={handleSubmit} className="space-y-3">
          {error && (
            <div className="rounded border border-red-200 bg-red-50 px-3 py-1.5 text-xs text-red-700">
              {error}
            </div>
          )}

          <Input
            label={`${label} Name *`}
            value={name}
            onChange={(e) => setName(e.target.value)}
            required
            autoFocus
          />

          {kind === "category" && (
            <Textarea
              label="Description"
              value={secondary}
              onChange={(e) => setSecondary(e.target.value)}
              rows={2}
            />
          )}

          {kind === "manufacturer" && (
            <>
              <div className="grid grid-cols-2 gap-2.5">
                <Input
                  label="Country"
                  value={secondary}
                  onChange={(e) => setSecondary(e.target.value)}
                />
                <Input
                  label="Contact Info"
                  value={tertiary}
                  onChange={(e) => setTertiary(e.target.value)}
                />
              </div>
              <Input
                label="Address"
                value={address}
                onChange={(e) => setAddress(e.target.value)}
              />
            </>
          )}

          {kind === "generic" && (
            <>
              <Input
                label="Therapeutic Class"
                value={secondary}
                onChange={(e) => setSecondary(e.target.value)}
              />
              <Textarea
                label="Description"
                value={tertiary}
                onChange={(e) => setTertiary(e.target.value)}
                rows={2}
              />
            </>
          )}

          {kind === "unit" && (
            <div className="grid grid-cols-2 gap-2.5">
              <Input
                label="Abbreviation *"
                value={secondary}
                onChange={(e) => setSecondary(e.target.value)}
                placeholder="e.g. Tab"
                required
              />
              <Input
                label="Conversion Factor *"
                type="number"
                min={1}
                value={conversion}
                onChange={(e) => setConversion(e.target.value)}
                required
              />
            </div>
          )}

          <label className="flex items-center gap-2 text-xs text-ink-secondary">
            <input
              type="checkbox"
              checked={isActive}
              onChange={(e) => setIsActive(e.target.checked)}
              className="rounded border-border"
            />
            Active (available for selection)
          </label>

          <div className="flex justify-end gap-2 border-t border-border pt-3">
            <Button
              variant="secondary"
              size="sm"
              onClick={() => setDialogOpen(false)}
            >
              Cancel
            </Button>
            <Button type="submit" size="sm" disabled={saving}>
              {saving ? "Saving..." : "Save"}
            </Button>
          </div>
        </form>
      </Dialog>
    </>
  );
}
