import { useCallback, useEffect, useMemo, useState, type FormEvent } from "react";
import { AlertTriangle, RotateCcw, ShieldAlert, Trash2 } from "lucide-react";
import { Badge } from "@/components/ui/Badge";
import { Button } from "@/components/ui/Button";
import { Card } from "@/components/ui/Card";
import { DataTable, type ColumnDef } from "@/components/ui/DataTable";
import { Dialog } from "@/components/ui/Dialog";
import { Select } from "@/components/ui/Select";
import { Textarea } from "@/components/ui/Textarea";
import { useToast } from "@/components/ui/Toast";
import { cn } from "@/lib/cn";
import { formatMoneyMinor } from "@/lib/format";
import { inventoryApi, IpcError } from "@/lib/ipc";
import type { PharmacyProfile, SessionUser } from "@/types/core";
import type { Batch, ExpiryState } from "@/types/inventory";

type ExpiryFilterKey =
  | "NEAR_EXPIRY"
  | "EXPIRED"
  | "QUARANTINED"
  | "WRITTEN_OFF"
  | "SELLABLE"
  | "ALL";

export function ExpiryPage({
  pharmacy,
  session,
}: {
  pharmacy: PharmacyProfile | null;
  session: SessionUser;
}) {
  const { notify } = useToast();
  const perms = useMemo(() => new Set(session.permissions), [session.permissions]);
  const canQuarantine =
    perms.has("inventory.expiry.quarantine") || perms.has("inventory.adjust");
  const canWriteOff = perms.has("inventory.expiry.writeoff");
  const currencySymbol = pharmacy?.currencySymbol ?? "Rs.";

  const [warningDays, setWarningDays] = useState("90");
  const [filterKey, setFilterKey] = useState<ExpiryFilterKey>("NEAR_EXPIRY");
  const [search, setSearch] = useState("");
  const [allBatches, setAllBatches] = useState<Batch[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);

  const [actionBatch, setActionBatch] = useState<Batch | null>(null);
  const [actionMode, setActionMode] = useState<"quarantine" | "release" | "writeoff">(
    "quarantine"
  );
  const [reason, setReason] = useState("");
  const [actionErr, setActionErr] = useState<string | null>(null);
  const [submitting, setSubmitting] = useState(false);

  const loadBatches = useCallback(async () => {
    setError(null);
    setLoading(true);
    try {
      const days = Number.parseInt(warningDays, 10);
      const list = await inventoryApi.listBatches({
        warningDays: Number.isFinite(days) && days > 0 ? days : 90,
        search: search.trim() || undefined,
      });
      setAllBatches(list);
    } catch (err) {
      setError(err instanceof IpcError ? err.message : "Failed to load expiry data.");
    } finally {
      setLoading(false);
    }
  }, [warningDays, search]);

  useEffect(() => {
    let cancelled = false;
    const days = Number.parseInt(warningDays, 10);
    void inventoryApi
      .listBatches({
        warningDays: Number.isFinite(days) && days > 0 ? days : 90,
        search: search.trim() || undefined,
      })
      .then((list) => {
        if (!cancelled) {
          setAllBatches(list);
          setError(null);
          setLoading(false);
        }
      })
      .catch((err: unknown) => {
        if (!cancelled) {
          setError(err instanceof IpcError ? err.message : "Failed to load expiry data.");
          setLoading(false);
        }
      });
    return () => {
      cancelled = true;
    };
  }, [warningDays, search]);

  const counts = useMemo(() => {
    const map: Record<ExpiryState, number> = {
      SELLABLE: 0,
      NEAR_EXPIRY: 0,
      EXPIRED: 0,
      QUARANTINED: 0,
      WRITTEN_OFF: 0,
      DEPLETED: 0,
    };
    allBatches.forEach((b) => {
      map[b.expiryState] += 1;
    });
    return map;
  }, [allBatches]);

  const visibleBatches = useMemo(() => {
    if (filterKey === "ALL") return allBatches;
    return allBatches.filter((b) => b.expiryState === filterKey);
  }, [allBatches, filterKey]);

  const openAction = (batch: Batch, mode: "quarantine" | "release" | "writeoff") => {
    setActionBatch(batch);
    setActionMode(mode);
    setReason("");
    setActionErr(null);
  };

  const handleActionSubmit = async (e: FormEvent) => {
    e.preventDefault();
    if (!actionBatch) return;
    if (reason.trim().length < 3) {
      setActionErr("Please enter a reason (at least 3 characters).");
      return;
    }
    setActionErr(null);
    setSubmitting(true);
    try {
      if (actionMode === "quarantine") {
        await inventoryApi.quarantineBatch(actionBatch.id, reason.trim());
        notify({ tone: "info", title: "Batch Quarantined", message: actionBatch.batchNumber });
      } else if (actionMode === "release") {
        await inventoryApi.restoreQuarantinedBatch(actionBatch.id, reason.trim());
        notify({ tone: "success", title: "Quarantine Released", message: actionBatch.batchNumber });
      } else {
        await inventoryApi.writeOffBatch(actionBatch.id, reason.trim(), actionBatch.branchId);
        notify({ tone: "success", title: "Batch Written Off", message: actionBatch.batchNumber });
      }
      setActionBatch(null);
      await loadBatches();
    } catch (err) {
      setActionErr(err instanceof IpcError ? err.message : "Action failed.");
    } finally {
      setSubmitting(false);
    }
  };

  const columns: ColumnDef<Batch>[] = [
    {
      key: "medicine",
      header: "Medicine / Batch",
      sortValue: (b) => b.medicineName,
      render: (b) => (
        <div>
          <div className="font-medium text-ink">{b.medicineName}</div>
          <div className="font-mono text-2xs text-ink-muted">
            Batch {b.batchNumber} • {b.branchName}
          </div>
        </div>
      ),
    },
    {
      key: "expiry",
      header: "Expiry",
      sortValue: (b) => b.expiryDate,
      render: (b) => (
        <div className="font-mono text-2xs">
          <div>{b.expiryDate}</div>
          <div className={b.daysToExpiry < 0 ? "text-red-700" : "text-amber-700"}>
            {b.daysToExpiry >= 0 ? `In ${b.daysToExpiry} days` : `Expired ${Math.abs(b.daysToExpiry)}d ago`}
          </div>
        </div>
      ),
    },
    {
      key: "state",
      header: "Status",
      render: (b) => (
        <Badge
          tone={
            b.expiryState === "SELLABLE"
              ? "green"
              : b.expiryState === "NEAR_EXPIRY"
                ? "amber"
                : b.expiryState === "EXPIRED" || b.expiryState === "WRITTEN_OFF"
                  ? "red"
                  : "neutral"
          }
        >
          {b.expiryState}
        </Badge>
      ),
    },
    {
      key: "qty",
      header: "Qty on Hand",
      align: "right",
      sortValue: (b) => b.quantityOnHand,
      render: (b) => <span className="font-mono">{b.quantityOnHand}</span>,
    },
    {
      key: "costValue",
      header: "Cost Value",
      align: "right",
      sortValue: (b) => b.costValueMinor,
      render: (b) => formatMoneyMinor(b.costValueMinor, currencySymbol),
    },
    {
      key: "notes",
      header: "Quarantine / Write-Off Note",
      render: (b) => (
        <span className="text-2xs text-ink-secondary">
          {b.writtenOffReason ?? b.quarantineReason ?? "—"}
        </span>
      ),
    },
    {
      key: "actions",
      header: "Actions",
      align: "right",
      render: (b) => (
        <div className="inline-flex items-center gap-1">
          {canQuarantine && (b.expiryState === "NEAR_EXPIRY" || b.expiryState === "SELLABLE" || b.expiryState === "EXPIRED") && (
            <Button
              variant="secondary"
              size="sm"
              onClick={() => openAction(b, "quarantine")}
              title="Quarantine Batch"
            >
              <ShieldAlert className="h-3 w-3" />
              Quarantine
            </Button>
          )}
          {canQuarantine && b.expiryState === "QUARANTINED" && (
            <Button
              variant="secondary"
              size="sm"
              onClick={() => openAction(b, "release")}
              title="Release Quarantine"
            >
              <RotateCcw className="h-3 w-3" />
              Release
            </Button>
          )}
          {canWriteOff && b.expiryState !== "WRITTEN_OFF" && (
            <Button
              variant="danger"
              size="sm"
              onClick={() => openAction(b, "writeoff")}
              title="Write Off Batch"
            >
              <Trash2 className="h-3 w-3" />
              Write Off
            </Button>
          )}
        </div>
      ),
    },
  ];

  const filterButtons: { key: ExpiryFilterKey; label: string; count: number }[] = [
    { key: "NEAR_EXPIRY", label: "Expiring Soon (≤ 3 Months)", count: counts.NEAR_EXPIRY },
    { key: "EXPIRED", label: "Expired", count: counts.EXPIRED },
    { key: "QUARANTINED", label: "Quarantined", count: counts.QUARANTINED },
    { key: "WRITTEN_OFF", label: "Written Off", count: counts.WRITTEN_OFF },
    { key: "SELLABLE", label: "Sellable", count: counts.SELLABLE },
    { key: "ALL", label: "All Batches", count: allBatches.length },
  ];

  return (
    <div className="space-y-3">
      <Card className="p-2.5">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div className="flex flex-wrap items-center gap-1">
            {filterButtons.map((btn) => (
              <button
                key={btn.key}
                type="button"
                onClick={() => setFilterKey(btn.key)}
                className={cn(
                  "rounded px-2.5 py-1 text-xs font-medium transition-colors",
                  filterKey === btn.key
                    ? "bg-accent text-white"
                    : "border border-border bg-white text-ink-secondary hover:bg-surface-subtle hover:text-ink"
                )}
              >
                {btn.label} ({btn.count})
              </button>
            ))}
          </div>

          <div className="w-44">
            <Select
              label="Warning Period"
              value={warningDays}
              onChange={(e) => setWarningDays(e.target.value)}
              options={[
                { value: "30", label: "Within 30 days" },
                { value: "60", label: "Within 60 days" },
                { value: "90", label: "Within 90 days" },
                { value: "180", label: "Within 180 days" },
              ]}
            />
          </div>
        </div>
      </Card>

      <DataTable
        rows={visibleBatches}
        columns={columns}
        rowKey={(b) => b.id}
        searchText={search}
        onSearchChange={setSearch}
        searchPlaceholder="Filter by medicine or batch number..."
        loading={loading}
        error={error}
        emptyMessage="No batches match the selected expiry filter."
        pageSize={12}
      />

      <Dialog
        open={Boolean(actionBatch)}
        title={
          actionMode === "quarantine"
            ? `Quarantine Batch ${actionBatch?.batchNumber ?? ""}`
            : actionMode === "release"
              ? `Release Batch ${actionBatch?.batchNumber ?? ""}`
              : `Write Off Batch ${actionBatch?.batchNumber ?? ""}`
        }
        subtitle={
          actionMode === "writeoff"
            ? "Write-off zeroes remaining stock and records an immutable EXPIRED_WRITEOFF movement."
            : undefined
        }
        onClose={() => setActionBatch(null)}
      >
        <form onSubmit={handleActionSubmit} className="space-y-3">
          {actionMode === "writeoff" && (
            <div className="flex items-start gap-2 rounded border border-amber-200 bg-amber-50 p-2.5 text-2xs text-amber-800">
              <AlertTriangle className="mt-0.5 h-3.5 w-3.5 shrink-0" />
              <span>
                This will write off {actionBatch?.quantityOnHand ?? 0} unit(s) valued at{" "}
                {formatMoneyMinor(actionBatch?.costValueMinor ?? 0, currencySymbol)}. This action cannot be undone.
              </span>
            </div>
          )}

          {actionErr && (
            <div className="rounded border border-red-200 bg-red-50 px-3 py-1.5 text-xs text-red-700">
              {actionErr}
            </div>
          )}

          <Textarea
            label="Reason *"
            value={reason}
            onChange={(e) => setReason(e.target.value)}
            placeholder="Enter audit reason..."
            rows={3}
            required
            autoFocus
          />

          <div className="flex justify-end gap-2 border-t border-border pt-3">
            <Button variant="secondary" size="sm" onClick={() => setActionBatch(null)}>
              Cancel
            </Button>
            <Button
              type="submit"
              size="sm"
              variant={actionMode === "writeoff" ? "danger" : "primary"}
              disabled={submitting}
            >
              {submitting ? "Processing..." : "Confirm"}
            </Button>
          </div>
        </form>
      </Dialog>
    </div>
  );
}
