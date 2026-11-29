import { useCallback, useEffect, useMemo, useState, type FormEvent } from "react";
import {
  CheckCircle2,
  Download,
  Lock,
  Plus,
  RotateCcw,
  Trash2,
  Unlock,
} from "lucide-react";
import { Badge } from "@/components/ui/Badge";
import { Button } from "@/components/ui/Button";
import { Card } from "@/components/ui/Card";
import { Dialog } from "@/components/ui/Dialog";
import { Input } from "@/components/ui/Input";
import { Select } from "@/components/ui/Select";
import { useToast } from "@/components/ui/Toast";
import { formatMoneyMinor, minorToInputString, parseMoneyToMinor } from "@/lib/format";
import { accountingApi, IpcError } from "@/lib/ipc";
import type {
  Account,
  AccountingPeriod,
  ApSummaryReport,
  ArAgingReport,
  BalanceSheet,
  CashBankSummary,
  Expense,
  ExpenseCategory,
  GeneralLedgerRow,
  JournalEntry,
  ProfitAndLoss,
  TrialBalance,
} from "@/types/accounting";
import type { PharmacyProfile, SessionUser } from "@/types/core";

type AcctTab = "reports" | "coa" | "journals" | "expenses" | "periods";
type ReportKind = "tb" | "pnl" | "bs" | "ar" | "ap" | "cash";

export function AccountingPage({
  pharmacy,
  session,
}: {
  pharmacy: PharmacyProfile | null;
  session: SessionUser;
}) {
  const { notify } = useToast();
  const perms = useMemo(() => new Set(session.permissions), [session.permissions]);
  const canReports =
    perms.has("accounting.reports.view") ||
    perms.has("accounting.view") ||
    perms.has("reports.view") ||
    perms.has("accounting.manage");
  const canJournalCreate =
    perms.has("accounting.journal.create") ||
    perms.has("accounting.journal.post") ||
    perms.has("accounting.manage");
  const canJournalPost =
    perms.has("accounting.journal.post") || perms.has("accounting.manage");
  const canJournalRev =
    perms.has("accounting.journal.reverse") || perms.has("accounting.manage");
  const canExpCreate =
    perms.has("accounting.expense.create") || perms.has("accounting.manage");
  const canExpApprove =
    perms.has("accounting.expense.approve") || perms.has("accounting.manage");
  const canPerClose =
    perms.has("accounting.period.close") || perms.has("accounting.manage");
  const canPerReopen = perms.has("accounting.period.reopen");

  const currencySymbol = pharmacy?.currencySymbol ?? "Rs.";

  const [tab, setTab] = useState<AcctTab>("reports");
  const [reportKind, setReportKind] = useState<ReportKind>("tb");
  const [dateFrom, setDateFrom] = useState("");
  const [dateTo, setDateTo] = useState("");
  const [error, setError] = useState<string | null>(null);

  const [accounts, setAccounts] = useState<Account[]>([]);
  const [periods, setPeriods] = useState<AccountingPeriod[]>([]);
  const [journals, setJournals] = useState<JournalEntry[]>([]);
  const [categories, setCategories] = useState<ExpenseCategory[]>([]);
  const [expenses, setExpenses] = useState<Expense[]>([]);

  const [tb, setTb] = useState<TrialBalance | null>(null);
  const [pnl, setPnl] = useState<ProfitAndLoss | null>(null);
  const [bs, setBs] = useState<BalanceSheet | null>(null);
  const [arAging, setArAging] = useState<ArAgingReport | null>(null);
  const [apSummary, setApSummary] = useState<ApSummaryReport | null>(null);
  const [cashBank, setCashBank] = useState<CashBankSummary | null>(null);

  // GL Modal
  const [glAccount, setGlAccount] = useState<Account | null>(null);
  const [glRows, setGlRows] = useState<GeneralLedgerRow[]>([]);

  // Journal Modal
  const [jOpen, setJOpen] = useState(false);
  const [jDate, setJDate] = useState("");
  const [jDesc, setJDesc] = useState("");
  const [jPostNow, setJPostNow] = useState(true);
  const [jLines, setJLines] = useState<
    { key: string; accountId: string; debitStr: string; creditStr: string }[]
  >([]);
  const [jErr, setJErr] = useState<string | null>(null);

  // Expense Modal
  const [expOpen, setExpOpen] = useState(false);
  const [expCatId, setExpCatId] = useState("");
  const [expMethod, setExpMethod] = useState<"CASH" | "BANK" | "CARD" | "OTHER">("CASH");
  const [expAmount, setExpAmount] = useState("");
  const [expDate, setExpDate] = useState("");
  const [expVendor, setExpVendor] = useState("");
  const [expNotes, setExpNotes] = useState("");
  const [expErr, setExpErr] = useState<string | null>(null);

  // Period Modal
  const [perOpen, setPerOpen] = useState(false);
  const [perName, setPerName] = useState("");
  const [perFy, setPerFy] = useState("2026");
  const [perStart, setPerStart] = useState("");
  const [perEnd, setPerEnd] = useState("");
  const [perErr, setPerErr] = useState<string | null>(null);

  // Reason Modal (reverse journal / reverse expense / reopen period)
  const [reasonModal, setReasonModal] = useState<{
    kind: "journal" | "expense" | "period";
    id: string;
    title: string;
  } | null>(null);
  const [reasonText, setReasonText] = useState("");
  const [reasonErr, setReasonErr] = useState<string | null>(null);

  const fetchAllData = useCallback(async () => {
    const df = dateFrom || undefined;
    const dt = dateTo || undefined;
    const [accts, pers, jrns, cats, exps] = await Promise.all([
      accountingApi.listAccounts(),
      accountingApi.listPeriods(),
      accountingApi.listJournals(),
      accountingApi.listExpenseCategories(),
      accountingApi.listExpenses(),
    ]);
    const reports = canReports
      ? await Promise.all([
          accountingApi.getTrialBalance(df, dt),
          accountingApi.getProfitAndLoss(df, dt),
          accountingApi.getBalanceSheet(dt),
          accountingApi.getArAging(dt),
          accountingApi.getApSummary(),
          accountingApi.getCashBankSummary(df, dt),
        ])
      : null;
    return { accts, pers, jrns, cats, exps, reports };
  }, [canReports, dateFrom, dateTo]);

  const applyAllData = useCallback(
    (data: Awaited<ReturnType<typeof fetchAllData>>) => {
      setAccounts(data.accts);
      setPeriods(data.pers);
      setJournals(data.jrns);
      setCategories(data.cats);
      setExpenses(data.exps);
      if (data.reports) {
        setTb(data.reports[0]);
        setPnl(data.reports[1]);
        setBs(data.reports[2]);
        setArAging(data.reports[3]);
        setApSummary(data.reports[4]);
        setCashBank(data.reports[5]);
      }
      setError(null);
    },
    []
  );

  useEffect(() => {
    let cancelled = false;
    void fetchAllData()
      .then((data) => {
        if (!cancelled) applyAllData(data);
      })
      .catch((err: unknown) => {
        if (!cancelled) {
          setError(err instanceof IpcError ? err.message : "Failed to load accounting data.");
        }
      });
    return () => {
      cancelled = true;
    };
  }, [fetchAllData, applyAllData]);

  const reload = async () => {
    try {
      applyAllData(await fetchAllData());
    } catch (err) {
      setError(err instanceof IpcError ? err.message : "Failed to refresh accounting.");
    }
  };

  const openGlForAccount = async (acct: Account) => {
    try {
      const rows = await accountingApi.getGeneralLedger(
        acct.id,
        dateFrom || undefined,
        dateTo || undefined
      );
      setGlAccount(acct);
      setGlRows(rows);
    } catch (err) {
      notify({
        tone: "error",
        title: "Failed to load ledger",
        message: err instanceof IpcError ? err.message : "Error",
      });
    }
  };

  const openNewJournal = () => {
    setJDate("");
    setJDesc("");
    setJPostNow(canJournalPost);
    setJLines([
      {
        key: "l1",
        accountId: accounts[0]?.id ?? "acct-cash",
        debitStr: "0.00",
        creditStr: "0.00",
      },
      {
        key: "l2",
        accountId: accounts[1]?.id ?? "acct-bank",
        debitStr: "0.00",
        creditStr: "0.00",
      },
    ]);
    setJErr(null);
    setJOpen(true);
  };

  const handleSaveJournal = async (e: FormEvent) => {
    e.preventDefault();
    setJErr(null);
    const linesPayload = [];
    for (const row of jLines) {
      const dr = parseMoneyToMinor(row.debitStr) ?? 0;
      const cr = parseMoneyToMinor(row.creditStr) ?? 0;
      linesPayload.push({
        accountId: row.accountId,
        debitMinor: dr,
        creditMinor: cr,
      });
    }
    try {
      await accountingApi.createJournal({
        idempotencyKey: `jrn-${Date.now()}-${Math.random().toString(36).slice(2, 8)}`,
        entryDate: jDate || undefined,
        description: jDesc.trim(),
        postImmediately: jPostNow && canJournalPost,
        lines: linesPayload,
      });
      notify({
        tone: "success",
        title: jPostNow && canJournalPost ? "Journal Posted" : "Draft Journal Saved",
      });
      setJOpen(false);
      await reload();
    } catch (err) {
      setJErr(err instanceof IpcError ? err.message : "Failed to save journal.");
    }
  };

  const handleCreateExpense = async (e: FormEvent) => {
    e.preventDefault();
    setExpErr(null);
    const amt = parseMoneyToMinor(expAmount);
    if (amt === null || amt <= 0) {
      setExpErr("Enter a positive expense amount.");
      return;
    }
    try {
      const exp = await accountingApi.createExpense({
        categoryId: expCatId || categories[0]?.id || "exp-rent",
        paymentMethod: expMethod,
        amountMinor: amt,
        expenseDate: expDate || undefined,
        vendorName: expVendor.trim() || undefined,
        notes: expNotes.trim() || undefined,
      });
      notify({
        tone: "success",
        title: "Expense Recorded",
        message: `${exp.expenseNo} • ${formatMoneyMinor(exp.amountMinor, currencySymbol)}`,
      });
      setExpOpen(false);
      await reload();
    } catch (err) {
      setExpErr(err instanceof IpcError ? err.message : "Failed to record expense.");
    }
  };

  const handleCreatePeriod = async (e: FormEvent) => {
    e.preventDefault();
    setPerErr(null);
    try {
      await accountingApi.createPeriod({
        name: perName.trim(),
        fiscalYear: perFy.trim(),
        startDate: perStart,
        endDate: perEnd,
      });
      notify({ tone: "success", title: "Accounting Period Created" });
      setPerOpen(false);
      await reload();
    } catch (err) {
      setPerErr(err instanceof IpcError ? err.message : "Failed to create period.");
    }
  };

  const handleReasonSubmit = async (e: FormEvent) => {
    e.preventDefault();
    if (!reasonModal) return;
    setReasonErr(null);
    if (reasonText.trim().length < 3) {
      setReasonErr("Reason (at least 3 characters) is required.");
      return;
    }
    try {
      if (reasonModal.kind === "journal") {
        await accountingApi.reverseJournal(reasonModal.id, reasonText.trim());
        notify({ tone: "success", title: "Journal Reversed" });
      } else if (reasonModal.kind === "expense") {
        await accountingApi.reverseExpense(reasonModal.id, reasonText.trim());
        notify({ tone: "success", title: "Expense Reversed" });
      } else {
        await accountingApi.reopenPeriod(reasonModal.id, reasonText.trim());
        notify({ tone: "success", title: "Accounting Period Reopened" });
      }
      setReasonModal(null);
      setReasonText("");
      await reload();
    } catch (err) {
      setReasonErr(err instanceof IpcError ? err.message : "Action failed.");
    }
  };

  const exportTrialBalanceCsv = () => {
    if (!tb) return;
    const rows = [
      ["Code", "Account", "Type", "Period Debit", "Period Credit", "Closing Debit", "Closing Credit"],
      ...tb.rows.map((r) => [
        r.accountCode,
        r.accountName,
        r.accountType,
        minorToInputString(r.periodDebitMinor),
        minorToInputString(r.periodCreditMinor),
        minorToInputString(r.closingDebitMinor),
        minorToInputString(r.closingCreditMinor),
      ]),
    ];
    const csv = rows.map((r) => r.map((v) => `"${v}"`).join(",")).join("\n");
    const blob = new Blob([csv], { type: "text/csv;charset=utf-8;" });
    const url = URL.createObjectURL(blob);
    const a = document.createElement("a");
    a.href = url;
    a.download = "trial-balance.csv";
    a.click();
    URL.revokeObjectURL(url);
  };

  return (
    <div className="space-y-3">
      <div className="flex flex-wrap items-center justify-between gap-2 border-b border-border pb-2">
        <div className="flex flex-wrap items-center gap-1">
          {(
            [
              ["reports", "Financial Reports"],
              ["coa", `Chart of Accounts (${accounts.length})`],
              ["journals", `Journal Entries (${journals.length})`],
              ["expenses", `Expenses (${expenses.length})`],
              ["periods", `Periods (${periods.length})`],
            ] as const
          ).map(([key, label]) => (
            <button
              key={key}
              type="button"
              onClick={() => setTab(key)}
              className={`rounded px-2.5 py-1 text-xs font-medium ${
                tab === key
                  ? "bg-accent text-white"
                  : "border border-border bg-white text-ink-secondary hover:bg-surface-subtle"
              }`}
            >
              {label}
            </button>
          ))}
        </div>
        {cashBank && (
          <div className="font-mono text-2xs text-ink-secondary">
            Cash: <strong>{formatMoneyMinor(cashBank.cashBalanceMinor, currencySymbol)}</strong> • Bank:{" "}
            <strong>{formatMoneyMinor(cashBank.bankBalanceMinor, currencySymbol)}</strong>
          </div>
        )}
      </div>

      {error && (
        <div className="rounded border border-red-200 bg-red-50 px-3 py-2 text-xs text-red-700">
          {error}
        </div>
      )}

      {tab === "reports" && (
        <div className="space-y-3">
          <Card className="p-2.5">
            <div className="flex flex-wrap items-end gap-2">
              <Select
                label="Report"
                value={reportKind}
                onChange={(e) => setReportKind(e.target.value as ReportKind)}
                options={[
                  { value: "tb", label: "Trial Balance" },
                  { value: "pnl", label: "Profit & Loss" },
                  { value: "bs", label: "Balance Sheet" },
                  { value: "ar", label: "Accounts Receivable Aging" },
                  { value: "ap", label: "Accounts Payable Summary" },
                  { value: "cash", label: "Cash & Bank Summary" },
                ]}
              />
              <Input
                label="From Date"
                type="date"
                value={dateFrom}
                onChange={(e) => setDateFrom(e.target.value)}
              />
              <Input
                label="To / As-Of Date"
                type="date"
                value={dateTo}
                onChange={(e) => setDateTo(e.target.value)}
              />
              {reportKind === "tb" && tb && (
                <Button size="sm" variant="secondary" onClick={exportTrialBalanceCsv}>
                  <Download className="h-3.5 w-3.5" />
                  Export CSV
                </Button>
              )}
            </div>
          </Card>

          {reportKind === "tb" && tb && (
            <Card className="overflow-auto">
              <div className="flex items-center justify-between border-b border-border px-3 py-2 text-xs">
                <span className="font-semibold">Trial Balance</span>
                {tb.reconciles ? (
                  <Badge tone="green">
                    <CheckCircle2 className="mr-1 h-3 w-3" />
                    Balanced (Dr == Cr)
                  </Badge>
                ) : (
                  <Badge tone="red">Unbalanced</Badge>
                )}
              </div>
              <table className="w-full text-left text-2xs">
                <thead className="bg-surface-muted font-semibold text-ink-muted">
                  <tr>
                    <th className="px-2.5 py-1.5">Code</th>
                    <th className="px-2.5 py-1.5">Account</th>
                    <th className="px-2.5 py-1.5">Type</th>
                    <th className="px-2.5 py-1.5 text-right">Period Dr</th>
                    <th className="px-2.5 py-1.5 text-right">Period Cr</th>
                    <th className="px-2.5 py-1.5 text-right">Closing Dr</th>
                    <th className="px-2.5 py-1.5 text-right">Closing Cr</th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-border">
                  {tb.rows.map((r) => (
                    <tr key={r.accountId}>
                      <td className="px-2.5 py-1 font-mono">{r.accountCode}</td>
                      <td className="px-2.5 py-1">{r.accountName}</td>
                      <td className="px-2.5 py-1 text-ink-muted">{r.accountType}</td>
                      <td className="px-2.5 py-1 text-right font-mono">
                        {formatMoneyMinor(r.periodDebitMinor, currencySymbol)}
                      </td>
                      <td className="px-2.5 py-1 text-right font-mono">
                        {formatMoneyMinor(r.periodCreditMinor, currencySymbol)}
                      </td>
                      <td className="px-2.5 py-1 text-right font-mono font-semibold">
                        {formatMoneyMinor(r.closingDebitMinor, currencySymbol)}
                      </td>
                      <td className="px-2.5 py-1 text-right font-mono font-semibold">
                        {formatMoneyMinor(r.closingCreditMinor, currencySymbol)}
                      </td>
                    </tr>
                  ))}
                  <tr className="bg-surface-muted font-mono font-bold">
                    <td colSpan={3} className="px-2.5 py-1.5">
                      Totals
                    </td>
                    <td className="px-2.5 py-1.5 text-right">
                      {formatMoneyMinor(tb.totalPeriodDebitMinor, currencySymbol)}
                    </td>
                    <td className="px-2.5 py-1.5 text-right">
                      {formatMoneyMinor(tb.totalPeriodCreditMinor, currencySymbol)}
                    </td>
                    <td className="px-2.5 py-1.5 text-right">
                      {formatMoneyMinor(tb.totalClosingDebitMinor, currencySymbol)}
                    </td>
                    <td className="px-2.5 py-1.5 text-right">
                      {formatMoneyMinor(tb.totalClosingCreditMinor, currencySymbol)}
                    </td>
                  </tr>
                </tbody>
              </table>
            </Card>
          )}

          {reportKind === "pnl" && pnl && (
            <Card className="max-w-xl p-4 text-xs">
              <h3 className="mb-3 font-semibold text-ink">Profit & Loss Statement</h3>
              <div className="space-y-1.5 font-mono">
                <div className="flex justify-between">
                  <span>Sales Revenue</span>
                  <span>{formatMoneyMinor(pnl.salesRevenueMinor, currencySymbol)}</span>
                </div>
                <div className="flex justify-between text-red-700">
                  <span>Less: Sales Returns</span>
                  <span>({formatMoneyMinor(pnl.salesReturnsMinor, currencySymbol)})</span>
                </div>
                <div className="flex justify-between border-t border-border pt-1 font-semibold">
                  <span>Net Revenue</span>
                  <span>{formatMoneyMinor(pnl.netRevenueMinor, currencySymbol)}</span>
                </div>
                <div className="flex justify-between">
                  <span>Cost of Goods Sold (COGS)</span>
                  <span>({formatMoneyMinor(pnl.cogsMinor, currencySymbol)})</span>
                </div>
                <div className="flex justify-between border-t border-border pt-1 font-semibold">
                  <span>Gross Profit</span>
                  <span>{formatMoneyMinor(pnl.grossProfitMinor, currencySymbol)}</span>
                </div>
                <div className="flex justify-between">
                  <span>Operating Expenses</span>
                  <span>({formatMoneyMinor(pnl.operatingExpensesMinor, currencySymbol)})</span>
                </div>
                <div className="flex justify-between">
                  <span>Other Income</span>
                  <span>{formatMoneyMinor(pnl.otherIncomeMinor, currencySymbol)}</span>
                </div>
                <div className="flex justify-between border-t border-border pt-1.5 text-sm font-bold">
                  <span>Net Profit / (Loss)</span>
                  <span>{formatMoneyMinor(pnl.netProfitMinor, currencySymbol)}</span>
                </div>
              </div>
            </Card>
          )}

          {reportKind === "bs" && bs && (
            <Card className="p-4 text-xs">
              <div className="mb-3 flex items-center justify-between">
                <h3 className="font-semibold text-ink">Balance Sheet</h3>
                <Badge tone={bs.equationBalances ? "green" : "red"}>
                  {bs.equationBalances
                    ? "Assets = Liabilities + Equity"
                    : "Equation Mismatch"}
                </Badge>
              </div>
              <div className="grid gap-4 sm:grid-cols-2">
                <div className="space-y-1">
                  <div className="font-semibold text-ink-secondary">Assets</div>
                  {bs.assets.map((l) => (
                    <div key={l.accountCode} className="flex justify-between font-mono text-2xs">
                      <span>
                        {l.accountCode} {l.accountName}
                      </span>
                      <span>{formatMoneyMinor(l.balanceMinor, currencySymbol)}</span>
                    </div>
                  ))}
                  <div className="flex justify-between border-t border-border pt-1 font-mono font-bold">
                    <span>Total Assets</span>
                    <span>{formatMoneyMinor(bs.totalAssetsMinor, currencySymbol)}</span>
                  </div>
                </div>
                <div className="space-y-1">
                  <div className="font-semibold text-ink-secondary">Liabilities & Equity</div>
                  {bs.liabilities.map((l) => (
                    <div key={l.accountCode} className="flex justify-between font-mono text-2xs">
                      <span>
                        {l.accountCode} {l.accountName}
                      </span>
                      <span>{formatMoneyMinor(l.balanceMinor, currencySymbol)}</span>
                    </div>
                  ))}
                  {bs.equity.map((l) => (
                    <div key={l.accountCode} className="flex justify-between font-mono text-2xs">
                      <span>
                        {l.accountCode} {l.accountName}
                      </span>
                      <span>{formatMoneyMinor(l.balanceMinor, currencySymbol)}</span>
                    </div>
                  ))}
                  <div className="flex justify-between font-mono text-2xs">
                    <span>Current Period Earnings</span>
                    <span>{formatMoneyMinor(bs.retainedEarningsMinor, currencySymbol)}</span>
                  </div>
                  <div className="flex justify-between border-t border-border pt-1 font-mono font-bold">
                    <span>Total Liabilities + Equity</span>
                    <span>
                      {formatMoneyMinor(
                        bs.totalLiabilitiesMinor + bs.totalEquityMinor,
                        currencySymbol
                      )}
                    </span>
                  </div>
                </div>
              </div>
            </Card>
          )}

          {reportKind === "ar" && arAging && (
            <Card className="overflow-auto">
              <div className="flex items-center justify-between border-b border-border px-3 py-2 text-xs">
                <span className="font-semibold">
                  AR Aging (As of {arAging.asOfDate})
                </span>
                <Badge tone={arAging.reconcilesWithGl ? "green" : "amber"}>
                  GL AR: {formatMoneyMinor(arAging.glArBalanceMinor, currencySymbol)} •{" "}
                  {arAging.reconcilesWithGl ? "Reconciles" : "Variance"}
                </Badge>
              </div>
              <table className="w-full text-left text-2xs">
                <thead className="bg-surface-muted font-semibold text-ink-muted">
                  <tr>
                    <th className="px-2.5 py-1.5">Customer</th>
                    <th className="px-2.5 py-1.5 text-right">Outstanding</th>
                    <th className="px-2.5 py-1.5 text-right">Current</th>
                    <th className="px-2.5 py-1.5 text-right">1–30d</th>
                    <th className="px-2.5 py-1.5 text-right">31–60d</th>
                    <th className="px-2.5 py-1.5 text-right">61–90d</th>
                    <th className="px-2.5 py-1.5 text-right">&gt;90d</th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-border">
                  {arAging.rows.map((r) => (
                    <tr key={r.customerId}>
                      <td className="px-2.5 py-1">
                        {r.customerName} ({r.customerCode})
                      </td>
                      <td className="px-2.5 py-1 text-right font-mono font-semibold">
                        {formatMoneyMinor(r.outstandingMinor, currencySymbol)}
                      </td>
                      <td className="px-2.5 py-1 text-right font-mono">
                        {formatMoneyMinor(r.currentMinor, currencySymbol)}
                      </td>
                      <td className="px-2.5 py-1 text-right font-mono">
                        {formatMoneyMinor(r.days1_30Minor, currencySymbol)}
                      </td>
                      <td className="px-2.5 py-1 text-right font-mono">
                        {formatMoneyMinor(r.days31_60Minor, currencySymbol)}
                      </td>
                      <td className="px-2.5 py-1 text-right font-mono">
                        {formatMoneyMinor(r.days61_90Minor, currencySymbol)}
                      </td>
                      <td className="px-2.5 py-1 text-right font-mono">
                        {formatMoneyMinor(r.over90Minor, currencySymbol)}
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </Card>
          )}

          {reportKind === "ap" && apSummary && (
            <Card className="overflow-auto">
              <div className="flex items-center justify-between border-b border-border px-3 py-2 text-xs">
                <span className="font-semibold">Accounts Payable Summary (Phase 4 Ledger)</span>
                <Badge tone={apSummary.reconcilesWithGl ? "green" : "amber"}>
                  GL AP: {formatMoneyMinor(apSummary.glApBalanceMinor, currencySymbol)} •{" "}
                  {apSummary.reconcilesWithGl ? "Reconciles" : "Variance"}
                </Badge>
              </div>
              <table className="w-full text-left text-2xs">
                <thead className="bg-surface-muted font-semibold text-ink-muted">
                  <tr>
                    <th className="px-2.5 py-1.5">Supplier</th>
                    <th className="px-2.5 py-1.5 text-right">Payable Balance</th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-border">
                  {apSummary.rows.map((r) => (
                    <tr key={r.supplierId}>
                      <td className="px-2.5 py-1">
                        {r.supplierName} ({r.supplierCode})
                      </td>
                      <td className="px-2.5 py-1 text-right font-mono font-semibold">
                        {formatMoneyMinor(r.outstandingMinor, currencySymbol)}
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </Card>
          )}

          {reportKind === "cash" && cashBank && (
            <Card className="grid max-w-2xl grid-cols-3 gap-3 p-4 text-xs">
              <div>
                <div className="text-2xs text-ink-muted">Cash on Hand</div>
                <div className="font-mono text-base font-bold">
                  {formatMoneyMinor(cashBank.cashBalanceMinor, currencySymbol)}
                </div>
                <div className="text-2xs text-ink-muted">
                  In: {formatMoneyMinor(cashBank.cashInflowMinor, currencySymbol)} / Out:{" "}
                  {formatMoneyMinor(cashBank.cashOutflowMinor, currencySymbol)}
                </div>
              </div>
              <div>
                <div className="text-2xs text-ink-muted">Bank Account</div>
                <div className="font-mono text-base font-bold">
                  {formatMoneyMinor(cashBank.bankBalanceMinor, currencySymbol)}
                </div>
                <div className="text-2xs text-ink-muted">
                  In: {formatMoneyMinor(cashBank.bankInflowMinor, currencySymbol)} / Out:{" "}
                  {formatMoneyMinor(cashBank.bankOutflowMinor, currencySymbol)}
                </div>
              </div>
              <div>
                <div className="text-2xs text-ink-muted">Total Liquid</div>
                <div className="font-mono text-base font-bold text-emerald-700">
                  {formatMoneyMinor(cashBank.totalLiquidMinor, currencySymbol)}
                </div>
              </div>
            </Card>
          )}
        </div>
      )}

      {tab === "coa" && (
        <Card className="overflow-auto">
          <table className="w-full text-left text-xs">
            <thead className="bg-surface-muted text-2xs font-semibold text-ink-muted">
              <tr>
                <th className="px-3 py-2">Code</th>
                <th className="px-3 py-2">Account Name</th>
                <th className="px-3 py-2">Type</th>
                <th className="px-3 py-2 text-right">Net Balance</th>
                <th className="px-3 py-2 text-right">Ledger</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-border">
              {accounts.map((a) => (
                <tr key={a.id} className="hover:bg-surface-muted/60">
                  <td className="px-3 py-1.5 font-mono">{a.code}</td>
                  <td className="px-3 py-1.5 font-medium">{a.name}</td>
                  <td className="px-3 py-1.5 text-2xs text-ink-muted">{a.accountType}</td>
                  <td className="px-3 py-1.5 text-right font-mono font-semibold">
                    {formatMoneyMinor(a.netBalanceMinor, currencySymbol)}
                  </td>
                  <td className="px-3 py-1.5 text-right">
                    <Button size="sm" variant="ghost" onClick={() => void openGlForAccount(a)}>
                      General Ledger
                    </Button>
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </Card>
      )}

      {tab === "journals" && (
        <div className="space-y-2.5">
          <div className="flex justify-end">
            {canJournalCreate && (
              <Button size="sm" onClick={openNewJournal}>
                <Plus className="h-3.5 w-3.5" />
                New Journal Entry
              </Button>
            )}
          </div>
          <Card className="overflow-auto">
            <table className="w-full text-left text-xs">
              <thead className="bg-surface-muted text-2xs font-semibold text-ink-muted">
                <tr>
                  <th className="px-3 py-2">Journal #</th>
                  <th className="px-3 py-2">Date</th>
                  <th className="px-3 py-2">Description</th>
                  <th className="px-3 py-2 text-right">Debit / Credit</th>
                  <th className="px-3 py-2">Status</th>
                  <th className="px-3 py-2 text-right">Actions</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-border">
                {journals.map((j) => (
                  <tr key={j.id}>
                    <td className="px-3 py-1.5 font-mono">{j.journalNumber}</td>
                    <td className="px-3 py-1.5">{j.entryDate}</td>
                    <td className="px-3 py-1.5">{j.description}</td>
                    <td className="px-3 py-1.5 text-right font-mono">
                      {formatMoneyMinor(j.totalDebitMinor, currencySymbol)}
                    </td>
                    <td className="px-3 py-1.5">
                      <Badge
                        tone={
                          j.status === "POSTED"
                            ? "green"
                            : j.status === "REVERSED"
                              ? "red"
                              : "amber"
                        }
                      >
                        {j.status}
                      </Badge>
                    </td>
                    <td className="px-3 py-1.5 text-right">
                      <div className="flex justify-end gap-1">
                        {canJournalPost && j.status === "DRAFT" && (
                          <Button
                            size="sm"
                            variant="secondary"
                            onClick={() =>
                              void accountingApi.postJournal(j.id).then(reload)
                            }
                          >
                            Post
                          </Button>
                        )}
                        {canJournalRev && j.status === "POSTED" && (
                          <Button
                            size="sm"
                            variant="ghost"
                            onClick={() => {
                              setReasonModal({
                                kind: "journal",
                                id: j.id,
                                title: `Reverse Journal ${j.journalNumber}`,
                              });
                              setReasonText("");
                              setReasonErr(null);
                            }}
                          >
                            <RotateCcw className="h-3.5 w-3.5 text-red-600" />
                            Reverse
                          </Button>
                        )}
                      </div>
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </Card>
        </div>
      )}

      {tab === "expenses" && (
        <div className="space-y-2.5">
          <div className="flex justify-end">
            {canExpCreate && (
              <Button
                size="sm"
                onClick={() => {
                  setExpCatId(categories[0]?.id ?? "");
                  setExpMethod("CASH");
                  setExpAmount("");
                  setExpDate("");
                  setExpVendor("");
                  setExpNotes("");
                  setExpErr(null);
                  setExpOpen(true);
                }}
              >
                <Plus className="h-3.5 w-3.5" />
                Record Expense
              </Button>
            )}
          </div>
          <Card className="overflow-auto">
            <table className="w-full text-left text-xs">
              <thead className="bg-surface-muted text-2xs font-semibold text-ink-muted">
                <tr>
                  <th className="px-3 py-2">Expense #</th>
                  <th className="px-3 py-2">Date</th>
                  <th className="px-3 py-2">Category</th>
                  <th className="px-3 py-2">Method</th>
                  <th className="px-3 py-2 text-right">Amount</th>
                  <th className="px-3 py-2">Status</th>
                  <th className="px-3 py-2 text-right">Actions</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-border">
                {expenses.map((ex) => (
                  <tr key={ex.id}>
                    <td className="px-3 py-1.5 font-mono">{ex.expenseNo}</td>
                    <td className="px-3 py-1.5">{ex.expenseDate}</td>
                    <td className="px-3 py-1.5">{ex.categoryName}</td>
                    <td className="px-3 py-1.5">{ex.paymentMethod}</td>
                    <td className="px-3 py-1.5 text-right font-mono font-semibold">
                      {formatMoneyMinor(ex.amountMinor, currencySymbol)}
                    </td>
                    <td className="px-3 py-1.5">
                      <Badge
                        tone={
                          ex.status === "APPROVED"
                            ? "green"
                            : ex.status === "REVERSED"
                              ? "red"
                              : "amber"
                        }
                      >
                        {ex.status}
                      </Badge>
                    </td>
                    <td className="px-3 py-1.5 text-right">
                      <div className="flex justify-end gap-1">
                        {canExpApprove && ex.status === "POSTED" && (
                          <Button
                            size="sm"
                            variant="secondary"
                            onClick={() =>
                              void accountingApi.approveExpense(ex.id).then(reload)
                            }
                          >
                            Approve
                          </Button>
                        )}
                        {canExpApprove && ex.status !== "REVERSED" && (
                          <Button
                            size="sm"
                            variant="ghost"
                            onClick={() => {
                              setReasonModal({
                                kind: "expense",
                                id: ex.id,
                                title: `Reverse Expense ${ex.expenseNo}`,
                              });
                              setReasonText("");
                              setReasonErr(null);
                            }}
                          >
                            <RotateCcw className="h-3.5 w-3.5 text-red-600" />
                            Reverse
                          </Button>
                        )}
                      </div>
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </Card>
        </div>
      )}

      {tab === "periods" && (
        <div className="space-y-2.5">
          <div className="flex justify-end">
            {canPerClose && (
              <Button
                size="sm"
                onClick={() => {
                  setPerName("");
                  setPerFy("2026");
                  setPerStart("");
                  setPerEnd("");
                  setPerErr(null);
                  setPerOpen(true);
                }}
              >
                <Plus className="h-3.5 w-3.5" />
                New Period
              </Button>
            )}
          </div>
          <Card className="overflow-auto">
            <table className="w-full text-left text-xs">
              <thead className="bg-surface-muted text-2xs font-semibold text-ink-muted">
                <tr>
                  <th className="px-3 py-2">Period</th>
                  <th className="px-3 py-2">Fiscal Year</th>
                  <th className="px-3 py-2">Range</th>
                  <th className="px-3 py-2">Status</th>
                  <th className="px-3 py-2 text-right">Actions</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-border">
                {periods.map((p) => (
                  <tr key={p.id}>
                    <td className="px-3 py-1.5 font-medium">{p.name}</td>
                    <td className="px-3 py-1.5 font-mono">{p.fiscalYear}</td>
                    <td className="px-3 py-1.5 font-mono text-2xs">
                      {p.startDate} to {p.endDate}
                    </td>
                    <td className="px-3 py-1.5">
                      <Badge tone={p.status === "OPEN" ? "green" : "red"}>
                        {p.status}
                      </Badge>
                    </td>
                    <td className="px-3 py-1.5 text-right">
                      {p.status === "OPEN" && canPerClose && (
                        <Button
                          size="sm"
                          variant="secondary"
                          onClick={() =>
                            void accountingApi.closePeriod(p.id).then(reload)
                          }
                        >
                          <Lock className="h-3 w-3" />
                          Close Period
                        </Button>
                      )}
                      {p.status === "CLOSED" && canPerReopen && (
                        <Button
                          size="sm"
                          variant="ghost"
                          onClick={() => {
                            setReasonModal({
                              kind: "period",
                              id: p.id,
                              title: `Reopen Period ${p.name}`,
                            });
                            setReasonText("");
                            setReasonErr(null);
                          }}
                        >
                          <Unlock className="h-3 w-3" />
                          Reopen
                        </Button>
                      )}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </Card>
        </div>
      )}

      {/* General Ledger Modal */}
      <Dialog
        open={Boolean(glAccount)}
        title={glAccount ? `General Ledger — ${glAccount.code} ${glAccount.name}` : ""}
        onClose={() => setGlAccount(null)}
        widthClass="max-w-3xl"
      >
        <div className="max-h-80 overflow-auto rounded border border-border">
          <table className="w-full text-left text-2xs">
            <thead className="bg-surface-muted font-semibold text-ink-muted">
              <tr>
                <th className="px-2.5 py-1.5">Date</th>
                <th className="px-2.5 py-1.5">Txn #</th>
                <th className="px-2.5 py-1.5">Description</th>
                <th className="px-2.5 py-1.5 text-right">Debit</th>
                <th className="px-2.5 py-1.5 text-right">Credit</th>
                <th className="px-2.5 py-1.5 text-right">Balance</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-border">
              {glRows.map((r) => (
                <tr key={r.id}>
                  <td className="px-2.5 py-1">{r.txnDate}</td>
                  <td className="px-2.5 py-1 font-mono">{r.txnNumber}</td>
                  <td className="px-2.5 py-1">{r.description}</td>
                  <td className="px-2.5 py-1 text-right font-mono">
                    {r.debitMinor > 0 ? formatMoneyMinor(r.debitMinor, currencySymbol) : "—"}
                  </td>
                  <td className="px-2.5 py-1 text-right font-mono">
                    {r.creditMinor > 0 ? formatMoneyMinor(r.creditMinor, currencySymbol) : "—"}
                  </td>
                  <td className="px-2.5 py-1 text-right font-mono font-semibold">
                    {formatMoneyMinor(r.runningBalanceMinor, currencySymbol)}
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      </Dialog>

      {/* New Journal Modal */}
      <Dialog
        open={jOpen}
        title="New Manual Journal Entry"
        onClose={() => setJOpen(false)}
        widthClass="max-w-2xl"
      >
        <form onSubmit={handleSaveJournal} className="space-y-3">
          {jErr && (
            <div className="rounded border border-red-200 bg-red-50 px-3 py-2 text-xs text-red-700">
              {jErr}
            </div>
          )}
          <div className="grid grid-cols-3 gap-2">
            <Input
              label="Entry Date"
              type="date"
              value={jDate}
              onChange={(e) => setJDate(e.target.value)}
            />
            <div className="col-span-2">
              <Input
                label="Description *"
                value={jDesc}
                onChange={(e) => setJDesc(e.target.value)}
                required
              />
            </div>
          </div>
          <div className="space-y-1.5">
            {jLines.map((l, idx) => (
              <div key={l.key} className="grid grid-cols-12 gap-2">
                <div className="col-span-5">
                  <Select
                    label="Account"
                    value={l.accountId}
                    onChange={(e) =>
                      setJLines((p) =>
                        p.map((x, i) => (i === idx ? { ...x, accountId: e.target.value } : x))
                      )
                    }
                    options={accounts.map((a) => ({
                      value: a.id,
                      label: `${a.code} ${a.name}`,
                    }))}
                  />
                </div>
                <div className="col-span-3">
                  <Input
                    label="Debit"
                    value={l.debitStr}
                    onChange={(e) =>
                      setJLines((p) =>
                        p.map((x, i) => (i === idx ? { ...x, debitStr: e.target.value } : x))
                      )
                    }
                  />
                </div>
                <div className="col-span-3">
                  <Input
                    label="Credit"
                    value={l.creditStr}
                    onChange={(e) =>
                      setJLines((p) =>
                        p.map((x, i) => (i === idx ? { ...x, creditStr: e.target.value } : x))
                      )
                    }
                  />
                </div>
                <div className="col-span-1 flex items-end justify-end">
                  {jLines.length > 2 && (
                    <Button
                      type="button"
                      size="sm"
                      variant="ghost"
                      onClick={() => setJLines((p) => p.filter((_, i) => i !== idx))}
                    >
                      <Trash2 className="h-3.5 w-3.5 text-red-600" />
                    </Button>
                  )}
                </div>
              </div>
            ))}
          </div>
          <div className="flex items-center justify-between text-xs">
            <Button
              type="button"
              size="sm"
              variant="secondary"
              onClick={() =>
                setJLines((p) => [
                  ...p,
                  {
                    key: `${Date.now()}`,
                    accountId: accounts[0]?.id ?? "acct-cash",
                    debitStr: "0.00",
                    creditStr: "0.00",
                  },
                ])
              }
            >
              <Plus className="h-3 w-3" />
              Add Line
            </Button>
            {canJournalPost && (
              <label className="flex items-center gap-1.5">
                <input
                  type="checkbox"
                  checked={jPostNow}
                  onChange={(e) => setJPostNow(e.target.checked)}
                />
                Post Immediately
              </label>
            )}
          </div>
          <div className="flex justify-end gap-2 border-t border-border pt-3">
            <Button variant="secondary" size="sm" onClick={() => setJOpen(false)}>
              Cancel
            </Button>
            <Button type="submit" size="sm">
              {jPostNow && canJournalPost ? "Post Journal" : "Save Draft"}
            </Button>
          </div>
        </form>
      </Dialog>

      {/* New Expense Modal */}
      <Dialog open={expOpen} title="Record Expense" onClose={() => setExpOpen(false)}>
        <form onSubmit={handleCreateExpense} className="space-y-3">
          {expErr && (
            <div className="rounded border border-red-200 bg-red-50 px-3 py-2 text-xs text-red-700">
              {expErr}
            </div>
          )}
          <div className="grid grid-cols-2 gap-2">
            <Select
              label="Category *"
              value={expCatId}
              onChange={(e) => setExpCatId(e.target.value)}
              options={categories.map((c) => ({ value: c.id, label: c.name }))}
            />
            <Select
              label="Payment Method"
              value={expMethod}
              onChange={(e) =>
                setExpMethod(e.target.value as "CASH" | "BANK" | "CARD" | "OTHER")
              }
              options={[
                { value: "CASH", label: "Cash" },
                { value: "BANK", label: "Bank" },
                { value: "CARD", label: "Card" },
                { value: "OTHER", label: "Other" },
              ]}
            />
            <Input
              label={`Amount (${currencySymbol}) *`}
              value={expAmount}
              onChange={(e) => setExpAmount(e.target.value)}
              required
              autoFocus
            />
            <Input
              label="Expense Date"
              type="date"
              value={expDate}
              onChange={(e) => setExpDate(e.target.value)}
            />
          </div>
          <Input
            label="Vendor / Payee"
            value={expVendor}
            onChange={(e) => setExpVendor(e.target.value)}
          />
          <Input
            label="Notes"
            value={expNotes}
            onChange={(e) => setExpNotes(e.target.value)}
          />
          <div className="flex justify-end gap-2 border-t border-border pt-3">
            <Button variant="secondary" size="sm" onClick={() => setExpOpen(false)}>
              Cancel
            </Button>
            <Button type="submit" size="sm">
              Post Expense
            </Button>
          </div>
        </form>
      </Dialog>

      {/* New Period Modal */}
      <Dialog open={perOpen} title="Create Accounting Period" onClose={() => setPerOpen(false)}>
        <form onSubmit={handleCreatePeriod} className="space-y-3">
          {perErr && (
            <div className="rounded border border-red-200 bg-red-50 px-3 py-2 text-xs text-red-700">
              {perErr}
            </div>
          )}
          <div className="grid grid-cols-2 gap-2">
            <Input
              label="Period Name *"
              placeholder="e.g. Nov 2026"
              value={perName}
              onChange={(e) => setPerName(e.target.value)}
              required
            />
            <Input
              label="Fiscal Year *"
              value={perFy}
              onChange={(e) => setPerFy(e.target.value)}
              required
            />
            <Input
              label="Start Date *"
              type="date"
              value={perStart}
              onChange={(e) => setPerStart(e.target.value)}
              required
            />
            <Input
              label="End Date *"
              type="date"
              value={perEnd}
              onChange={(e) => setPerEnd(e.target.value)}
              required
            />
          </div>
          <div className="flex justify-end gap-2 border-t border-border pt-3">
            <Button variant="secondary" size="sm" onClick={() => setPerOpen(false)}>
              Cancel
            </Button>
            <Button type="submit" size="sm">
              Create Period
            </Button>
          </div>
        </form>
      </Dialog>

      {/* Reason Modal */}
      <Dialog
        open={Boolean(reasonModal)}
        title={reasonModal?.title ?? ""}
        onClose={() => setReasonModal(null)}
      >
        <form onSubmit={handleReasonSubmit} className="space-y-3">
          {reasonErr && (
            <div className="rounded border border-red-200 bg-red-50 px-3 py-2 text-xs text-red-700">
              {reasonErr}
            </div>
          )}
          <Input
            label="Reason *"
            value={reasonText}
            onChange={(e) => setReasonText(e.target.value)}
            required
            autoFocus
          />
          <div className="flex justify-end gap-2 border-t border-border pt-3">
            <Button variant="secondary" size="sm" onClick={() => setReasonModal(null)}>
              Cancel
            </Button>
            <Button type="submit" size="sm">
              Confirm
            </Button>
          </div>
        </form>
      </Dialog>
    </div>
  );
}
