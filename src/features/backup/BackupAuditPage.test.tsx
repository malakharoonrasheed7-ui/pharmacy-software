import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { ToastProvider } from "@/components/ui/Toast";
import { BackupAuditPage } from "@/features/backup/BackupAuditPage";
import { auditApi, backupApi } from "@/lib/ipc";
import type { SessionUser } from "@/types/core";
import type {
  AuditChainVerification,
  AuditExportResult,
  AuditLogPage,
  BackupOverview,
  BackupRecord,
  BackupVerification,
  RestoreResult,
  RetentionPrunePreview,
} from "@/types/phase8";

vi.mock("@/lib/ipc", () => ({
  IpcError: class IpcError extends Error {
    code: string;
    constructor(code: string, message: string) {
      super(message);
      this.code = code;
    }
  },
  backupApi: {
    getOverview: vi.fn(),
    create: vi.fn(),
    verifyFile: vi.fn(),
    restore: vi.fn(),
    previewPrune: vi.fn(),
    prune: vi.fn(),
    deleteBackup: vi.fn(),
  },
  auditApi: {
    list: vi.fn(),
    verifyChain: vi.fn(),
    exportCsv: vi.fn(),
  },
}));

const ownerSession: SessionUser = {
  userId: "u1",
  username: "owner",
  fullName: "Dr. Tariq",
  branchId: "b1",
  roles: ["owner"],
  permissions: [
    "backup.view",
    "backup.create",
    "backup.restore",
    "backup.delete",
    "audit.view",
    "audit.integrity.verify",
    "audit.export",
  ],
  isLocked: false,
  loggedInAt: "2026-11-29T09:00:00Z",
};

const sampleBackup: BackupRecord = {
  id: "bk-1",
  fileName: "pharmadesk_backup_2026-11-29.db",
  filePath: "/data/backups/pharmadesk_backup_2026-11-29.db",
  manifestPath: "/data/backups/pharmadesk_backup_2026-11-29.db.sha256.json",
  sizeBytes: 131072,
  sha256Checksum: "abcdef1234567890abcdef1234567890",
  triggerType: "MANUAL",
  triggerLabel: "MANUAL",
  integrityStatus: "VERIFIED",
  appVersion: "0.1.0",
  schemaVersion: 7,
  pharmacyId: "ph-1",
  pharmacyName: "Al-Shifa Pharmacy",
  createdByUsername: "owner",
  createdAt: "2026-11-29T10:00:00Z",
  fileExists: true,
};

const sampleOverview: BackupOverview = {
  backupDirectory: "/data/backups",
  retentionCount: 14,
  autoOnClose: true,
  totalCount: 1,
  verifiedCount: 1,
  lastBackup: sampleBackup,
  history: [sampleBackup],
};

const sampleVerification: BackupVerification = {
  valid: true,
  fileName: sampleBackup.fileName,
  checksumSha256: sampleBackup.sha256Checksum,
  checksumMatchesManifest: true,
  integrityOk: true,
  foreignKeysOk: true,
  schemaCompatible: true,
  pharmacyMatches: true,
  schemaVersion: 7,
  pharmacyId: "ph-1",
  pharmacyName: "Al-Shifa Pharmacy",
  createdAt: "2026-11-29T10:00:00Z",
  sizeBytes: 131072,
  errorMessage: null,
};

const sampleAuditPage: AuditLogPage = {
  total: 1,
  items: [
    {
      id: "aud-1",
      userId: "u1",
      username: "owner",
      branchId: "b1",
      roleSnapshot: "owner",
      action: "BACKUP_CREATED",
      module: "BACKUP",
      recordType: "backup",
      recordId: "bk-1",
      summary: "Created manual backup",
      detailsJson: '{"fileName":"pharmadesk_backup_2026-11-29.db"}',
      prevHash: "GENESIS",
      entryHash: "deadbeef1234567890",
      createdAt: "2026-11-29T10:00:00Z",
    },
  ],
};

describe("BackupAuditPage", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    vi.mocked(backupApi.getOverview).mockResolvedValue(sampleOverview);
    vi.mocked(backupApi.create).mockResolvedValue(sampleBackup);
    vi.mocked(backupApi.verifyFile).mockResolvedValue(sampleVerification);
    vi.mocked(backupApi.restore).mockResolvedValue({
      restored: true,
      preRestoreBackupFile: "pre_restore.db",
      restoredSchemaVersion: 7,
      integrityOk: true,
      foreignKeysOk: true,
      message: "Database restored successfully.",
    } satisfies RestoreResult);
    vi.mocked(backupApi.previewPrune).mockResolvedValue({
      retentionCount: 14,
      verifiedCount: 1,
      candidates: [],
    } satisfies RetentionPrunePreview);
    vi.mocked(auditApi.list).mockResolvedValue(sampleAuditPage);
    vi.mocked(auditApi.verifyChain).mockResolvedValue({
      valid: true,
      checkedCount: 1,
      legacyUnchainedCount: 0,
      brokenAuditId: null,
      latestHash: "deadbeef1234567890",
      limitationNote: "Hash chain verified locally.",
    } satisfies AuditChainVerification);
    vi.mocked(auditApi.exportCsv).mockResolvedValue({
      filePath: "/data/exports/audit.csv",
      fileName: "audit.csv",
      rowCount: 1,
      bytes: [97, 98, 99],
    } satisfies AuditExportResult);

    URL.createObjectURL = vi.fn(() => "blob:test");
    URL.revokeObjectURL = vi.fn();
  });

  it("renders backup overview, creates a manual backup, and verifies/restores with confirmation", async () => {
    const onRestored = vi.fn();
    render(
      <ToastProvider>
        <BackupAuditPage session={ownerSession} onDatabaseRestored={onRestored} />
      </ToastProvider>,
    );

    await waitFor(() => {
      expect(screen.getByText("pharmadesk_backup_2026-11-29.db")).toBeTruthy();
    });

    fireEvent.click(screen.getByRole("button", { name: /Backup to Default Folder/i }));
    await waitFor(() => {
      expect(backupApi.create).toHaveBeenCalledTimes(1);
    });

    fireEvent.click(screen.getByRole("button", { name: /^Verify$/i }));
    await waitFor(() => {
      expect(screen.getByText(/Backup Passed All Integrity Checks/i)).toBeTruthy();
    });

    fireEvent.click(screen.getByRole("button", { name: /^Restore$/i }));
    await waitFor(() => {
      expect(screen.getByText(/Confirm Database Restore/i)).toBeTruthy();
    });

    fireEvent.change(screen.getByPlaceholderText("RESTORE"), {
      target: { value: "RESTORE" },
    });
    fireEvent.click(screen.getByRole("button", { name: /Confirm Restore/i }));

    await waitFor(() => {
      expect(backupApi.restore).toHaveBeenCalledWith({
        backupPath: sampleBackup.filePath,
        manifestPath: sampleBackup.manifestPath,
        confirm: true,
      });
      expect(onRestored).toHaveBeenCalled();
    });
  });

  it("switches to immutable audit tab, verifies hash chain, opens detail modal, and exports CSV", async () => {
    render(
      <ToastProvider>
        <BackupAuditPage session={ownerSession} />
      </ToastProvider>,
    );

    fireEvent.click(screen.getByRole("button", { name: /Immutable Audit Log/i }));

    await waitFor(() => {
      expect(screen.getByText("BACKUP_CREATED")).toBeTruthy();
    });

    fireEvent.click(screen.getByRole("button", { name: /Verify Hash Chain/i }));
    await waitFor(() => {
      expect(screen.getByText(/Hash Chain Intact: 1 chained entries verified/i)).toBeTruthy();
    });

    fireEvent.click(screen.getByText("Created manual backup"));
    await waitFor(() => {
      expect(screen.getByText("Audit Entry Details")).toBeTruthy();
    });

    fireEvent.click(screen.getByRole("button", { name: /Export CSV/i }));
    await waitFor(() => {
      expect(auditApi.exportCsv).toHaveBeenCalledTimes(1);
    });
  });
});
