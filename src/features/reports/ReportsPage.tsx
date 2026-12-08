import { useCallback, useEffect, useMemo, useState } from "react";
import { CheckCircle2, Download, FileSpreadsheet, FileText, Search } from "lucide-react";
import { Badge } from "@/components/ui/Badge";
import { Button } from "@/components/ui/Button";
import { Card } from "@/components/ui/Card";
import { Input } from "@/components/ui/Input";
import { Select } from "@/components/ui/Select";
import { useToast } from "@/components/ui/Toast";
import { formatMoneyMinor } from "@/lib/format";
import { IpcError, reportsApi } from "@/lib/ipc";
import type { PharmacyProfile, SessionUser } from "@/types/core";
import type {
  AccountingReconciliation,
  ReportCell,
  ReportResult,
} from "@/types/phase7";

type ReportCategory =
  | "sales"
  | "purchases"
  | "inventory"
  | "customers"
  | "suppliers"
  | "prescriptions"
  | "financial";

const CATALOG: Record<ReportCategory, { key: string; label: string }[]> = {
  sales: [
    { key: "sales_daily", label: "Daily Sales Summary" },
    { key: "sales_weekly", label: "Weekly Sales Summary" },
    { key: "sales_monthly", label: "Monthly Sales Summary" },
    { key: "sales_by_medicine", label: "Sales by Medicine (Best Sellers)" },
    { key: "sales_by_category", label: "Sales by Category" },
    { key: "sales_by_cashier", label: "Sales by Cashier" },
    { key: "sales_by_customer", label: "Sales by Customer" },
    { key: "sales_by_payment_method", label: "Sales by Payment Method" },
    { key: "sales_returns", label: "Sales Returns & Refunds" },
    { key: "sales_discounts", label: "Discounts Report" },
    { key: "sales_credit", label: "Credit Sales Report" },
  ],
  purchases: [
    { key: "purchases_daily", label: "Goods Receipts & Purchases" },
    { key: "purchases_by_supplier", label: "Supplier-Wise Purchases" },
    { key: "purchases_by_medicine", label: "Medicine-Wise Purchases" },
    { key: "purchase_returns", label: "Purchase Returns" },
    { key: "purchases_unpaid", label: "Unpaid Supplier Invoices" },
    { key: "purchases_overdue", label: "Overdue Supplier Invoices" },
    { key: "supplier_payments", label: "Supplier Payment History" },
  ],
  inventory: [
    { key: "inventory_current", label: "Current Medicine Stock" },
    { key: "inventory_batches", label: "Batch-Wise Stock & Valuation" },
    { key: "inventory_low_stock", label: "Low-Stock Medicines" },
    { key: "inventory_out_of_stock", label: "Out-of-Stock Medicines" },
    { key: "inventory_fast_moving", label: "Fast-Moving Medicines" },
    { key: "inventory_dead_stock", label: "Dead Stock (No Sales)" },
    { key: "inventory_expiring", label: "Expiring Batches" },
    { key: "inventory_expired", label: "Expired Batches" },
    { key: "inventory_quarantined", label: "Quarantined Stock" },
    { key: "inventory_adjustments", label: "Stock Adjustments" },
    { key: "inventory_movements", label: "Stock Movement History" },
    { key: "inventory_transfers", label: "Stock Transfer History" },
  ],
  customers: [
    { key: "customers_balances", label: "Customer Balances & Credit" },
    { key: "customers_payments", label: "Customer Payment History" },
    { key: "customers_ar_aging", label: "Accounts Receivable Aging" },
  ],
  suppliers: [
    { key: "suppliers_balances", label: "Supplier Outstanding Balances" },
    { key: "suppliers_payments", label: "Supplier Payments" },
    { key: "suppliers_ap_aging", label: "Accounts Payable Summary" },
  ],
  prescriptions: [
    { key: "prescriptions_register", label: "Prescription Register" },
    { key: "prescriptions_pending", label: "Pending Verification" },
    { key: "prescriptions_verified", label: "Verified Prescriptions" },
    { key: "prescriptions_partial", label: "Partially Dispensed" },
    { key: "prescriptions_dispensed", label: "Completed Prescriptions" },
    { key: "prescriptions_expired", label: "Expired Prescriptions" },
    { key: "prescriptions_dispensings", label: "Dispensing History" },
  ],
  financial: [
    { key: "fin_trial_balance", label: "Trial Balance" },
    { key: "fin_profit_and_loss", label: "Profit & Loss" },
    { key: "fin_balance_sheet", label: "Balance Sheet" },
    { key: "fin_cash_bank", label: "Cash & Bank Summary" },
  ],
};

function downloadBytes(bytes: number[], fileName: string, mime: string) {
  const blob = new Blob([new Uint8Array(bytes)], { type: mime });
  const url = URL.createObjectURL(blob);
  const a = document.createElement("a");
  a.href = url;
  a.download = fileName;
  a.click();
  URL.revokeObjectURL(url);
}

export function ReportsPage({
  pharmacy,
  session,
}: {
  pharmacy: PharmacyProfile | null;
  session: SessionUser;
}) {
  const { notify } = useToast();
  const perms = useMemo(() => new Set(session.permissions), [session.permissions]);
  const { allowedCategories, canExport, canReconcile } = useMemo(() => {
    const hasAny = (...keys: string[]) => keys.some((k) => perms.has(k));
    const cats: { id: ReportCategory; label: string }[] = [];
    if (hasAny("reports.sales.view", "reports.view"))
      cats.push({ id: "sales", label: "Sales" });
    if (hasAny("reports.purchase.view", "reports.view"))
      cats.push({ id: "purchases", label: "Purchases" });
    if (hasAny("reports.inventory.view", "reports.view"))
      cats.push({ id: "inventory", label: "Inventory" });
    if (hasAny("reports.customer.view", "reports.view"))
      cats.push({ id: "customers", label: "Customers" });
    if (hasAny("reports.supplier.view", "reports.view"))
      cats.push({ id: "suppliers", label: "Suppliers" });
    if (hasAny("reports.prescription.view", "reports.view"))
      cats.push({ id: "prescriptions", label: "Prescriptions" });
    if (
      hasAny(
        "reports.accounting.view",
        "accounting.reports.view",
        "accounting.view",
        "reports.view"
      )
    ) {
      cats.push({ id: "financial", label: "Financial" });
    }
    return {
      allowedCategories: cats,
      canExport: hasAny("reports.export", "reports.view"),
      canReconcile: hasAny(
        "reports.accounting.view",
        "accounting.reports.view",
        "accounting.view",
        "reports.view"
      ),
    };
  }, [perms]);
  const currencySymbol = pharmacy?.currencySymbol ?? "Rs.";

  const [category, setCategory] = useState<ReportCategory>(
    allowedCategories[0]?.id ?? "sales"
  );
  const [reportKey, setReportKey] = useState(
    CATALOG[allowedCategories[0]?.id ?? "sales"][0]!.key
  );
  const [dateFrom, setDateFrom] = useState("");
  const [dateTo, setDateTo] = useState("");
  const [search, setSearch] = useState("");
  const [result, setResult] = useState<ReportResult | null>(null);
  const [recon, setRecon] = useState<AccountingReconciliation | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [exporting, setExporting] = useState<string | null>(null);

  const fetchReport = useCallback(
    () =>
      Promise.all([
        reportsApi.run({
          reportKey,
          dateFrom: dateFrom || undefined,
          dateTo: dateTo || undefined,
          search: search.trim() || undefined,
          limit: 200,
          offset: 0,
        }),
        canReconcile ? reportsApi.getReconciliation() : Promise.resolve(null),
      ]),
    [reportKey, dateFrom, dateTo, search, canReconcile]
  );

  useEffect(() => {
    let cancelled = false;
    void fetchReport()
      .then(([res, rec]) => {
        if (cancelled) return;
        setResult(res);
        setRecon(rec);
        setError(null);
      })
      .catch((err: unknown) => {
        if (cancelled) return;
        setError(err instanceof IpcError ? err.message : "Failed to run report.");
      })
      .finally(() => {
        if (!cancelled) setLoading(false);
      });
    return () => {
      cancelled = true;
    };
  }, [fetchReport]);

  const handleCategoryChange = (nextCat: ReportCategory) => {
    setCategory(nextCat);
    setReportKey(CATALOG[nextCat][0]!.key);
  };

  const handleExport = async (format: "csv" | "xlsx" | "pdf") => {
    setExporting(format);
    try {
      const res = await reportsApi.exportFile(
        {
          reportKey,
          dateFrom: dateFrom || undefined,
          dateTo: dateTo || undefined,
          search: search.trim() || undefined,
        },
        format
      );
      const mime =
        format === "csv"
          ? "text/csv;charset=utf-8;"
          : format === "xlsx"
            ? "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet"
            : "application/pdf";
      downloadBytes(res.bytes, res.fileName, mime);
      notify({
        tone: "success",
        title: `Exported ${format.toUpperCase()}`,
        message: `Saved ${res.fileName} (${res.rowCount} rows)`,
      });
    } catch (err) {
      notify({
        tone: "error",
        title: "Export Failed",
        message: err instanceof IpcError ? err.message : "Operation failed.",
      });
    } finally {
      setExporting(null);
    }
  };

  const renderCell = (cell: ReportCell) => {
    switch (cell.type) {
      case "Money":
        return formatMoneyMinor(cell.value, currencySymbol);
      case "Integer":
        return cell.value.toLocaleString();
      default:
        return cell.value;
    }
  };

  return (
    <div className="space-y-3">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div>
          <h1 className="text-base font-semibold text-ink">
            Operational & Financial Reports
          </h1>
          <p className="text-2xs text-ink-muted">
            Offline SQLite reports, accounting reconciliation, and CSV / XLSX / PDF export engine
          </p>
        </div>

        {canExport && (
          <div className="flex items-center gap-1.5">
            <Button
              size="sm"
              variant="secondary"
              disabled={exporting !== null}
              onClick={() => void handleExport("csv")}
            >
              <Download className="h-3.5 w-3.5" />
              CSV
            </Button>
            <Button
              size="sm"
              variant="secondary"
              disabled={exporting !== null}
              onClick={() => void handleExport("xlsx")}
            >
              <FileSpreadsheet className="h-3.5 w-3.5" />
              XLSX
            </Button>
            <Button
              size="sm"
              variant="secondary"
              disabled={exporting !== null}
              onClick={() => void handleExport("pdf")}
            >
              <FileText className="h-3.5 w-3.5" />
              PDF
            </Button>
          </div>
        )}
      </div>

      {/* Category Tabs */}
      <div className="flex flex-wrap gap-1 border-b border-border pb-2">
        {allowedCategories.map((c) => (
          <button
            key={c.id}
            type="button"
            onClick={() => handleCategoryChange(c.id)}
            className={`rounded px-2.5 py-1 text-xs font-medium ${
              category === c.id
                ? "bg-accent text-white"
                : "border border-border bg-white text-ink-secondary hover:bg-surface-subtle"
            }`}
          >
            {c.label}
          </button>
        ))}
      </div>

      {/* Accounting Reconciliation Status Banner */}
      {recon && (
        <Card className="flex flex-wrap items-center justify-between gap-2 px-3 py-2 text-2xs">
          <div className="flex flex-wrap items-center gap-2">
            <Badge tone={recon.trialBalanceReconciles ? "green" : "red"}>
              <CheckCircle2 className="mr-1 h-3 w-3" />
              Trial Balance: {recon.trialBalanceReconciles ? "Balanced" : "Mismatch"}
            </Badge>
            <Badge tone={recon.balanceSheetBalances ? "green" : "red"}>
              Balance Sheet: {recon.balanceSheetBalances ? "A = L + E" : "Mismatch"}
            </Badge>
            <Badge tone={recon.arReconciles ? "green" : "amber"}>
              AR vs GL: {recon.arReconciles ? "Reconciled" : "Variance"}
            </Badge>
            <Badge tone={recon.apReconciles ? "green" : "amber"}>
              AP vs GL: {recon.apReconciles ? "Reconciled" : "Variance"}
            </Badge>
          </div>
          <span className="text-ink-muted">
            Inv Valuation: {formatMoneyMinor(recon.inventoryStockMinor, currencySymbol)}
          </span>
        </Card>
      )}

      {/* Report Toolbar */}
      <Card className="p-2.5">
        <div className="grid grid-cols-1 gap-2 sm:grid-cols-4">
          <Select
            label="Report"
            value={reportKey}
            onChange={(e) => setReportKey(e.target.value)}
            options={CATALOG[category].map((r) => ({
              value: r.key,
              label: r.label,
            }))}
          />
          <Input
            label="From Date"
            type="date"
            value={dateFrom}
            onChange={(e) => setDateFrom(e.target.value)}
          />
          <Input
            label="To Date"
            type="date"
            value={dateTo}
            onChange={(e) => setDateTo(e.target.value)}
          />
          <div className="relative">
            <Input
              label="Search Rows"
              placeholder="Filter table..."
              value={search}
              onChange={(e) => setSearch(e.target.value)}
            />
            <Search className="pointer-events-none absolute right-2.5 top-7 h-3.5 w-3.5 text-ink-muted" />
          </div>
        </div>
      </Card>

      {error && (
        <div className="rounded border border-red-200 bg-red-50 px-3 py-2 text-xs text-red-700">
          {error}
        </div>
      )}

      {/* Report Table */}
      <Card className="overflow-auto">
        <div className="flex items-center justify-between border-b border-border px-3 py-2 text-xs">
          <span className="font-semibold text-ink">
            {result?.title ?? "Loading..."}
          </span>
          <span className="text-2xs text-ink-muted">
            {result ? `${result.dateRange} • ${result.totalRows} row(s)` : ""}
          </span>
        </div>
        <table className="w-full text-left text-2xs">
          <thead className="bg-surface-muted font-semibold text-ink-muted">
            <tr>
              {result?.columns.map((c) => (
                <th
                  key={c.key}
                  className={`px-2.5 py-1.5 ${
                    c.kind === "MONEY" || c.kind === "INTEGER" ? "text-right" : ""
                  }`}
                >
                  {c.header}
                </th>
              ))}
            </tr>
          </thead>
          <tbody className="divide-y divide-border">
            {loading ? (
              <tr>
                <td
                  colSpan={result?.columns.length ?? 4}
                  className="px-3 py-6 text-center text-ink-muted"
                >
                  Running query...
                </td>
              </tr>
            ) : !result || result.rows.length === 0 ? (
              <tr>
                <td
                  colSpan={result?.columns.length ?? 4}
                  className="px-3 py-6 text-center text-ink-muted"
                >
                  No matching records for the selected filters.
                </td>
              </tr>
            ) : (
              <>
                {result.rows.map((row, rIdx) => (
                  <tr key={rIdx} className="hover:bg-surface-muted/50">
                    {row.map((cell, cIdx) => {
                      const colDef = result.columns[cIdx];
                      const numeric =
                        colDef?.kind === "MONEY" || colDef?.kind === "INTEGER";
                      return (
                        <td
                          key={cIdx}
                          className={`px-2.5 py-1 ${
                            numeric ? "text-right font-mono" : ""
                          }`}
                        >
                          {renderCell(cell)}
                        </td>
                      );
                    })}
                  </tr>
                ))}
                {result.totals && (
                  <tr className="bg-surface-muted font-mono font-bold">
                    {result.totals.map((cell, cIdx) => {
                      const colDef = result.columns[cIdx];
                      const numeric =
                        colDef?.kind === "MONEY" || colDef?.kind === "INTEGER";
                      return (
                        <td
                          key={cIdx}
                          className={`px-2.5 py-1.5 ${numeric ? "text-right" : ""}`}
                        >
                          {renderCell(cell)}
                        </td>
                      );
                    })}
                  </tr>
                )}
              </>
            )}
          </tbody>
        </table>
      </Card>
    </div>
  );
}
