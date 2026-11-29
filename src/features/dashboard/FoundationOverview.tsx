import { useMemo, useState } from "react";
import { RefreshCw, ShieldCheck } from "lucide-react";
import { Badge } from "@/components/ui/Badge";
import { Button } from "@/components/ui/Button";
import { Card, CardHeader } from "@/components/ui/Card";
import { DataTable, type ColumnDef } from "@/components/ui/DataTable";
import { useToast } from "@/components/ui/Toast";
import { authApi } from "@/lib/ipc";
import type { NavSectionId, PharmacyProfile, SessionUser, SystemHealth } from "@/types/core";

interface PermissionRow {
  code: string;
  module: string;
}

export function FoundationOverview({
  section,
  pharmacy,
  session,
  health,
  onHealthUpdated,
}: {
  section: NavSectionId;
  pharmacy: PharmacyProfile | null;
  session: SessionUser;
  health: SystemHealth;
  onHealthUpdated: (next: SystemHealth) => void;
}) {
  const [filterText, setFilterText] = useState("");
  const [checking, setChecking] = useState(false);
  const { notify } = useToast();

  const permRows = useMemo<PermissionRow[]>(() => {
    const q = filterText.trim().toLowerCase();
    return session.permissions
      .map((code) => ({
        code,
        module: code.split(".")[0] ?? "system",
      }))
      .filter(
        (r) =>
          !q ||
          r.code.toLowerCase().includes(q) ||
          r.module.toLowerCase().includes(q)
      );
  }, [session.permissions, filterText]);

  const columns: ColumnDef<PermissionRow>[] = [
    {
      key: "module",
      header: "Module",
      sortValue: (r) => r.module,
      render: (r) => <Badge tone="neutral">{r.module}</Badge>,
    },
    {
      key: "code",
      header: "Granted Permission Key",
      sortValue: (r) => r.code,
      render: (r) => <span className="font-mono text-xs">{r.code}</span>,
    },
    {
      key: "status",
      header: "Enforcement",
      align: "right",
      render: () => <Badge tone="green">Rust Session Guard</Badge>,
    },
  ];

  const handleRunHealthCheck = async () => {
    setChecking(true);
    try {
      const fresh = await authApi.getSystemHealth();
      onHealthUpdated(fresh);
      notify({
        tone: fresh.integrityOk ? "success" : "error",
        title: fresh.integrityOk ? "Database Integrity Verified" : "Database Integrity Issue",
        message: `SQLite PRAGMA integrity_check: ${fresh.integrityMessage}`,
      });
    } finally {
      setChecking(false);
    }
  };

  if (section !== "dashboard") {
    return (
      <Card>
        <CardHeader
          title={`${section.charAt(0).toUpperCase() + section.slice(1)} Module`}
          subtitle="Scheduled in the PharmaDesk phased roadmap (database schema & RBAC already active)"
        />
        <div className="space-y-2 p-4 text-xs text-ink-secondary">
          <p>
            Phase 2 established the local SQLite database schema, Argon2id authentication,
            session lock, RBAC permissions, and compact desktop shell.
          </p>
          <p className="text-2xs text-ink-muted">
            Operational CRUD and workflows for this module will be implemented cleanly in its dedicated development phase (Phases 3–8) with real database queries—no mock or placeholder records are displayed.
          </p>
        </div>
      </Card>
    );
  }

  return (
    <div className="space-y-3">
      <div className="grid grid-cols-1 gap-2.5 sm:grid-cols-2 lg:grid-cols-4">
        <Card className="p-3">
          <div className="text-2xs font-medium text-ink-muted">Pharmacy Installation</div>
          <div className="mt-1 truncate text-sm font-semibold text-ink">
            {pharmacy?.name ?? "Unconfigured"}
          </div>
          <div className="mt-0.5 text-2xs text-ink-secondary">
            {pharmacy?.currencyCode ?? "PKR"} • {pharmacy?.timezone ?? "Asia/Karachi"}
          </div>
        </Card>

        <Card className="p-3">
          <div className="text-2xs font-medium text-ink-muted">SQLite Integrity</div>
          <div className="mt-1 flex items-center gap-1.5 text-sm font-semibold text-ink">
            <ShieldCheck className="h-4 w-4 text-emerald-600" />
            {health.integrityOk ? "Verified OK" : "Check Failed"}
          </div>
          <div className="mt-0.5 text-2xs text-ink-secondary">
            Schema v{health.schemaVersion} • {(health.dbSizeBytes / 1024).toFixed(1)} KB
          </div>
        </Card>

        <Card className="p-3">
          <div className="text-2xs font-medium text-ink-muted">Signed-In Staff</div>
          <div className="mt-1 truncate text-sm font-semibold text-ink">{session.fullName}</div>
          <div className="mt-0.5 text-2xs text-ink-secondary">
            @{session.username} ({session.roles.join(", ")})
          </div>
        </Card>

        <Card className="p-3">
          <div className="text-2xs font-medium text-ink-muted">Inactivity Lock</div>
          <div className="mt-1 text-sm font-semibold text-ink">
            {pharmacy?.inactivityLockMinutes ?? 15} minutes
          </div>
          <div className="mt-0.5 text-2xs text-ink-secondary">
            Argon2id + Rust RBAC Active
          </div>
        </Card>
      </div>

      <Card>
        <CardHeader
          title="Database & Session Diagnostics"
          subtitle={health.dbPath}
          actions={
            <Button
              variant="secondary"
              size="sm"
              onClick={handleRunHealthCheck}
              disabled={checking}
            >
              <RefreshCw className={`h-3 w-3 ${checking ? "animate-spin" : ""}`} />
              Run Integrity Check
            </Button>
          }
        />
        <div className="p-3">
          <DataTable
            rows={permRows}
            columns={columns}
            rowKey={(r) => r.code}
            searchText={filterText}
            onSearchChange={setFilterText}
            searchPlaceholder="Filter active permissions..."
            pageSize={8}
            emptyMessage="No permissions match your filter."
          />
        </div>
      </Card>
    </div>
  );
}
