export interface AuditLogEntry {
  id: string;
  userId: string | null;
  username: string;
  branchId: string | null;
  roleSnapshot: string | null;
  action: string;
  module: string;
  recordType: string | null;
  recordId: string | null;
  summary: string;
  detailsJson: string | null;
  prevHash: string | null;
  entryHash: string | null;
  createdAt: string;
}

export interface AuditLogPage {
  items: AuditLogEntry[];
  total: number;
}

export interface AuditChainVerification {
  valid: boolean;
  checkedCount: number;
  legacyUnchainedCount: number;
  brokenAuditId: string | null;
  latestHash: string | null;
  limitationNote: string;
}

export interface AuditExportResult {
  filePath: string;
  fileName: string;
  rowCount: number;
  bytes: number[];
}

export interface BackupRecord {
  id: string;
  fileName: string;
  filePath: string;
  manifestPath: string | null;
  sizeBytes: number;
  sha256Checksum: string;
  triggerType: string;
  triggerLabel: string;
  integrityStatus: string;
  appVersion: string | null;
  schemaVersion: number | null;
  pharmacyId: string | null;
  pharmacyName: string | null;
  createdByUsername: string | null;
  createdAt: string;
  fileExists: boolean;
}

export interface BackupOverview {
  backupDirectory: string;
  retentionCount: number;
  autoOnClose: boolean;
  totalCount: number;
  verifiedCount: number;
  lastBackup: BackupRecord | null;
  history: BackupRecord[];
}

export interface BackupVerification {
  valid: boolean;
  fileName: string;
  checksumSha256: string;
  checksumMatchesManifest: boolean;
  integrityOk: boolean;
  foreignKeysOk: boolean;
  schemaCompatible: boolean;
  pharmacyMatches: boolean;
  schemaVersion: number;
  pharmacyId: string | null;
  pharmacyName: string | null;
  createdAt: string | null;
  sizeBytes: number;
  errorMessage: string | null;
}

export interface RestoreResult {
  restored: boolean;
  preRestoreBackupFile: string;
  restoredSchemaVersion: number;
  integrityOk: boolean;
  foreignKeysOk: boolean;
  message: string;
}

export interface RetentionPrunePreview {
  retentionCount: number;
  verifiedCount: number;
  candidates: BackupRecord[];
}
