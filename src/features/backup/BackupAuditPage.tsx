import { useCallback, useEffect, useMemo, useState, type ReactNode } from "react";
import {
  AlertTriangle,
  Archive,
  CheckCircle2,
  Database,
  Download,
  FileCheck2,
  FolderOpen,
  History,
  Lock,
  RefreshCw,
  RotateCcw,
  Search,
  ShieldAlert,
  ShieldCheck,
  Trash2,
  X,
} from "lucide-react";
import { Badge } from "@/components/ui/Badge";
import { Button } from "@/components/ui/Button";
import { Card } from "@/components/ui/Card";
import { useToast } from "@/components/ui/Toast";
import { auditApi, backupApi, IpcError } from "@/lib/ipc";
import { formatDateTime } from "@/lib/format";
import type { SessionUser } from "@/types/core";
import type {
  AuditChainVerification,
  AuditLogEntry,
  BackupOverview,
  BackupRecord,
  BackupVerification,
  RetentionPrunePreview,
} from "@/types/phase8";

interface BackupAuditPageProps {
  session: SessionUser;
  onDatabaseRestored?: () => void;
}

type TabId = "backup" | "audit";

function LocalModal({
  open,
  onClose,
  title,
  children,
}: {
  open: boolean;
  onClose: () => void;
  title: string;
  children: ReactNode;
}) {
  if (!open) return null;
  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-slate-900/50 p-4">
      <div className="w-full max-w-lg rounded-xl border border-slate-200 bg-white shadow-xl">
        <div className="flex items-center justify-between border-b border-slate-200 px-4 py-3">
          <h3 className="text-sm font-semibold text-slate-900">{title}</h3>
          <button
            type="button"
            onClick={onClose}
            aria-label="Close modal"
            className="rounded p-1 text-slate-400 hover:bg-slate-100 hover:text-slate-600"
          >
            <X className="h-4 w-4" />
          </button>
        </div>
        <div className="p-4">{children}</div>
      </div>
    </div>
  );
}

function formatBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
}

function downloadBytes(bytes: number[], fileName: string, mime: string) {
  const blob = new Blob([new Uint8Array(bytes)], { type: mime });
  const url = URL.createObjectURL(blob);
  const a = document.createElement("a");
  a.href = url;
  a.download = fileName;
  a.click();
  URL.revokeObjectURL(url);
}

function formatTriggerLabel(label: string): string {
  switch (label) {
    case "MANUAL":
      return "Manual";
    case "AUTO_ON_CLOSE":
      return "Auto on Close";
    case "PRE_RESTORE":
      return "Pre-Restore";
    case "SCHEDULED":
      return "Scheduled";
    default:
      return label;
  }
}

export function BackupAuditPage({ session, onDatabaseRestored }: BackupAuditPageProps) {
  const { notify } = useToast();
  const canViewBackup = session.permissions.includes("backup.view");
  const canCreateBackup = session.permissions.includes("backup.create");
  const canRestoreBackup = session.permissions.includes("backup.restore");
  const canDeleteBackup = session.permissions.includes("backup.delete");
  const canViewAudit = session.permissions.includes("audit.view");
  const canVerifyAudit = session.permissions.includes("audit.integrity.verify");
  const canExportAudit = session.permissions.includes("audit.export");

  const defaultTab: TabId = canViewBackup ? "backup" : "audit";
  const [activeTab, setActiveTab] = useState<TabId>(defaultTab);

  // Backup state
  const [overview, setOverview] = useState<BackupOverview | null>(null);
  const [backupLoading, setBackupLoading] = useState(false);
  const [customDir, setCustomDir] = useState("");
  const [backupNotes, setBackupNotes] = useState("");
  const [creatingBackup, setCreatingBackup] = useState(false);

  // Verify / Restore modal state
  const [verifyPath, setVerifyPath] = useState("");
  const [manifestPath, setManifestPath] = useState("");
  const [verification, setVerification] = useState<BackupVerification | null>(null);
  const [verifying, setVerifying] = useState(false);
  const [restoreTarget, setRestoreTarget] = useState<{
    backupPath: string;
    manifestPath?: string;
    fileName: string;
  } | null>(null);
  const [restoreConfirmText, setRestoreConfirmText] = useState("");
  const [restoring, setRestoring] = useState(false);

  // Retention prune modal
  const [prunePreview, setPrunePreview] = useState<RetentionPrunePreview | null>(null);
  const [pruning, setPruning] = useState(false);

  // Audit state
  const [auditItems, setAuditItems] = useState<AuditLogEntry[]>([]);
  const [auditTotal, setAuditTotal] = useState(0);
  const [auditLoading, setAuditLoading] = useState(false);
  const [auditPage, setAuditPage] = useState(0);
  const [auditSearch, setAuditSearch] = useState("");
  const [auditModule, setAuditModule] = useState("");
  const [auditAction, setAuditAction] = useState("");
  const [auditUsername, setAuditUsername] = useState("");
  const [auditFromDate, setAuditFromDate] = useState("");
  const [auditToDate, setAuditToDate] = useState("");
  const [selectedAudit, setSelectedAudit] = useState<AuditLogEntry | null>(null);
  const [chainResult, setChainResult] = useState<AuditChainVerification | null>(null);
  const [verifyingChain, setVerifyingChain] = useState(false);
  const [exportingCsv, setExportingCsv] = useState(false);

  const pageSize = 25;

  const loadBackupOverview = useCallback(async () => {
    if (!canViewBackup) return;
    setBackupLoading(true);
    try {
      const data = await backupApi.getOverview();
      setOverview(data);
    } catch (err) {
      notify({
        tone: "error",
        title: err instanceof IpcError ? err.message : "Failed to load backup overview",
      });
    } finally {
      setBackupLoading(false);
    }
  }, [canViewBackup, notify]);

  const loadAuditLogs = useCallback(
    async (pageIndex: number) => {
      if (!canViewAudit) return;
      setAuditLoading(true);
      try {
        const page = await auditApi.list({
          dateFrom: auditFromDate || undefined,
          dateTo: auditToDate || undefined,
          username: auditUsername.trim() || undefined,
          action: auditAction.trim() || undefined,
          module: auditModule.trim() || undefined,
          search: auditSearch.trim() || undefined,
          limit: pageSize,
          offset: pageIndex * pageSize,
        });
        setAuditItems(page.items);
        setAuditTotal(page.total);
      } catch (err) {
        notify({
          tone: "error",
          title: err instanceof IpcError ? err.message : "Failed to load audit logs",
        });
      } finally {
        setAuditLoading(false);
      }
    },
    [
      auditAction,
      auditFromDate,
      auditModule,
      auditSearch,
      auditToDate,
      auditUsername,
      canViewAudit,
      notify,
    ],
  );

  useEffect(() => {
    let active = true;
    if (canViewBackup) {
      void backupApi
        .getOverview()
        .then((data) => {
          if (active) setOverview(data);
        })
        .catch(() => {
          /* handled by manual actions */
        });
    }
    if (canViewAudit) {
      void auditApi
        .list({ limit: pageSize, offset: 0 })
        .then((page) => {
          if (active) {
            setAuditItems(page.items);
            setAuditTotal(page.total);
          }
        })
        .catch(() => {
          /* handled by manual actions */
        });
    }
    return () => {
      active = false;
    };
  }, [canViewAudit, canViewBackup]);

  const handleCreateBackup = async (useCustomDir: boolean) => {
    setCreatingBackup(true);
    try {
      const dest = useCustomDir ? customDir.trim() : undefined;
      if (useCustomDir && !dest) {
        notify({ tone: "error", title: "Enter a local or USB folder path first." });
        setCreatingBackup(false);
        return;
      }
      const created = await backupApi.create({
        destinationDir: dest,
        triggerLabel: "MANUAL",
        notes: backupNotes.trim() || undefined,
      });
      notify({
        tone: "success",
        title: `Backup created: ${created.fileName} (${formatBytes(created.sizeBytes)})`,
      });
      setBackupNotes("");
      await loadBackupOverview();
      if (canViewAudit) await loadAuditLogs(auditPage);
    } catch (err) {
      notify({
        tone: "error",
        title: err instanceof IpcError ? err.message : "Backup failed",
      });
    } finally {
      setCreatingBackup(false);
    }
  };

  const handleVerifyFile = async (pathToVerify: string, manifest?: string) => {
    if (!pathToVerify.trim()) {
      notify({ tone: "error", title: "Enter a backup file path to verify." });
      return;
    }
    setVerifying(true);
    try {
      const result = await backupApi.verifyFile(pathToVerify.trim(), manifest?.trim() || undefined);
      setVerification(result);
      if (result.valid) {
        notify({ tone: "success", title: `Backup verified: ${result.fileName}` });
      } else {
        notify({
          tone: "error",
          title: result.errorMessage ?? "Backup verification failed",
        });
      }
    } catch (err) {
      notify({
        tone: "error",
        title: err instanceof IpcError ? err.message : "Verification failed",
      });
    } finally {
      setVerifying(false);
    }
  };

  const handleOpenRestoreModal = async (record: BackupRecord) => {
    setRestoreConfirmText("");
    setRestoreTarget({
      backupPath: record.filePath,
      manifestPath: record.manifestPath ?? undefined,
      fileName: record.fileName,
    });
    await handleVerifyFile(record.filePath, record.manifestPath ?? undefined);
  };

  const handleExecuteRestore = async () => {
    if (!restoreTarget) return;
    if (restoreConfirmText.trim().toUpperCase() !== "RESTORE") {
      notify({ tone: "error", title: 'Type "RESTORE" to confirm database replacement.' });
      return;
    }
    setRestoring(true);
    try {
      const res = await backupApi.restore({
        backupPath: restoreTarget.backupPath,
        manifestPath: restoreTarget.manifestPath,
        confirm: true,
      });
      notify({ tone: "success", title: res.message });
      setRestoreTarget(null);
      setRestoreConfirmText("");
      await loadBackupOverview();
      if (canViewAudit) await loadAuditLogs(0);
      onDatabaseRestored?.();
    } catch (err) {
      notify({
        tone: "error",
        title: err instanceof IpcError ? err.message : "Restore failed",
      });
    } finally {
      setRestoring(false);
    }
  };

  const handlePreviewPrune = async () => {
    try {
      const preview = await backupApi.previewPrune();
      setPrunePreview(preview);
    } catch (err) {
      notify({
        tone: "error",
        title: err instanceof IpcError ? err.message : "Failed to preview pruning",
      });
    }
  };

  const handleConfirmPrune = async () => {
    setPruning(true);
    try {
      const removed = await backupApi.prune();
      notify({
        tone: "success",
        title: `Pruned ${removed} old backup(s) according to retention policy.`,
      });
      setPrunePreview(null);
      await loadBackupOverview();
    } catch (err) {
      notify({
        tone: "error",
        title: err instanceof IpcError ? err.message : "Pruning failed",
      });
    } finally {
      setPruning(false);
    }
  };

  const handleDeleteBackup = async (record: BackupRecord) => {
    try {
      await backupApi.deleteBackup(record.id);
      notify({ tone: "success", title: `Removed backup ${record.fileName}` });
      await loadBackupOverview();
    } catch (err) {
      notify({
        tone: "error",
        title: err instanceof IpcError ? err.message : "Could not delete backup",
      });
    }
  };

  const handleVerifyAuditChain = async () => {
    setVerifyingChain(true);
    try {
      const result = await auditApi.verifyChain();
      setChainResult(result);
      notify({
        tone: result.valid ? "success" : "error",
        title: result.valid
          ? `Audit hash chain verified (${result.checkedCount} entries)`
          : `Hash chain mismatch at ${result.brokenAuditId ?? "unknown entry"}`,
      });
    } catch (err) {
      notify({
        tone: "error",
        title: err instanceof IpcError ? err.message : "Failed to verify audit chain",
      });
    } finally {
      setVerifyingChain(false);
    }
  };

  const handleExportAuditCsv = async () => {
    setExportingCsv(true);
    try {
      const res = await auditApi.exportCsv({
        dateFrom: auditFromDate || undefined,
        dateTo: auditToDate || undefined,
        username: auditUsername.trim() || undefined,
        action: auditAction.trim() || undefined,
        module: auditModule.trim() || undefined,
        search: auditSearch.trim() || undefined,
      });
      downloadBytes(res.bytes, res.fileName, "text/csv;charset=utf-8");
      notify({
        tone: "success",
        title: `Exported ${res.rowCount} audit rows to ${res.fileName}`,
      });
    } catch (err) {
      notify({
        tone: "error",
        title: err instanceof IpcError ? err.message : "Export failed",
      });
    } finally {
      setExportingCsv(false);
    }
  };

  const totalPages = useMemo(() => Math.max(1, Math.ceil(auditTotal / pageSize)), [auditTotal]);

  return (
    <div className="space-y-4">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h1 className="text-xl font-semibold text-slate-900">
            Data Protection, Backup & Immutable Audit
          </h1>
          <p className="text-sm text-slate-500">
            Offline SQLite hot backups, SHA-256 verification, safe restore with automatic rollback,
            and hash-chained audit logs.
          </p>
        </div>

        <div className="flex items-center gap-2 rounded-lg border border-slate-200 bg-white p-1">
          {canViewBackup && (
            <button
              type="button"
              onClick={() => setActiveTab("backup")}
              className={`flex items-center gap-1.5 rounded-md px-3 py-1.5 text-sm font-medium transition ${
                activeTab === "backup"
                  ? "bg-teal-600 text-white shadow-sm"
                  : "text-slate-600 hover:bg-slate-100"
              }`}
            >
              <Database className="h-4 w-4" />
              Backup & Restore
            </button>
          )}
          {canViewAudit && (
            <button
              type="button"
              onClick={() => setActiveTab("audit")}
              className={`flex items-center gap-1.5 rounded-md px-3 py-1.5 text-sm font-medium transition ${
                activeTab === "audit"
                  ? "bg-teal-600 text-white shadow-sm"
                  : "text-slate-600 hover:bg-slate-100"
              }`}
            >
              <ShieldCheck className="h-4 w-4" />
              Immutable Audit Log
            </button>
          )}
        </div>
      </div>

      {activeTab === "backup" && canViewBackup && (
        <div className="space-y-4">
          <div className="grid grid-cols-1 gap-3 md:grid-cols-4">
            <Card className="p-3.5">
              <div className="text-xs font-medium uppercase tracking-wide text-slate-500">
                Last Verified Backup
              </div>
              <div className="mt-1 text-sm font-semibold text-slate-900">
                {overview?.lastBackup
                  ? formatDateTime(overview.lastBackup.createdAt)
                  : "No backups yet"}
              </div>
              <div className="mt-1 text-xs text-slate-500">
                {overview?.lastBackup
                  ? `${formatBytes(overview.lastBackup.sizeBytes)} · ${formatTriggerLabel(overview.lastBackup.triggerLabel)}`
                  : "Create your first backup below"}
              </div>
            </Card>

            <Card className="p-3.5">
              <div className="text-xs font-medium uppercase tracking-wide text-slate-500">
                Verified Backups
              </div>
              <div className="mt-1 text-2xl font-bold text-teal-700">
                {overview?.verifiedCount ?? 0}
              </div>
              <div className="mt-1 text-xs text-slate-500">
                Total recorded: {overview?.totalCount ?? 0}
              </div>
            </Card>

            <Card className="p-3.5">
              <div className="text-xs font-medium uppercase tracking-wide text-slate-500">
                Retention Policy
              </div>
              <div className="mt-1 text-sm font-semibold text-slate-900">
                Keep {overview?.retentionCount ?? 14} verified backups
              </div>
              <div className="mt-1 text-xs text-slate-500">
                Auto-backup on close: {overview?.autoOnClose ? "Enabled" : "Disabled"}
              </div>
            </Card>

            <Card className="p-3.5">
              <div className="text-xs font-medium uppercase tracking-wide text-slate-500">
                Primary Backup Folder
              </div>
              <div
                className="mt-1 truncate font-mono text-xs text-slate-700"
                title={overview?.backupDirectory}
              >
                {overview?.backupDirectory ?? "—"}
              </div>
              <div className="mt-2 flex gap-2">
                <Button
                  size="sm"
                  variant="secondary"
                  onClick={() => void loadBackupOverview()}
                  disabled={backupLoading}
                >
                  <RefreshCw className="mr-1 h-3.5 w-3.5" />
                  Refresh
                </Button>
                {canDeleteBackup && (
                  <Button size="sm" variant="secondary" onClick={() => void handlePreviewPrune()}>
                    <Archive className="mr-1 h-3.5 w-3.5" />
                    Prune Old
                  </Button>
                )}
              </div>
            </Card>
          </div>

          <div className="grid grid-cols-1 gap-4 lg:grid-cols-2">
            <Card className="space-y-3 p-4">
              <div className="flex items-center justify-between">
                <h2 className="text-sm font-semibold text-slate-900">
                  Create Offline Backup Snapshot
                </h2>
                <Badge tone="green">SQLite Hot Backup</Badge>
              </div>
              <p className="text-xs text-slate-500">
                Uses SQLite Online Backup API (WAL-safe) and generates a `.sha256.json` manifest
                with schema version, pharmacy identity, and SHA-256 digest.
              </p>

              <div className="space-y-2">
                <label className="block text-xs font-medium text-slate-700">
                  Optional Notes
                  <input
                    type="text"
                    value={backupNotes}
                    onChange={(e) => setBackupNotes(e.target.value)}
                    placeholder="e.g. Before monthly stock take"
                    className="mt-1 w-full rounded-md border border-slate-300 px-2.5 py-1.5 text-sm"
                  />
                </label>

                <div className="flex flex-wrap gap-2">
                  <Button
                    onClick={() => void handleCreateBackup(false)}
                    disabled={!canCreateBackup || creatingBackup}
                  >
                    <Database className="mr-1.5 h-4 w-4" />
                    {creatingBackup ? "Creating Backup..." : "Backup to Default Folder"}
                  </Button>
                </div>
              </div>

              <div className="border-t border-slate-200 pt-3">
                <label className="block text-xs font-medium text-slate-700">
                  Export to Custom / USB Drive Folder
                  <div className="mt-1 flex gap-2">
                    <input
                      type="text"
                      value={customDir}
                      onChange={(e) => setCustomDir(e.target.value)}
                      placeholder="/media/usb/pharmadesk-backups or D:\Backups"
                      className="flex-1 rounded-md border border-slate-300 px-2.5 py-1.5 font-mono text-xs"
                    />
                    <Button
                      variant="secondary"
                      onClick={() => void handleCreateBackup(true)}
                      disabled={!canCreateBackup || creatingBackup}
                    >
                      <FolderOpen className="mr-1.5 h-4 w-4" />
                      Export Backup
                    </Button>
                  </div>
                </label>
              </div>
            </Card>

            <Card className="space-y-3 p-4">
              <div className="flex items-center justify-between">
                <h2 className="text-sm font-semibold text-slate-900">
                  Verify or Restore External Backup File
                </h2>
                <Badge tone="neutral">SHA-256 + PRAGMA check</Badge>
              </div>

              <div className="grid grid-cols-1 gap-2">
                <label className="block text-xs font-medium text-slate-700">
                  Backup `.db` File Path
                  <input
                    type="text"
                    value={verifyPath}
                    onChange={(e) => setVerifyPath(e.target.value)}
                    placeholder="/path/to/pharmadesk_backup_....db"
                    className="mt-1 w-full rounded-md border border-slate-300 px-2.5 py-1.5 font-mono text-xs"
                  />
                </label>
                <label className="block text-xs font-medium text-slate-700">
                  Manifest `.sha256.json` Path (optional, auto-detected if adjacent)
                  <input
                    type="text"
                    value={manifestPath}
                    onChange={(e) => setManifestPath(e.target.value)}
                    placeholder="/path/to/pharmadesk_backup_....db.sha256.json"
                    className="mt-1 w-full rounded-md border border-slate-300 px-2.5 py-1.5 font-mono text-xs"
                  />
                </label>
              </div>

              <div className="flex flex-wrap gap-2">
                <Button
                  variant="secondary"
                  onClick={() => void handleVerifyFile(verifyPath, manifestPath)}
                  disabled={verifying || !verifyPath.trim()}
                >
                  <FileCheck2 className="mr-1.5 h-4 w-4" />
                  {verifying ? "Verifying..." : "Verify Backup File"}
                </Button>
                {canRestoreBackup && (
                  <Button
                    variant="danger"
                    disabled={!verifyPath.trim()}
                    onClick={() => {
                      setRestoreConfirmText("");
                      setRestoreTarget({
                        backupPath: verifyPath.trim(),
                        manifestPath: manifestPath.trim() || undefined,
                        fileName: verifyPath.trim().split(/[/\\]/).pop() ?? "backup.db",
                      });
                      void handleVerifyFile(verifyPath, manifestPath);
                    }}
                  >
                    <RotateCcw className="mr-1.5 h-4 w-4" />
                    Restore from Path
                  </Button>
                )}
              </div>

              {verification && (
                <div
                  className={`rounded-md border p-2.5 text-xs ${
                    verification.valid
                      ? "border-emerald-200 bg-emerald-50 text-emerald-900"
                      : "border-rose-200 bg-rose-50 text-rose-900"
                  }`}
                >
                  <div className="flex items-center gap-1.5 font-semibold">
                    {verification.valid ? (
                      <CheckCircle2 className="h-4 w-4 text-emerald-600" />
                    ) : (
                      <AlertTriangle className="h-4 w-4 text-rose-600" />
                    )}
                    {verification.valid ? "Backup Passed All Integrity Checks" : "Verification Failed"}
                  </div>
                  <div className="mt-1 grid grid-cols-2 gap-1">
                    <span>Integrity Check: {verification.integrityOk ? "OK" : "FAILED"}</span>
                    <span>Foreign Keys: {verification.foreignKeysOk ? "OK" : "FAILED"}</span>
                    <span>
                      Manifest SHA-256: {verification.checksumMatchesManifest ? "MATCH" : "MISMATCH"}
                    </span>
                    <span>Schema v{verification.schemaVersion}</span>
                  </div>
                  {verification.errorMessage && (
                    <div className="mt-1 font-medium">{verification.errorMessage}</div>
                  )}
                </div>
              )}
            </Card>
          </div>

          <Card className="overflow-hidden">
            <div className="flex items-center justify-between border-b border-slate-200 px-4 py-3">
              <div className="flex items-center gap-2">
                <History className="h-4 w-4 text-slate-500" />
                <h2 className="text-sm font-semibold text-slate-900">Backup History</h2>
              </div>
              <span className="text-xs text-slate-500">
                Showing {overview?.history.length ?? 0} backup record(s)
              </span>
            </div>

            <div className="overflow-x-auto">
              <table className="w-full text-left text-xs">
                <thead className="bg-slate-50 text-slate-600">
                  <tr>
                    <th className="px-3 py-2 font-medium">Created</th>
                    <th className="px-3 py-2 font-medium">File Name</th>
                    <th className="px-3 py-2 font-medium">Trigger</th>
                    <th className="px-3 py-2 font-medium">Size</th>
                    <th className="px-3 py-2 font-medium">SHA-256</th>
                    <th className="px-3 py-2 font-medium">Status</th>
                    <th className="px-3 py-2 text-right font-medium">Actions</th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-slate-200">
                  {(overview?.history ?? []).length === 0 ? (
                    <tr>
                      <td colSpan={7} className="px-3 py-6 text-center text-slate-500">
                        No backup records found. Create a backup to protect your pharmacy data.
                      </td>
                    </tr>
                  ) : (
                    overview?.history.map((item) => (
                      <tr key={item.id} className="hover:bg-slate-50">
                        <td className="whitespace-nowrap px-3 py-2 text-slate-700">
                          {formatDateTime(item.createdAt)}
                        </td>
                        <td className="px-3 py-2 font-mono text-slate-900" title={item.filePath}>
                          {item.fileName}
                        </td>
                        <td className="px-3 py-2">
                          <Badge tone="neutral">{formatTriggerLabel(item.triggerLabel)}</Badge>
                        </td>
                        <td className="whitespace-nowrap px-3 py-2 text-slate-600">
                          {formatBytes(item.sizeBytes)}
                        </td>
                        <td className="px-3 py-2 font-mono text-slate-500" title={item.sha256Checksum}>
                          {item.sha256Checksum.slice(0, 12)}…
                        </td>
                        <td className="px-3 py-2">
                          {item.fileExists ? (
                            <Badge
                              tone={item.integrityStatus === "VERIFIED" ? "green" : "amber"}
                            >
                              {item.integrityStatus}
                            </Badge>
                          ) : (
                            <Badge tone="red">FILE MISSING</Badge>
                          )}
                        </td>
                        <td className="whitespace-nowrap px-3 py-2 text-right">
                          <div className="inline-flex items-center gap-1.5">
                            <Button
                              size="sm"
                              variant="secondary"
                              disabled={!item.fileExists}
                              onClick={() =>
                                void handleVerifyFile(item.filePath, item.manifestPath ?? undefined)
                              }
                            >
                              Verify
                            </Button>
                            {canRestoreBackup && (
                              <Button
                                size="sm"
                                variant="secondary"
                                disabled={!item.fileExists}
                                onClick={() => void handleOpenRestoreModal(item)}
                              >
                                Restore
                              </Button>
                            )}
                            {canDeleteBackup && (
                              <Button
                                size="sm"
                                variant="ghost"
                                title="Delete backup"
                                onClick={() => void handleDeleteBackup(item)}
                              >
                                <Trash2 className="h-3.5 w-3.5 text-rose-600" />
                              </Button>
                            )}
                          </div>
                        </td>
                      </tr>
                    ))
                  )}
                </tbody>
              </table>
            </div>
          </Card>
        </div>
      )}

      {activeTab === "audit" && canViewAudit && (
        <div className="space-y-4">
          <Card className="flex flex-wrap items-center justify-between gap-3 p-3.5">
            <div className="flex items-center gap-2.5">
              <Lock className="h-5 w-5 text-teal-600" />
              <div>
                <div className="text-sm font-semibold text-slate-900">
                  Append-Only Audit Trail ({auditTotal} matching entries)
                </div>
                <div className="text-xs text-slate-500">
                  Protected by SQLite update/delete triggers and SHA-256 entry chaining.
                </div>
              </div>
            </div>

            <div className="flex flex-wrap items-center gap-2">
              {canVerifyAudit && (
                <Button
                  variant="secondary"
                  size="sm"
                  onClick={() => void handleVerifyAuditChain()}
                  disabled={verifyingChain}
                >
                  <ShieldCheck className="mr-1.5 h-4 w-4" />
                  {verifyingChain ? "Verifying..." : "Verify Hash Chain"}
                </Button>
              )}
              {canExportAudit && (
                <Button
                  variant="secondary"
                  size="sm"
                  onClick={() => void handleExportAuditCsv()}
                  disabled={exportingCsv}
                >
                  <Download className="mr-1.5 h-4 w-4" />
                  {exportingCsv ? "Exporting..." : "Export CSV"}
                </Button>
              )}
            </div>
          </Card>

          {chainResult && (
            <div
              className={`rounded-lg border p-3 text-xs ${
                chainResult.valid
                  ? "border-emerald-200 bg-emerald-50 text-emerald-900"
                  : "border-rose-200 bg-rose-50 text-rose-900"
              }`}
            >
              <div className="flex items-center gap-2 font-semibold">
                {chainResult.valid ? (
                  <ShieldCheck className="h-4 w-4 text-emerald-600" />
                ) : (
                  <ShieldAlert className="h-4 w-4 text-rose-600" />
                )}
                {chainResult.valid
                  ? `Hash Chain Intact: ${chainResult.checkedCount} chained entries verified`
                  : `Tamper Detected at entry ${chainResult.brokenAuditId ?? "unknown"}`}
                {chainResult.legacyUnchainedCount > 0 && (
                  <span className="font-normal text-slate-600">
                    ({chainResult.legacyUnchainedCount} legacy pre-v7 rows)
                  </span>
                )}
              </div>
              <p className="mt-1 text-slate-600">{chainResult.limitationNote}</p>
            </div>
          )}

          <Card className="p-3.5">
            <div className="grid grid-cols-1 gap-2 sm:grid-cols-2 lg:grid-cols-6">
              <div className="lg:col-span-2">
                <label className="block text-xs font-medium text-slate-600">
                  Search
                  <div className="relative mt-1">
                    <Search className="absolute left-2.5 top-2 h-3.5 w-3.5 text-slate-400" />
                    <input
                      type="text"
                      value={auditSearch}
                      onChange={(e) => setAuditSearch(e.target.value)}
                      placeholder="Summary, record ID, details..."
                      className="w-full rounded-md border border-slate-300 py-1.5 pl-8 pr-2.5 text-xs"
                    />
                  </div>
                </label>
              </div>

              <label className="block text-xs font-medium text-slate-600">
                Module
                <input
                  type="text"
                  value={auditModule}
                  onChange={(e) => setAuditModule(e.target.value)}
                  placeholder="e.g. BACKUP, POS"
                  className="mt-1 w-full rounded-md border border-slate-300 px-2.5 py-1.5 text-xs"
                />
              </label>

              <label className="block text-xs font-medium text-slate-600">
                Action
                <input
                  type="text"
                  value={auditAction}
                  onChange={(e) => setAuditAction(e.target.value)}
                  placeholder="e.g. BACKUP_CREATED"
                  className="mt-1 w-full rounded-md border border-slate-300 px-2.5 py-1.5 text-xs"
                />
              </label>

              <label className="block text-xs font-medium text-slate-600">
                Username
                <input
                  type="text"
                  value={auditUsername}
                  onChange={(e) => setAuditUsername(e.target.value)}
                  placeholder="e.g. owner"
                  className="mt-1 w-full rounded-md border border-slate-300 px-2.5 py-1.5 text-xs"
                />
              </label>

              <div className="flex items-end gap-2">
                <Button
                  size="sm"
                  onClick={() => {
                    setAuditPage(0);
                    void loadAuditLogs(0);
                  }}
                  disabled={auditLoading}
                >
                  Apply
                </Button>
                <Button
                  size="sm"
                  variant="secondary"
                  onClick={() => {
                    setAuditSearch("");
                    setAuditModule("");
                    setAuditAction("");
                    setAuditUsername("");
                    setAuditFromDate("");
                    setAuditToDate("");
                    setAuditPage(0);
                    void auditApi
                      .list({ limit: pageSize, offset: 0 })
                      .then((page) => {
                        setAuditItems(page.items);
                        setAuditTotal(page.total);
                      });
                  }}
                >
                  Reset
                </Button>
              </div>
            </div>

            <div className="mt-2 flex flex-wrap gap-3">
              <label className="text-xs text-slate-600">
                From Date{" "}
                <input
                  type="date"
                  value={auditFromDate}
                  onChange={(e) => setAuditFromDate(e.target.value)}
                  className="ml-1 rounded border border-slate-300 px-2 py-1 text-xs"
                />
              </label>
              <label className="text-xs text-slate-600">
                To Date{" "}
                <input
                  type="date"
                  value={auditToDate}
                  onChange={(e) => setAuditToDate(e.target.value)}
                  className="ml-1 rounded border border-slate-300 px-2 py-1 text-xs"
                />
              </label>
            </div>
          </Card>

          <Card className="overflow-hidden">
            <div className="overflow-x-auto">
              <table className="w-full text-left text-xs">
                <thead className="bg-slate-50 text-slate-600">
                  <tr>
                    <th className="px-3 py-2 font-medium">Timestamp</th>
                    <th className="px-3 py-2 font-medium">User</th>
                    <th className="px-3 py-2 font-medium">Module</th>
                    <th className="px-3 py-2 font-medium">Action</th>
                    <th className="px-3 py-2 font-medium">Summary</th>
                    <th className="px-3 py-2 font-medium">Hash</th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-slate-200">
                  {auditItems.length === 0 ? (
                    <tr>
                      <td colSpan={6} className="px-3 py-6 text-center text-slate-500">
                        {auditLoading ? "Loading audit trail..." : "No matching audit entries."}
                      </td>
                    </tr>
                  ) : (
                    auditItems.map((entry) => (
                      <tr
                        key={entry.id}
                        onClick={() => setSelectedAudit(entry)}
                        className="cursor-pointer hover:bg-slate-50"
                      >
                        <td className="whitespace-nowrap px-3 py-2 text-slate-600">
                          {formatDateTime(entry.createdAt)}
                        </td>
                        <td className="whitespace-nowrap px-3 py-2 font-medium text-slate-900">
                          {entry.username}
                          {entry.roleSnapshot ? (
                            <span className="ml-1 text-[10px] text-slate-400">
                              ({entry.roleSnapshot})
                            </span>
                          ) : null}
                        </td>
                        <td className="px-3 py-2">
                          <Badge tone="neutral">{entry.module}</Badge>
                        </td>
                        <td className="whitespace-nowrap px-3 py-2 font-mono text-slate-800">
                          {entry.action}
                        </td>
                        <td className="max-w-md truncate px-3 py-2 text-slate-700">
                          {entry.summary}
                        </td>
                        <td className="px-3 py-2 font-mono text-slate-400">
                          {entry.entryHash ? `${entry.entryHash.slice(0, 10)}…` : "legacy"}
                        </td>
                      </tr>
                    ))
                  )}
                </tbody>
              </table>
            </div>

            <div className="flex items-center justify-between border-t border-slate-200 px-4 py-2.5 text-xs text-slate-600">
              <span>
                Page {auditPage + 1} of {totalPages} ({auditTotal} total)
              </span>
              <div className="flex gap-2">
                <Button
                  size="sm"
                  variant="secondary"
                  disabled={auditPage === 0 || auditLoading}
                  onClick={() => {
                    const next = Math.max(0, auditPage - 1);
                    setAuditPage(next);
                    void loadAuditLogs(next);
                  }}
                >
                  Previous
                </Button>
                <Button
                  size="sm"
                  variant="secondary"
                  disabled={auditPage + 1 >= totalPages || auditLoading}
                  onClick={() => {
                    const next = auditPage + 1;
                    setAuditPage(next);
                    void loadAuditLogs(next);
                  }}
                >
                  Next
                </Button>
              </div>
            </div>
          </Card>
        </div>
      )}

      <LocalModal
        open={Boolean(restoreTarget)}
        onClose={() => setRestoreTarget(null)}
        title="Confirm Database Restore"
      >
        {restoreTarget && (
          <div className="space-y-3 text-sm">
            <div className="rounded-md border border-amber-300 bg-amber-50 p-3 text-xs text-amber-900">
              <strong>Warning:</strong> Restoring replaces the active pharmacy database with{" "}
              <span className="font-mono">{restoreTarget.fileName}</span>. A pre-restore safety
              snapshot of the current database will be created automatically before replacement, and
              any failure rolls back automatically.
            </div>

            {verification && (
              <div className="rounded-md border border-slate-200 bg-slate-50 p-2.5 text-xs">
                <div>
                  Verification Status:{" "}
                  <strong>{verification.valid ? "VERIFIED" : "FAILED"}</strong>
                </div>
                {verification.errorMessage && (
                  <div className="mt-1 text-rose-600">{verification.errorMessage}</div>
                )}
              </div>
            )}

            <label className="block text-xs font-medium text-slate-700">
              Type <span className="font-mono font-bold">RESTORE</span> to proceed:
              <input
                type="text"
                value={restoreConfirmText}
                onChange={(e) => setRestoreConfirmText(e.target.value)}
                placeholder="RESTORE"
                className="mt-1 w-full rounded-md border border-slate-300 px-2.5 py-1.5 font-mono text-sm"
              />
            </label>

            <div className="flex justify-end gap-2 pt-2">
              <Button variant="secondary" onClick={() => setRestoreTarget(null)}>
                Cancel
              </Button>
              <Button
                variant="danger"
                disabled={
                  restoring ||
                  restoreConfirmText.trim().toUpperCase() !== "RESTORE" ||
                  (verification !== null && !verification.valid)
                }
                onClick={() => void handleExecuteRestore()}
              >
                {restoring ? "Restoring..." : "Confirm Restore"}
              </Button>
            </div>
          </div>
        )}
      </LocalModal>

      <LocalModal
        open={Boolean(prunePreview)}
        onClose={() => setPrunePreview(null)}
        title="Retention Policy Prune Preview"
      >
        {prunePreview && (
          <div className="space-y-3 text-sm">
            <p className="text-xs text-slate-600">
              Retention limit: keep newest <strong>{prunePreview.retentionCount}</strong> verified
              backups (currently {prunePreview.verifiedCount} verified). At least one verified
              backup is always protected.
            </p>
            {prunePreview.candidates.length === 0 ? (
              <div className="rounded-md bg-slate-50 p-3 text-xs text-slate-600">
                No old backups qualify for pruning.
              </div>
            ) : (
              <ul className="max-h-48 space-y-1 overflow-y-auto rounded-md border border-slate-200 p-2 text-xs">
                {prunePreview.candidates.map((c) => (
                  <li key={c.id} className="flex justify-between">
                    <span className="font-mono">{c.fileName}</span>
                    <span className="text-slate-500">{formatDateTime(c.createdAt)}</span>
                  </li>
                ))}
              </ul>
            )}
            <div className="flex justify-end gap-2">
              <Button variant="secondary" onClick={() => setPrunePreview(null)}>
                Cancel
              </Button>
              {prunePreview.candidates.length > 0 && (
                <Button
                  variant="danger"
                  disabled={pruning}
                  onClick={() => void handleConfirmPrune()}
                >
                  {pruning ? "Pruning..." : `Prune ${prunePreview.candidates.length} Backup(s)`}
                </Button>
              )}
            </div>
          </div>
        )}
      </LocalModal>

      <LocalModal
        open={Boolean(selectedAudit)}
        onClose={() => setSelectedAudit(null)}
        title="Audit Entry Details"
      >
        {selectedAudit && (
          <div className="space-y-2 text-xs">
            <div className="grid grid-cols-2 gap-2 rounded-md bg-slate-50 p-2.5">
              <div>
                <span className="text-slate-500">Audit ID:</span>{" "}
                <span className="font-mono">{selectedAudit.id}</span>
              </div>
              <div>
                <span className="text-slate-500">Timestamp:</span>{" "}
                {formatDateTime(selectedAudit.createdAt)}
              </div>
              <div>
                <span className="text-slate-500">User:</span> {selectedAudit.username} (
                {selectedAudit.roleSnapshot ?? "N/A"})
              </div>
              <div>
                <span className="text-slate-500">Module / Action:</span> {selectedAudit.module} /{" "}
                {selectedAudit.action}
              </div>
              <div>
                <span className="text-slate-500">Record:</span>{" "}
                {selectedAudit.recordType ?? "—"} {selectedAudit.recordId ?? ""}
              </div>
            </div>
            <div>
              <div className="font-medium text-slate-700">Summary</div>
              <div className="mt-1 rounded border border-slate-200 p-2">{selectedAudit.summary}</div>
            </div>
            {selectedAudit.detailsJson && (
              <div>
                <div className="font-medium text-slate-700">Details JSON</div>
                <pre className="mt-1 max-h-40 overflow-auto rounded bg-slate-900 p-2 font-mono text-[11px] text-slate-100">
                  {selectedAudit.detailsJson}
                </pre>
              </div>
            )}
            <div className="rounded border border-slate-200 bg-slate-50 p-2 font-mono text-[11px]">
              <div>prev_hash: {selectedAudit.prevHash ?? "none (legacy)"}</div>
              <div>entry_hash: {selectedAudit.entryHash ?? "none (legacy)"}</div>
            </div>
          </div>
        )}
      </LocalModal>
    </div>
  );
}
