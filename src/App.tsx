import { useCallback, useEffect, useRef, useState } from "react";
import { DesktopShell } from "@/components/layout/DesktopShell";
import { ToastProvider, useToast } from "@/components/ui/Toast";
import { AccountingPage } from "@/features/accounting/AccountingPage";
import { BackupAuditPage } from "@/features/backup/BackupAuditPage";
import { LockOverlay } from "@/features/auth/LockOverlay";
import { LoginScreen } from "@/features/auth/LoginScreen";
import { SetupWizard } from "@/features/auth/SetupWizard";
import { CustomersPage } from "@/features/customers/CustomersPage";
import { DashboardPage } from "@/features/dashboard/DashboardPage";
import { EmployeesPage } from "@/features/employees/EmployeesPage";
import { FoundationOverview } from "@/features/dashboard/FoundationOverview";
import { ExpiryAlertModal } from "@/features/expiry/ExpiryAlertModal";
import { ExpiryPage } from "@/features/expiry/ExpiryPage";
import { InventoryPage } from "@/features/inventory/InventoryPage";
import { MedicinesPage } from "@/features/medicines/MedicinesPage";
import { PosPage } from "@/features/pos/PosPage";
import { PrescriptionsPage } from "@/features/prescriptions/PrescriptionsPage";
import { PurchasesPage } from "@/features/purchases/PurchasesPage";
import { ReportsPage } from "@/features/reports/ReportsPage";
import { SettingsPage } from "@/features/settings/SettingsPage";
import { SuppliersPage } from "@/features/suppliers/SuppliersPage";
import { authApi, inventoryApi, IpcError } from "@/lib/ipc";
import type { BootstrapState, NavSectionId, SessionUser, SystemHealth } from "@/types/core";
import type { Batch } from "@/types/inventory";

function PharmaDeskRoot() {
  const [bootstrap, setBootstrap] = useState<BootstrapState | null>(null);
  const [loadError, setLoadError] = useState<string | null>(null);
  const [activeSection, setActiveSection] = useState<NavSectionId>("dashboard");
  const [medicineQuickSearch, setMedicineQuickSearch] = useState("");
  const [posPresetRxId, setPosPresetRxId] = useState<string | null>(null);
  const [expiryAlertBatches, setExpiryAlertBatches] = useState<Batch[]>([]);
  const [expiryPopupOpen, setExpiryPopupOpen] = useState(false);
  const notifiedLoginAtRef = useRef<string | null>(null);
  const { notify } = useToast();

  useEffect(() => {
    let cancelled = false;
    void (async () => {
      try {
        const state = await authApi.getBootstrapState();
        if (!cancelled) {
          setBootstrap(state);
        }
        // Silent background auto-update check (only runs when online in Tauri desktop)
        try {
          const { check } = await import("@tauri-apps/plugin-updater");
          const update = await check();
          if (update && !cancelled) {
            notify({
              tone: "info",
              title: `Updating PharmaDesk to v${update.version}`,
              message: "Downloading update in background...",
            });
            await update.downloadAndInstall();
            notify({
              tone: "success",
              title: `PharmaDesk v${update.version} Ready`,
              message: "Update installed automatically. Restart PharmaDesk to apply.",
            });
          }
        } catch {
          // Offline or dev mode — ignore silently
        }
      } catch (err) {
        if (!cancelled) {
          setLoadError(
            err instanceof IpcError
              ? err.message
              : "Unable to initialize local database. Launch inside PharmaDesk desktop runtime."
          );
        }
      }
    })();
    return () => {
      cancelled = true;
    };
  }, []);

  const handleLock = useCallback(async () => {
    try {
      const locked = await authApi.lockSession();
      setBootstrap((prev) => (prev ? { ...prev, session: locked } : prev));
    } catch {
      // ignore if already unauthenticated
    }
  }, []);

  const sessionLoggedInAt = bootstrap?.session?.loggedInAt ?? null;
  const sessionIsLocked = bootstrap?.session?.isLocked ?? true;

  // Auto-detect medicines expiring within 3 months (90 days) on login and section changes
  useEffect(() => {
    if (!sessionLoggedInAt || sessionIsLocked) return;
    let cancelled = false;
    void inventoryApi
      .listBatches({ warningDays: 90 })
      .then((list) => {
        if (cancelled) return;
        const expiring = list.filter(
          (b) =>
            b.quantityOnHand > 0 &&
            (b.expiryState === "NEAR_EXPIRY" || b.expiryState === "EXPIRED")
        );
        setExpiryAlertBatches(expiring);
        if (expiring.length > 0 && notifiedLoginAtRef.current !== sessionLoggedInAt) {
          notifiedLoginAtRef.current = sessionLoggedInAt;
          setExpiryPopupOpen(true);
          notify({
            tone: "info",
            title: "3-Month Expiry Alert",
            message: `${expiring.length} medicine batch(es) are expired or expiring within 3 months.`,
          });
        }
      })
      .catch(() => {
        // user role may not have inventory.view permission
      });
    return () => {
      cancelled = true;
    };
  }, [activeSection, notify, sessionIsLocked, sessionLoggedInAt]);

  // Configurable inactivity auto-lock
  useEffect(() => {
    const session = bootstrap?.session;
    const minutes = bootstrap?.pharmacy?.inactivityLockMinutes ?? 15;
    if (!session || session.isLocked || minutes <= 0) return;

    let timerId = window.setTimeout(() => void handleLock(), minutes * 60_000);
    const reset = () => {
      window.clearTimeout(timerId);
      timerId = window.setTimeout(() => void handleLock(), minutes * 60_000);
    };

    const events: (keyof WindowEventMap)[] = ["mousemove", "keydown", "mousedown"];
    events.forEach((ev) => window.addEventListener(ev, reset, { passive: true }));
    return () => {
      window.clearTimeout(timerId);
      events.forEach((ev) => window.removeEventListener(ev, reset));
    };
  }, [bootstrap?.session, bootstrap?.pharmacy?.inactivityLockMinutes, handleLock]);

  const handleLogout = useCallback(async () => {
    await authApi.logout();
    setBootstrap((prev) => (prev ? { ...prev, session: null } : prev));
    setActiveSection("dashboard");
  }, []);

  if (loadError) {
    return (
      <div className="flex min-h-screen items-center justify-center bg-surface-muted p-4">
        <div className="max-w-md rounded-md border border-red-200 bg-white p-5 shadow-sm">
          <h1 className="text-sm font-semibold text-red-700">Startup Error</h1>
          <p className="mt-1 text-xs text-ink-secondary">{loadError}</p>
        </div>
      </div>
    );
  }

  if (!bootstrap) {
    return (
      <div className="flex min-h-screen items-center justify-center bg-surface-muted text-xs text-ink-muted">
        Starting PharmaDesk local database...
      </div>
    );
  }

  if (bootstrap.needsSetup) {
    return (
      <SetupWizard
        onInitialized={(next) => {
          setBootstrap(next);
          notify({
            tone: "success",
            title: "Pharmacy Initialized",
            message: `${next.pharmacy?.name ?? "PharmaDesk"} is ready for offline operation.`,
          });
        }}
      />
    );
  }

  if (!bootstrap.session) {
    return (
      <LoginScreen
        pharmacy={bootstrap.pharmacy}
        onLoggedIn={(session: SessionUser) => {
          setBootstrap((prev) => (prev ? { ...prev, session } : prev));
          notify({
            tone: "info",
            title: `Signed in as ${session.fullName}`,
            message: `Role: ${session.roles.join(", ")}`,
          });
        }}
      />
    );
  }

  return (
    <>
      <DesktopShell
        activeSection={activeSection}
        onSelectSection={setActiveSection}
        onQuickSearchSubmit={setMedicineQuickSearch}
        pharmacy={bootstrap.pharmacy}
        session={bootstrap.session}
        health={bootstrap.health}
        onLock={handleLock}
        onLogout={handleLogout}
        expiryAlertBatches={expiryAlertBatches}
        onOpenExpiry={() => setActiveSection("expiry")}
        onOpenExpiryPopup={() => setExpiryPopupOpen(true)}
      >
        {activeSection === "dashboard" ? (
          <DashboardPage
            pharmacy={bootstrap.pharmacy}
            health={bootstrap.health}
            onNavigate={setActiveSection}
          />
        ) : activeSection === "pos" ? (
          <PosPage
            pharmacy={bootstrap.pharmacy}
            session={bootstrap.session}
            initialPrescriptionId={posPresetRxId}
            onClearInitialPrescription={() => setPosPresetRxId(null)}
          />
        ) : activeSection === "customers" ? (
          <CustomersPage
            pharmacy={bootstrap.pharmacy}
            session={bootstrap.session}
          />
        ) : activeSection === "prescriptions" ? (
          <PrescriptionsPage
            session={bootstrap.session}
            onSendToPos={(rxId) => {
              setPosPresetRxId(rxId);
              setActiveSection("pos");
            }}
          />
        ) : activeSection === "accounting" ? (
          <AccountingPage
            pharmacy={bootstrap.pharmacy}
            session={bootstrap.session}
          />
        ) : activeSection === "medicines" ? (
          <MedicinesPage
            key={medicineQuickSearch || "default"}
            pharmacy={bootstrap.pharmacy}
            session={bootstrap.session}
            initialSearch={medicineQuickSearch}
          />
        ) : activeSection === "inventory" ? (
          <InventoryPage
            pharmacy={bootstrap.pharmacy}
            session={bootstrap.session}
          />
        ) : activeSection === "suppliers" ? (
          <SuppliersPage
            pharmacy={bootstrap.pharmacy}
            session={bootstrap.session}
          />
        ) : activeSection === "purchases" ? (
          <PurchasesPage
            pharmacy={bootstrap.pharmacy}
            session={bootstrap.session}
          />
        ) : activeSection === "expiry" ? (
          <ExpiryPage
            pharmacy={bootstrap.pharmacy}
            session={bootstrap.session}
          />
        ) : activeSection === "reports" ? (
          <ReportsPage
            pharmacy={bootstrap.pharmacy}
            session={bootstrap.session}
          />
        ) : activeSection === "settings" ? (
          <SettingsPage
            session={bootstrap.session}
            onSettingsUpdated={(next) =>
              setBootstrap((prev) =>
                prev
                  ? {
                      ...prev,
                      pharmacy: {
                        id: next.pharmacyId,
                        name: next.pharmacyName,
                        ownerName: next.ownerName,
                        phone: next.phone,
                        address: next.address,
                        licenseNo: next.licenseNo,
                        currencyCode: next.currencyCode,
                        currencySymbol: next.currencySymbol,
                        timezone: next.timezone,
                        inactivityLockMinutes: next.inactivityLockMinutes,
                      },
                    }
                  : prev
              )
            }
          />
        ) : activeSection === "employees" ? (
          <EmployeesPage session={bootstrap.session} />
        ) : activeSection === "backup_audit" ? (
          <BackupAuditPage
            session={bootstrap.session}
            onDatabaseRestored={() => {
              void authApi
                .getBootstrapState()
                .then(setBootstrap)
                .catch(() => undefined);
            }}
          />
        ) : (
          <FoundationOverview
            section={activeSection}
            pharmacy={bootstrap.pharmacy}
            session={bootstrap.session}
            health={bootstrap.health}
            onHealthUpdated={(health: SystemHealth) =>
              setBootstrap((prev) => (prev ? { ...prev, health } : prev))
            }
          />
        )}
      </DesktopShell>

      <ExpiryAlertModal
        open={expiryPopupOpen && expiryAlertBatches.length > 0}
        batches={expiryAlertBatches}
        onClose={() => setExpiryPopupOpen(false)}
        onViewExpiryTab={() => {
          setExpiryPopupOpen(false);
          setActiveSection("expiry");
        }}
      />

      {bootstrap.session.isLocked && (
        <LockOverlay
          session={bootstrap.session}
          onUnlocked={(session) => {
            setBootstrap((prev) => (prev ? { ...prev, session } : prev));
            notify({ tone: "info", title: "Session Unlocked" });
          }}
          onLoggedOut={() => {
            setBootstrap((prev) => (prev ? { ...prev, session: null } : prev));
          }}
        />
      )}
    </>
  );
}

export function App() {
  return (
    <ToastProvider>
      <PharmaDeskRoot />
    </ToastProvider>
  );
}
export default App;
