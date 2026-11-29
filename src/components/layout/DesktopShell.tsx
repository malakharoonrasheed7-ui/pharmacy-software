import { useEffect, useState, type ReactNode } from "react";
import {
  AlertTriangle,
  BarChart3,
  Bell,
  BookOpen,
  Boxes,
  Calculator,
  ChevronDown,
  ChevronLeft,
  ChevronRight,
  ClipboardList,
  Database,
  FileText,
  LayoutDashboard,
  Lock,
  LogOut,
  Pill,
  Search,
  Settings,
  ShoppingCart,
  Truck,
  UserCheck,
  Users,
} from "lucide-react";
import { Badge } from "@/components/ui/Badge";
import { cn } from "@/lib/cn";
import { formatClockTime } from "@/lib/format";
import type { NavSectionId, PharmacyProfile, SessionUser, SystemHealth } from "@/types/core";
import type { Batch } from "@/types/inventory";

interface NavItem {
  id: NavSectionId;
  label: string;
  permission: string;
  altPermission?: string;
  icon: typeof LayoutDashboard;
}

export const NAV_ITEMS: NavItem[] = [
  { id: "dashboard", label: "Dashboard", permission: "dashboard.view", icon: LayoutDashboard },
  { id: "pos", label: "POS", permission: "pos.sale.create", icon: ShoppingCart },
  { id: "medicines", label: "Medicines", permission: "medicine.view", icon: Pill },
  { id: "inventory", label: "Inventory", permission: "inventory.view", icon: Boxes },
  { id: "purchases", label: "Purchases", permission: "purchase.view", icon: ClipboardList },
  {
    id: "customers",
    label: "Customers",
    permission: "customer.view",
    altPermission: "customer.manage",
    icon: Users,
  },
  {
    id: "suppliers",
    label: "Suppliers",
    permission: "supplier.view",
    altPermission: "purchase.view",
    icon: Truck,
  },
  { id: "expiry", label: "Expiry Management", permission: "inventory.view", icon: AlertTriangle },
  {
    id: "accounting",
    label: "Accounting",
    permission: "accounting.view",
    altPermission: "accounting.reports.view",
    icon: Calculator,
  },
  {
    id: "prescriptions",
    label: "Prescriptions",
    permission: "prescription.view",
    altPermission: "prescription.manage",
    icon: FileText,
  },
  { id: "employees", label: "Employees", permission: "users.manage", icon: UserCheck },
  {
    id: "reports",
    label: "Reports",
    permission: "reports.view",
    altPermission: "reports.sales.view",
    icon: BarChart3,
  },
  {
    id: "settings",
    label: "Settings",
    permission: "settings.view",
    altPermission: "settings.manage",
    icon: Settings,
  },
  {
    id: "backup_audit",
    label: "Backup & Audit",
    permission: "backup.view",
    altPermission: "audit.view",
    icon: Database,
  },
];

export function DesktopShell({
  activeSection,
  onSelectSection,
  onQuickSearchSubmit,
  pharmacy,
  session,
  health,
  onLock,
  onLogout,
  expiryAlertBatches = [],
  onOpenExpiry,
  onOpenExpiryPopup,
  children,
}: {
  activeSection: NavSectionId;
  onSelectSection: (section: NavSectionId) => void;
  onQuickSearchSubmit?: (query: string) => void;
  pharmacy: PharmacyProfile | null;
  session: SessionUser;
  health: SystemHealth;
  onLock: () => void;
  onLogout: () => void;
  expiryAlertBatches?: Batch[];
  onOpenExpiry?: () => void;
  onOpenExpiryPopup?: () => void;
  children: ReactNode;
}) {
  const [collapsed, setCollapsed] = useState(false);
  const [quickSearch, setQuickSearch] = useState("");
  const [now, setNow] = useState(() => new Date());
  const [showAlerts, setShowAlerts] = useState(false);
  const [showUserMenu, setShowUserMenu] = useState(false);

  useEffect(() => {
    const timer = window.setInterval(() => setNow(new Date()), 1000);
    return () => window.clearInterval(timer);
  }, []);

  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "b") {
        e.preventDefault();
        setCollapsed((c) => !c);
      }
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "l") {
        e.preventDefault();
        onLock();
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [onLock]);

  const permissionSet = new Set(session.permissions);
  const visibleNav = NAV_ITEMS.filter(
    (item) =>
      permissionSet.has(item.permission) ||
      (item.altPermission ? permissionSet.has(item.altPermission) : false)
  );
  const activeItem = NAV_ITEMS.find((i) => i.id === activeSection) ?? NAV_ITEMS[0];
  const tz = pharmacy?.timezone ?? "Asia/Karachi";

  return (
    <div className="flex h-screen flex-col overflow-hidden bg-surface-muted text-ink">
      <div className="flex min-h-0 flex-1 overflow-hidden">
        {/* Compact Collapsible Sidebar */}
        <aside
          className={cn(
            "flex shrink-0 flex-col border-r border-border bg-white transition-[width] duration-150",
            collapsed ? "w-13" : "w-52"
          )}
        >
          <div className="flex h-10 items-center justify-between border-b border-border px-2.5">
            {!collapsed && (
              <div className="min-w-0">
                <div className="truncate text-xs font-semibold text-ink">PharmaDesk</div>
                <div className="truncate text-2xs text-ink-muted">
                  {pharmacy?.name ?? "Local Pharmacy"}
                </div>
              </div>
            )}
            <button
              type="button"
              onClick={() => setCollapsed((c) => !c)}
              className="rounded p-1 text-ink-muted hover:bg-surface-subtle hover:text-ink"
              title={collapsed ? "Expand sidebar (Ctrl+B)" : "Collapse sidebar (Ctrl+B)"}
              aria-label="Toggle sidebar"
            >
              {collapsed ? (
                <ChevronRight className="h-3.5 w-3.5" />
              ) : (
                <ChevronLeft className="h-3.5 w-3.5" />
              )}
            </button>
          </div>

          <nav className="flex-1 space-y-0.5 overflow-y-auto p-1.5" aria-label="Primary navigation">
            {visibleNav.map((item) => {
              const Icon = item.icon;
              const isActive = item.id === activeSection;
              return (
                <button
                  key={item.id}
                  type="button"
                  onClick={() => onSelectSection(item.id)}
                  title={collapsed ? item.label : undefined}
                  className={cn(
                    "flex w-full items-center gap-2 rounded px-2 py-1.5 text-left text-xs font-medium transition-colors",
                    isActive
                      ? "bg-accent-soft text-accent"
                      : "text-ink-secondary hover:bg-surface-subtle hover:text-ink"
                  )}
                >
                  <Icon className="h-3.5 w-3.5 shrink-0" />
                  {!collapsed && <span className="truncate">{item.label}</span>}
                </button>
              );
            })}
          </nav>

          {!collapsed && (
            <div className="border-t border-border p-2 text-2xs text-ink-muted">
              <div className="flex items-center justify-between">
                <span>Role</span>
                <Badge tone="blue">{session.roles[0] ?? "USER"}</Badge>
              </div>
            </div>
          )}
        </aside>

        {/* Main Workspace */}
        <div className="flex min-w-0 flex-1 flex-col overflow-hidden">
          {/* Small Informative Top Header */}
          <header className="flex h-10 shrink-0 items-center justify-between gap-3 border-b border-border bg-white px-3.5">
            <div className="flex min-w-0 items-center gap-2">
              <h1 className="truncate text-sm font-semibold text-ink">
                {activeItem?.label ?? "Dashboard"}
              </h1>
              <Badge tone="neutral">{pharmacy?.currencyCode ?? "PKR"}</Badge>
            </div>

            <div className="flex items-center gap-2">
              <div className="relative hidden sm:block">
                <Search className="pointer-events-none absolute left-2 top-1.5 h-3.5 w-3.5 text-ink-muted" />
                <input
                  type="text"
                  value={quickSearch}
                  onChange={(e) => setQuickSearch(e.target.value)}
                  onKeyDown={(e) => {
                    if (e.key === "Enter" && quickSearch.trim()) {
                      onQuickSearchSubmit?.(quickSearch.trim());
                      onSelectSection("medicines");
                    }
                  }}
                  placeholder="Quick search medicine / barcode..."
                  className="h-7 w-52 rounded border border-border bg-surface-muted pl-7 pr-2 text-xs text-ink placeholder:text-ink-muted focus:border-accent focus:bg-white focus:outline-none lg:w-64"
                />
              </div>

              <span className="hidden font-mono text-2xs text-ink-secondary md:inline">
                {formatClockTime(now, tz)}
              </span>

              <div className="relative">
                <button
                  type="button"
                  onClick={() => setShowAlerts((v) => !v)}
                  className="relative rounded border border-border bg-white p-1.5 text-ink-secondary hover:bg-surface-subtle hover:text-ink"
                  title="System & Expiry Notifications"
                  aria-label="Notifications"
                >
                  <Bell className="h-3.5 w-3.5" />
                  {expiryAlertBatches.length > 0 && (
                    <span className="absolute -right-1.5 -top-1.5 flex h-4 min-w-4 items-center justify-center rounded-full bg-red-600 px-1 text-[10px] font-bold text-white">
                      {expiryAlertBatches.length}
                    </span>
                  )}
                </button>
                {showAlerts && (
                  <div className="absolute right-0 top-9 z-40 w-80 rounded-md border border-border bg-white p-3 shadow-md">
                    <div className="mb-2 flex items-center justify-between border-b border-border pb-1.5">
                      <span className="text-xs font-semibold text-ink">
                        Notifications ({expiryAlertBatches.length})
                      </span>
                      <Badge tone={health.integrityOk ? "green" : "red"}>
                        {health.integrityOk ? "DB Healthy" : "DB Warning"}
                      </Badge>
                    </div>
                    {expiryAlertBatches.length === 0 ? (
                      <p className="text-2xs text-ink-muted">
                        No medicines expiring within 3 months. Alerts appear automatically when batches approach expiry.
                      </p>
                    ) : (
                      <div className="space-y-2">
                        <div className="rounded border border-amber-200 bg-amber-50 px-2 py-1.5 text-2xs font-medium text-amber-900">
                          {expiryAlertBatches.length} medicine batch(es) expired or expiring within 3 months:
                        </div>
                        <ul className="max-h-44 space-y-1 overflow-y-auto text-2xs">
                          {expiryAlertBatches.slice(0, 6).map((b) => (
                            <li
                              key={b.id}
                              className="flex items-center justify-between rounded bg-surface-muted px-2 py-1"
                            >
                              <div className="min-w-0 pr-2">
                                <div className="truncate font-medium text-ink">
                                  {b.medicineName}
                                </div>
                                <div className="font-mono text-[10px] text-ink-muted">
                                  Batch {b.batchNumber} · Qty {b.quantityOnHand}
                                </div>
                              </div>
                              <Badge
                                tone={
                                  b.expiryState === "EXPIRED" || b.daysToExpiry <= 30
                                    ? "red"
                                    : "amber"
                                }
                              >
                                {b.expiryState === "EXPIRED" ? "EXPIRED" : `${b.daysToExpiry}d`}
                              </Badge>
                            </li>
                          ))}
                        </ul>
                        <div className="flex items-center justify-between gap-2 pt-1">
                          {onOpenExpiryPopup && (
                            <button
                              type="button"
                              onClick={() => {
                                setShowAlerts(false);
                                onOpenExpiryPopup();
                              }}
                              className="text-2xs font-medium text-ink-secondary hover:text-ink"
                            >
                              Open Alert Popup
                            </button>
                          )}
                          {onOpenExpiry && (
                            <button
                              type="button"
                              onClick={() => {
                                setShowAlerts(false);
                                onOpenExpiry();
                              }}
                              className="ml-auto text-2xs font-semibold text-accent hover:underline"
                            >
                              View All in Expiry Tab →
                            </button>
                          )}
                        </div>
                      </div>
                    )}
                  </div>
                )}
              </div>

              <button
                type="button"
                onClick={onLock}
                className="inline-flex items-center gap-1 rounded border border-border bg-white px-2 py-1 text-xs text-ink-secondary hover:bg-surface-subtle hover:text-ink"
                title="Lock Session (Ctrl+L)"
              >
                <Lock className="h-3 w-3" />
                <span className="hidden lg:inline">Lock</span>
              </button>

              <div className="relative border-l border-border pl-2">
                <button
                  type="button"
                  onClick={() => {
                    setShowUserMenu((v) => !v);
                    setShowAlerts(false);
                  }}
                  className="flex items-center gap-1.5 rounded border border-transparent px-1.5 py-0.5 text-left hover:border-border hover:bg-surface-subtle"
                  aria-label="Current user menu"
                >
                  <div className="hidden text-right leading-tight sm:block">
                    <div className="text-xs font-medium text-ink">{session.fullName}</div>
                    <div className="text-2xs text-ink-muted">@{session.username}</div>
                  </div>
                  <ChevronDown className="h-3.5 w-3.5 text-ink-muted" />
                </button>
                {showUserMenu && (
                  <div className="absolute right-0 top-9 z-40 w-52 rounded-md border border-border bg-white p-1.5 shadow-md">
                    <div className="border-b border-border px-2 py-1.5">
                      <div className="truncate text-xs font-semibold text-ink">{session.fullName}</div>
                      <div className="truncate text-2xs text-ink-muted">
                        @{session.username} • {session.roles.join(", ")}
                      </div>
                    </div>
                    <button
                      type="button"
                      onClick={() => {
                        setShowUserMenu(false);
                        onLock();
                      }}
                      className="mt-1 flex w-full items-center gap-2 rounded px-2 py-1.5 text-left text-xs text-ink-secondary hover:bg-surface-subtle hover:text-ink"
                    >
                      <Lock className="h-3.5 w-3.5" />
                      Lock Session (Ctrl+L)
                    </button>
                    <button
                      type="button"
                      onClick={() => {
                        setShowUserMenu(false);
                        onLogout();
                      }}
                      className="flex w-full items-center gap-2 rounded px-2 py-1.5 text-left text-xs text-red-700 hover:bg-red-50"
                    >
                      <LogOut className="h-3.5 w-3.5" />
                      Sign Out
                    </button>
                  </div>
                )}
              </div>
            </div>
          </header>

          {/* Compact Scrollable Content Area */}
          <main className="min-h-0 flex-1 overflow-y-auto p-3.5">{children}</main>
        </div>
      </div>

      {/* Compact Status Bar */}
      <footer className="flex h-6 shrink-0 items-center justify-between border-t border-border bg-white px-3 text-2xs text-ink-muted">
        <div className="flex items-center gap-3">
          <span className="inline-flex items-center gap-1 font-medium text-emerald-700">
            <span className="h-1.5 w-1.5 rounded-full bg-emerald-600" />
            Offline Ready
          </span>
          <span className="inline-flex items-center gap-1">
            <Database className="h-3 w-3" />
            SQLite Schema v{health.schemaVersion} • Integrity: {health.integrityMessage}
          </span>
        </div>
        <div className="flex items-center gap-3">
          <span className="inline-flex items-center gap-1">
            <BookOpen className="h-3 w-3" />
            Shortcuts: Ctrl+B Sidebar • Ctrl+L Lock
          </span>
        </div>
      </footer>
    </div>
  );
}
