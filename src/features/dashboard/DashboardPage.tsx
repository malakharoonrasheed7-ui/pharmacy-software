import { useCallback, useEffect, useState } from "react";
import {
  AlertTriangle,
  ArrowRight,
  RefreshCw,
  ShieldCheck,
} from "lucide-react";
import { Badge } from "@/components/ui/Badge";
import { Button } from "@/components/ui/Button";
import { Card } from "@/components/ui/Card";
import { Input } from "@/components/ui/Input";
import { Select } from "@/components/ui/Select";
import { formatMoneyMinor } from "@/lib/format";
import { dashboardApi, IpcError, taxonomyApi } from "@/lib/ipc";
import type { NavSectionId, PharmacyProfile, SystemHealth } from "@/types/core";
import type { Branch } from "@/types/inventory";
import type { DashboardSummary } from "@/types/phase7";

type PresetKey = "today" | "yesterday" | "7d" | "30d" | "month" | "custom";

function computePresetRange(preset: PresetKey): { from: string; to: string } {
  const now = new Date();
  const fmt = (d: Date) => d.toISOString().slice(0, 10);
  const today = fmt(now);
  if (preset === "today") return { from: today, to: today };
  if (preset === "yesterday") {
    const y = new Date(now);
    y.setDate(y.getDate() - 1);
    const ys = fmt(y);
    return { from: ys, to: ys };
  }
  if (preset === "7d") {
    const d = new Date(now);
    d.setDate(d.getDate() - 6);
    return { from: fmt(d), to: today };
  }
  if (preset === "30d") {
    const d = new Date(now);
    d.setDate(d.getDate() - 29);
    return { from: fmt(d), to: today };
  }
  const mStart = new Date(now.getFullYear(), now.getMonth(), 1);
  return { from: fmt(mStart), to: today };
}

export function DashboardPage({
  pharmacy,
  health,
  onNavigate,
}: {
  pharmacy: PharmacyProfile | null;
  health: SystemHealth;
  onNavigate: (section: NavSectionId) => void;
}) {
  const currencySymbol = pharmacy?.currencySymbol ?? "Rs.";
  const [preset, setPreset] = useState<PresetKey>("today");
  const initialRange = computePresetRange("today");
  const [dateFrom, setDateFrom] = useState(initialRange.from);
  const [dateTo, setDateTo] = useState(initialRange.to);
  const [branchId, setBranchId] = useState("");
  const [branches, setBranches] = useState<Branch[]>([]);
  const [summary, setSummary] = useState<DashboardSummary | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);

  const fetchDashboard = useCallback(
    () =>
      Promise.all([
        dashboardApi.getSummary({
          dateFrom: dateFrom || undefined,
          dateTo: dateTo || undefined,
          branchId: branchId || undefined,
        }),
        taxonomyApi.listBranches(),
      ]),
    [dateFrom, dateTo, branchId]
  );

  useEffect(() => {
    let cancelled = false;
    void fetchDashboard()
      .then(([sum, br]) => {
        if (cancelled) return;
        setSummary(sum);
        setBranches(br);
        setError(null);
      })
      .catch((err: unknown) => {
        if (cancelled) return;
        setError(err instanceof IpcError ? err.message : "Failed to load dashboard.");
      })
      .finally(() => {
        if (!cancelled) setLoading(false);
      });
    return () => {
      cancelled = true;
    };
  }, [fetchDashboard]);

  const handlePreset = (next: PresetKey) => {
    setPreset(next);
    if (next !== "custom") {
      const r = computePresetRange(next);
      setDateFrom(r.from);
      setDateTo(r.to);
    }
  };

  const handleRefresh = () => {
    setLoading(true);
    void fetchDashboard()
      .then(([sum, br]) => {
        setSummary(sum);
        setBranches(br);
        setError(null);
      })
      .catch((err: unknown) => {
        setError(err instanceof IpcError ? err.message : "Failed to refresh dashboard.");
      })
      .finally(() => setLoading(false));
  };

  const maxTrend = Math.max(
    1,
    ...(summary?.dailyTrend.map((d) => d.netSalesMinor) ?? [1])
  );

  return (
    <div className="space-y-3">
      {/* Filter Header */}
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div>
          <h1 className="text-base font-semibold text-ink">
            {pharmacy?.name ?? "PharmaDesk"} — Operations Dashboard
          </h1>
          <p className="text-2xs text-ink-muted">
            Offline SQLite KPIs • DB Integrity:{" "}
            <span className={health.integrityOk ? "text-emerald-700" : "text-red-700"}>
              {health.integrityOk ? "Verified" : health.integrityMessage}
            </span>
          </p>
        </div>
        <div className="flex flex-wrap items-center gap-1.5">
          {(
            [
              ["today", "Today"],
              ["yesterday", "Yesterday"],
              ["7d", "7 Days"],
              ["30d", "30 Days"],
              ["month", "This Month"],
              ["custom", "Custom"],
            ] as const
          ).map(([key, label]) => (
            <button
              key={key}
              type="button"
              onClick={() => handlePreset(key)}
              className={`rounded px-2 py-1 text-2xs font-medium ${
                preset === key
                  ? "bg-accent text-white"
                  : "border border-border bg-white text-ink-secondary hover:bg-surface-subtle"
              }`}
            >
              {label}
            </button>
          ))}
          {preset === "custom" && (
            <>
              <Input
                type="date"
                value={dateFrom}
                onChange={(e) => setDateFrom(e.target.value)}
              />
              <Input
                type="date"
                value={dateTo}
                onChange={(e) => setDateTo(e.target.value)}
              />
            </>
          )}
          {branches.length > 1 && (
            <Select
              value={branchId}
              onChange={(e) => setBranchId(e.target.value)}
              options={[
                { value: "", label: "All Branches" },
                ...branches.map((b) => ({ value: b.id, label: b.name })),
              ]}
            />
          )}
          <Button size="sm" variant="secondary" onClick={handleRefresh} disabled={loading}>
            <RefreshCw className={`h-3.5 w-3.5 ${loading ? "animate-spin" : ""}`} />
            Refresh
          </Button>
        </div>
      </div>

      {error && (
        <div className="rounded border border-red-200 bg-red-50 px-3 py-2 text-xs text-red-700">
          {error}
        </div>
      )}

      {/* Compact KPI Grid */}
      {summary && (
        <>
          <div className="grid grid-cols-2 gap-2 sm:grid-cols-3 lg:grid-cols-6">
            <Card className="p-2.5">
              <div className="text-2xs text-ink-muted">Net Sales ({summary.saleCount})</div>
              <div className="font-mono text-sm font-bold text-ink">
                {formatMoneyMinor(summary.netSalesMinor, currencySymbol)}
              </div>
            </Card>
            <Card className="p-2.5">
              <div className="text-2xs text-ink-muted">Gross Profit (Actual Cost)</div>
              <div className="font-mono text-sm font-bold text-emerald-700">
                {summary.grossProfitMinor !== null
                  ? formatMoneyMinor(summary.grossProfitMinor, currencySymbol)
                  : "Restricted"}
              </div>
            </Card>
            <Card className="p-2.5">
              <div className="text-2xs text-ink-muted">Purchases (GRN)</div>
              <div className="font-mono text-sm font-bold text-ink">
                {formatMoneyMinor(summary.purchaseValueMinor, currencySymbol)}
              </div>
            </Card>
            <Card className="p-2.5">
              <div className="text-2xs text-ink-muted">Cash Collections</div>
              <div className="font-mono text-sm font-bold text-ink">
                {formatMoneyMinor(summary.cashCollectionsMinor, currencySymbol)}
              </div>
            </Card>
            <Card className="p-2.5">
              <div className="text-2xs text-ink-muted">Returns & Refunds</div>
              <div className="font-mono text-sm font-bold text-amber-700">
                {formatMoneyMinor(summary.refundsMinor, currencySymbol)}
              </div>
            </Card>
            <Card className="p-2.5">
              <div className="text-2xs text-ink-muted">Inventory Valuation</div>
              <div className="font-mono text-sm font-bold text-ink">
                {summary.inventoryValuationMinor !== null
                  ? formatMoneyMinor(summary.inventoryValuationMinor, currencySymbol)
                  : "Restricted"}
              </div>
            </Card>

            <Card className="p-2.5">
              <div className="text-2xs text-ink-muted">Active Medicines</div>
              <div className="font-mono text-sm font-bold text-ink">
                {summary.totalMedicines}
              </div>
            </Card>
            <Card className="p-2.5">
              <div className="text-2xs text-ink-muted">Low Stock</div>
              <div
                className={`font-mono text-sm font-bold ${
                  summary.lowStockCount > 0 ? "text-amber-700" : "text-ink"
                }`}
              >
                {summary.lowStockCount}
              </div>
            </Card>
            <Card className="p-2.5">
              <div className="text-2xs text-ink-muted">Near-Expiry Batches</div>
              <div
                className={`font-mono text-sm font-bold ${
                  summary.nearExpiryBatchCount > 0 ? "text-amber-700" : "text-ink"
                }`}
              >
                {summary.nearExpiryBatchCount}
              </div>
            </Card>
            <Card className="p-2.5">
              <div className="text-2xs text-ink-muted">Expired Batches</div>
              <div
                className={`font-mono text-sm font-bold ${
                  summary.expiredBatchCount > 0 ? "text-red-700" : "text-ink"
                }`}
              >
                {summary.expiredBatchCount}
              </div>
            </Card>
            <Card className="p-2.5">
              <div className="text-2xs text-ink-muted">Customer Receivables</div>
              <div className="font-mono text-sm font-bold text-ink">
                {summary.outstandingArMinor !== null
                  ? formatMoneyMinor(summary.outstandingArMinor, currencySymbol)
                  : "Restricted"}
              </div>
            </Card>
            <Card className="p-2.5">
              <div className="text-2xs text-ink-muted">Supplier Payables</div>
              <div className="font-mono text-sm font-bold text-ink">
                {summary.outstandingApMinor !== null
                  ? formatMoneyMinor(summary.outstandingApMinor, currencySymbol)
                  : "Restricted"}
              </div>
            </Card>
          </div>

          <div className="grid gap-3 lg:grid-cols-12">
            {/* Alerts & Trend */}
            <div className="space-y-3 lg:col-span-5">
              <Card className="p-3">
                <div className="mb-2 flex items-center justify-between">
                  <span className="text-xs font-semibold text-ink">
                    Actionable Alerts ({summary.alerts.length})
                  </span>
                  {summary.alerts.length === 0 && (
                    <Badge tone="green">
                      <ShieldCheck className="mr-1 h-3 w-3" />
                      All Clear
                    </Badge>
                  )}
                </div>
                {summary.alerts.length === 0 ? (
                  <p className="text-2xs text-ink-muted">
                    No active stock, expiry, accounting, or integrity warnings.
                  </p>
                ) : (
                  <div className="space-y-1.5">
                    {summary.alerts.map((al) => (
                      <div
                        key={al.code}
                        className="flex items-center justify-between gap-2 rounded border border-border bg-surface-muted px-2.5 py-1.5 text-2xs"
                      >
                        <div className="flex items-start gap-2">
                          <AlertTriangle
                            className={`mt-0.5 h-3.5 w-3.5 shrink-0 ${
                              al.severity === "CRITICAL"
                                ? "text-red-600"
                                : al.severity === "WARN"
                                  ? "text-amber-600"
                                  : "text-blue-600"
                            }`}
                          />
                          <div>
                            <div className="font-semibold text-ink">{al.title}</div>
                            <div className="text-ink-muted">{al.message}</div>
                          </div>
                        </div>
                        {al.targetSection && (
                          <Button
                            size="sm"
                            variant="ghost"
                            onClick={() =>
                              onNavigate(al.targetSection as NavSectionId)
                            }
                          >
                            Open
                            <ArrowRight className="h-3 w-3" />
                          </Button>
                        )}
                      </div>
                    ))}
                  </div>
                )}
              </Card>

              <Card className="p-3">
                <div className="mb-2 text-xs font-semibold text-ink">
                  Daily Sales Trend
                </div>
                {summary.dailyTrend.length === 0 ? (
                  <p className="text-2xs text-ink-muted">
                    No completed sales in the selected window.
                  </p>
                ) : (
                  <div className="space-y-1.5">
                    {summary.dailyTrend.map((pt) => {
                      const pct = Math.max(
                        4,
                        Math.round((pt.netSalesMinor / maxTrend) * 100)
                      );
                      return (
                        <div key={pt.date} className="space-y-0.5 text-2xs">
                          <div className="flex justify-between font-mono">
                            <span>{pt.date}</span>
                            <span>
                              {pt.saleCount} inv •{" "}
                              {formatMoneyMinor(pt.netSalesMinor, currencySymbol)}
                            </span>
                          </div>
                          <div className="h-2 w-full rounded bg-surface-muted">
                            <div
                              className="h-2 rounded bg-accent"
                              style={{ width: `${pct}%` }}
                            />
                          </div>
                        </div>
                      );
                    })}
                  </div>
                )}
              </Card>
            </div>

            {/* Recent Activity */}
            <Card className="overflow-auto lg:col-span-7">
              <div className="border-b border-border px-3 py-2 text-xs font-semibold text-ink">
                Recent Activity
              </div>
              <table className="w-full text-left text-2xs">
                <thead className="bg-surface-muted font-semibold text-ink-muted">
                  <tr>
                    <th className="px-2.5 py-1.5">Type</th>
                    <th className="px-2.5 py-1.5">Reference</th>
                    <th className="px-2.5 py-1.5">Date</th>
                    <th className="px-2.5 py-1.5">Party / Category</th>
                    <th className="px-2.5 py-1.5 text-right">Amount</th>
                    <th className="px-2.5 py-1.5">Status</th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-border">
                  {summary.recentActivity.length === 0 ? (
                    <tr>
                      <td
                        colSpan={6}
                        className="px-3 py-6 text-center text-ink-muted"
                      >
                        No recent transactions recorded yet.
                      </td>
                    </tr>
                  ) : (
                    summary.recentActivity.map((act, idx) => (
                      <tr key={`${act.kind}-${act.reference}-${idx}`}>
                        <td className="px-2.5 py-1 font-mono">{act.kind}</td>
                        <td className="px-2.5 py-1 font-mono font-medium">
                          {act.reference}
                        </td>
                        <td className="px-2.5 py-1">{act.date}</td>
                        <td className="px-2.5 py-1">{act.party}</td>
                        <td className="px-2.5 py-1 text-right font-mono">
                          {formatMoneyMinor(act.amountMinor, currencySymbol)}
                        </td>
                        <td className="px-2.5 py-1">
                          <Badge tone="neutral">{act.status}</Badge>
                        </td>
                      </tr>
                    ))
                  )}
                </tbody>
              </table>
            </Card>
          </div>
        </>
      )}
    </div>
  );
}
