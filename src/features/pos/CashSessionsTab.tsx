import { useState, type FormEvent } from "react";
import { Lock, Unlock } from "lucide-react";
import { Badge } from "@/components/ui/Badge";
import { Button } from "@/components/ui/Button";
import { Card, CardHeader } from "@/components/ui/Card";
import { DataTable, type ColumnDef } from "@/components/ui/DataTable";
import { Dialog } from "@/components/ui/Dialog";
import { Input } from "@/components/ui/Input";
import { Textarea } from "@/components/ui/Textarea";
import { useToast } from "@/components/ui/Toast";
import { formatDateTime, formatMoneyMinor, parseMoneyToMinor } from "@/lib/format";
import { backupApi, emailApi, IpcError, posApi } from "@/lib/ipc";
import type { CashSession } from "@/types/pos";

export function CashSessionsTab({
  sessions,
  activeSession,
  currencySymbol,
  timezone,
  canOpen,
  canClose,
  onChanged,
}: {
  sessions: CashSession[];
  activeSession: CashSession | null;
  currencySymbol: string;
  timezone: string;
  canOpen: boolean;
  canClose: boolean;
  onChanged: () => Promise<void>;
}) {
  const { notify } = useToast();
  const [openModal, setOpenModal] = useState(false);
  const [openingAmt, setOpeningAmt] = useState("0.00");
  const [openNotes, setOpenNotes] = useState("");
  const [openErr, setOpenErr] = useState<string | null>(null);

  const [closeModal, setCloseModal] = useState(false);
  const [countedAmt, setCountedAmt] = useState("");
  const [closeNotes, setCloseNotes] = useState("");
  const [closeErr, setCloseErr] = useState<string | null>(null);

  const handleOpen = async (e: FormEvent) => {
    e.preventDefault();
    setOpenErr(null);
    const minor = parseMoneyToMinor(openingAmt);
    if (minor === null) {
      setOpenErr("Enter a valid non-negative opening amount.");
      return;
    }
    try {
      await posApi.openCashSession(minor, openNotes || undefined);
      notify({ tone: "success", title: "Cash Session Opened" });
      setOpenModal(false);
      await onChanged();
    } catch (err) {
      setOpenErr(err instanceof IpcError ? err.message : "Failed to open session.");
    }
  };

  const handleClose = async (e: FormEvent) => {
    e.preventDefault();
    if (!activeSession) return;
    setCloseErr(null);
    const minor = parseMoneyToMinor(countedAmt);
    if (minor === null) {
      setCloseErr("Enter a valid counted cash amount.");
      return;
    }
    try {
      const closed = await posApi.closeCashSession(
        activeSession.id,
        minor,
        closeNotes || undefined
      );
      notify({
        tone: "info",
        title: "Cash Session Closed",
        message: `Variance: ${formatMoneyMinor(closed.varianceMinor ?? 0, currencySymbol)}`,
      });
      setCloseModal(false);
      await onChanged();
      void emailApi
        .autoSendIfDue()
        .then((msg) => {
          if (msg) {
            notify({
              tone: "success",
              title: "Daily Sales Email Sent",
              message: msg,
            });
          }
        })
        .catch(() => undefined);
      void backupApi
        .create({
          triggerLabel: "AUTO_REGISTER_CLOSE",
          notes: "Automatic backup on cash register close",
        })
        .then(() => {
          notify({
            tone: "success",
            title: "Auto-Backup Saved",
            message: "Database backup created automatically.",
          });
        })
        .catch(() => undefined);
    } catch (err) {
      setCloseErr(err instanceof IpcError ? err.message : "Failed to close session.");
    }
  };

  const parsedCounted = parseMoneyToMinor(countedAmt);
  const previewVariance =
    activeSession && parsedCounted !== null
      ? parsedCounted - activeSession.expectedCashMinor
      : null;

  const cols: ColumnDef<CashSession>[] = [
    {
      key: "reg",
      header: "Register",
      render: (s) => (
        <div>
          <div className="font-medium">{s.registerName}</div>
          <div className="text-2xs text-ink-muted">Opened by @{s.openedByUsername}</div>
        </div>
      ),
    },
    {
      key: "opened",
      header: "Opened / Closed",
      render: (s) => (
        <div className="text-2xs">
          <div>{formatDateTime(s.openedAt, timezone)}</div>
          <div className="text-ink-muted">
            {s.closedAt ? formatDateTime(s.closedAt, timezone) : "Active"}
          </div>
        </div>
      ),
    },
    {
      key: "status",
      header: "Status",
      render: (s) => (
        <Badge tone={s.status === "OPEN" ? "green" : "neutral"}>{s.status}</Badge>
      ),
    },
    {
      key: "opening",
      header: "Opening",
      align: "right",
      render: (s) => formatMoneyMinor(s.openingCashMinor, currencySymbol),
    },
    {
      key: "expected",
      header: "Expected",
      align: "right",
      render: (s) => formatMoneyMinor(s.expectedCashMinor, currencySymbol),
    },
    {
      key: "counted",
      header: "Counted",
      align: "right",
      render: (s) =>
        s.countedCashMinor !== null
          ? formatMoneyMinor(s.countedCashMinor, currencySymbol)
          : "—",
    },
    {
      key: "variance",
      header: "Variance",
      align: "right",
      render: (s) =>
        s.varianceMinor !== null ? (
          <Badge tone={s.varianceMinor === 0 ? "green" : "amber"}>
            {formatMoneyMinor(s.varianceMinor, currencySymbol)}
          </Badge>
        ) : (
          "—"
        ),
    },
  ];

  return (
    <div className="space-y-3">
      <Card>
        <CardHeader
          title="Current Shift Cash Register"
          subtitle={
            activeSession
              ? `${activeSession.registerName} • Opened ${formatDateTime(activeSession.openedAt, timezone)}`
              : "No active cash session open"
          }
          actions={
            activeSession
              ? canClose && (
                  <Button
                    variant="danger"
                    size="sm"
                    onClick={() => {
                      setCountedAmt("");
                      setCloseNotes("");
                      setCloseErr(null);
                      setCloseModal(true);
                    }}
                  >
                    <Lock className="h-3.5 w-3.5" />
                    Close Shift & Reconcile
                  </Button>
                )
              : canOpen && (
                  <Button
                    size="sm"
                    onClick={() => {
                      setOpeningAmt("0.00");
                      setOpenNotes("");
                      setOpenErr(null);
                      setOpenModal(true);
                    }}
                  >
                    <Unlock className="h-3.5 w-3.5" />
                    Open Cash Session
                  </Button>
                )
          }
        />
        {activeSession && (
          <div className="grid grid-cols-2 gap-3 p-3.5 sm:grid-cols-4">
            <div>
              <div className="text-2xs text-ink-muted">Opening Cash</div>
              <div className="font-mono text-sm font-semibold">
                {formatMoneyMinor(activeSession.openingCashMinor, currencySymbol)}
              </div>
            </div>
            <div>
              <div className="text-2xs text-ink-muted">Net Cash Sales</div>
              <div className="font-mono text-sm font-semibold text-emerald-700">
                +{formatMoneyMinor(activeSession.cashSalesMinor, currencySymbol)}
              </div>
            </div>
            <div>
              <div className="text-2xs text-ink-muted">Cash Refunds</div>
              <div className="font-mono text-sm font-semibold text-red-700">
                -{formatMoneyMinor(activeSession.cashRefundsMinor, currencySymbol)}
              </div>
            </div>
            <div>
              <div className="text-2xs text-ink-muted">Expected Drawer Cash</div>
              <div className="font-mono text-sm font-bold text-ink">
                {formatMoneyMinor(activeSession.expectedCashMinor, currencySymbol)}
              </div>
            </div>
          </div>
        )}
      </Card>

      <DataTable
        rows={sessions}
        columns={cols}
        rowKey={(s) => s.id}
        emptyMessage="No cash register sessions recorded yet."
        pageSize={10}
      />

      <Dialog
        open={openModal}
        title="Open Cash Register Session"
        onClose={() => setOpenModal(false)}
      >
        <form onSubmit={handleOpen} className="space-y-3">
          {openErr && (
            <div className="rounded border border-red-200 bg-red-50 px-3 py-1.5 text-xs text-red-700">
              {openErr}
            </div>
          )}
          <Input
            label={`Opening Float Cash (${currencySymbol}) *`}
            value={openingAmt}
            onChange={(e) => setOpeningAmt(e.target.value)}
            required
            autoFocus
          />
          <Textarea
            label="Shift Notes"
            value={openNotes}
            onChange={(e) => setOpenNotes(e.target.value)}
            rows={2}
          />
          <div className="flex justify-end gap-2 border-t border-border pt-3">
            <Button variant="secondary" size="sm" onClick={() => setOpenModal(false)}>
              Cancel
            </Button>
            <Button type="submit" size="sm">
              Open Shift
            </Button>
          </div>
        </form>
      </Dialog>

      <Dialog
        open={closeModal}
        title="Close & Reconcile Cash Session"
        onClose={() => setCloseModal(false)}
      >
        <form onSubmit={handleClose} className="space-y-3">
          {closeErr && (
            <div className="rounded border border-red-200 bg-red-50 px-3 py-1.5 text-xs text-red-700">
              {closeErr}
            </div>
          )}
          {activeSession && (
            <div className="rounded border border-border bg-surface-muted p-2.5 text-xs">
              Expected Drawer Cash:{" "}
              <strong className="font-mono">
                {formatMoneyMinor(activeSession.expectedCashMinor, currencySymbol)}
              </strong>
            </div>
          )}
          <Input
            label={`Counted Physical Cash (${currencySymbol}) *`}
            value={countedAmt}
            onChange={(e) => setCountedAmt(e.target.value)}
            required
            autoFocus
          />
          {previewVariance !== null && (
            <div className="text-xs">
              Calculated Difference:{" "}
              <strong className={previewVariance === 0 ? "text-emerald-700" : "text-amber-700"}>
                {formatMoneyMinor(previewVariance, currencySymbol)}
              </strong>
            </div>
          )}
          <Textarea
            label="Closing Notes"
            value={closeNotes}
            onChange={(e) => setCloseNotes(e.target.value)}
            rows={2}
          />
          <div className="flex justify-end gap-2 border-t border-border pt-3">
            <Button variant="secondary" size="sm" onClick={() => setCloseModal(false)}>
              Cancel
            </Button>
            <Button type="submit" size="sm" variant="danger">
              Confirm Close Shift
            </Button>
          </div>
        </form>
      </Dialog>
    </div>
  );
}
