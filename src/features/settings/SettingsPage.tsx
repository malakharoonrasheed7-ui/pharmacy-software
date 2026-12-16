import { useEffect, useMemo, useState, type FormEvent } from "react";
import { Download, KeyRound, Mail, Plus, Printer, RefreshCw, Save, ScanBarcode, Send } from "lucide-react";
import { Badge } from "@/components/ui/Badge";
import { Button } from "@/components/ui/Button";
import { Card } from "@/components/ui/Card";
import { Input } from "@/components/ui/Input";
import { Select } from "@/components/ui/Select";
import { Textarea } from "@/components/ui/Textarea";
import { useToast } from "@/components/ui/Toast";
import { emailApi, hardwareApi, IpcError, licenseApi, settingsApi } from "@/lib/ipc";
import type { SessionUser } from "@/types/core";
import type { HardwareDetection, LicenseStatus } from "@/types/hardware";
import type { FullSettings } from "@/types/phase7";

type SettingsCat =
  | "profile"
  | "localization"
  | "tax"
  | "inventory"
  | "pos"
  | "printer"
  | "security"
  | "email"
  | "updates"
  | "license";

export function SettingsPage({
  session,
  onSettingsUpdated,
}: {
  session: SessionUser;
  onSettingsUpdated?: (next: FullSettings) => void;
}) {
  const { notify } = useToast();
  const perms = useMemo(() => new Set(session.permissions), [session.permissions]);
  const canPharm = perms.has("settings.pharmacy.manage") || perms.has("settings.manage");
  const canTax = perms.has("settings.tax.manage") || perms.has("settings.manage");
  const canInv = perms.has("settings.inventory.manage") || perms.has("settings.manage");
  const canPos = perms.has("settings.pos.manage") || perms.has("settings.manage");
  const canPrint = perms.has("settings.printer.manage") || perms.has("settings.manage");
  const canSec = perms.has("settings.security.manage") || perms.has("settings.manage");

  const [cat, setCat] = useState<SettingsCat>("profile");
  const [settings, setSettings] = useState<FullSettings | null>(null);
  const [error, setError] = useState<string | null>(null);

  // Profile state
  const [pName, setPName] = useState("");
  const [pOwner, setPOwner] = useState("");
  const [pLicense, setPLicense] = useState("");
  const [pNtn, setPNtn] = useState("");
  const [pPhone, setPPhone] = useState("");
  const [pEmail, setPEmail] = useState("");
  const [pAddress, setPAddress] = useState("");
  const [pFooter, setPFooter] = useState("");
  const [pReturnPolicy, setPReturnPolicy] = useState("");

  // Localization state
  const [lCurrCode, setLCurrCode] = useState("PKR");
  const [lCurrSym, setLCurrSym] = useState("Rs.");
  const [lDispFmt, setLDispFmt] = useState("SYMBOL_BEFORE");
  const [lDateFmt, setLDateFmt] = useState("YYYY-MM-DD");
  const [lTimeFmt, setLTimeFmt] = useState("24h");
  const [lTimezone, setLTimezone] = useState("Asia/Karachi");

  // Tax form
  const [tName, setTName] = useState("");
  const [tRateBps, setTRateBps] = useState("0");
  const [tInclusive, setTInclusive] = useState(false);

  // Inventory state
  const [iLowThresh, setILowThresh] = useState("10");
  const [iExpDays, setIExpDays] = useState("90");
  const [iNegStock, setINegStock] = useState(false);
  const [iRestock, setIRestock] = useState(true);

  // POS state
  const [posDefPay, setPosDefPay] = useState("CASH");
  const [posMaxDisc, setPosMaxDisc] = useState("10000");
  const [posReqCash, setPosReqCash] = useState(true);
  const [posInvPrefix, setPosInvPrefix] = useState("INV");

  // Printer state
  const [prFmt, setPrFmt] = useState("80mm");
  const [prName, setPrName] = useState("");
  const [prCopies, setPrCopies] = useState("1");
  const [prAuto, setPrAuto] = useState(false);
  const [prBatch, setPrBatch] = useState(true);
  const [hardware, setHardware] = useState<HardwareDetection | null>(null);
  const [detectingHw, setDetectingHw] = useState(false);
  const [licenseStatus, setLicenseStatus] = useState<LicenseStatus | null>(null);
  const [licenseInput, setLicenseInput] = useState("");
  const [activatingLicense, setActivatingLicense] = useState(false);

  // Daily Auto-Email state
  const [emailEnabled, setEmailEnabled] = useState(false);
  const [emailRecipient, setEmailRecipient] = useState("");
  const emailHost = "smtp.gmail.com";
  const emailPort = "587";
  const [emailUser, setEmailUser] = useState("");
  const [emailPass, setEmailPass] = useState("");
  const [emailLastSent, setEmailLastSent] = useState<string | null>(null);
  const [savingEmail, setSavingEmail] = useState(false);
  const [sendingEmail, setSendingEmail] = useState(false);

  // App Updater state
  const [checkingUpdate, setCheckingUpdate] = useState(false);
  const [updateStatus, setUpdateStatus] = useState<string | null>(null);

  useEffect(() => {
    let active = true;
    void licenseApi
      .getStatus()
      .then((s) => {
        if (active) setLicenseStatus(s);
      })
      .catch(() => undefined);
    return () => {
      active = false;
    };
  }, []);

  const handleActivateLicense = async (e: FormEvent) => {
    e.preventDefault();
    if (!licenseInput.trim()) return;
    setActivatingLicense(true);
    try {
      const updated = await licenseApi.activate(licenseInput.trim());
      setLicenseStatus(updated);
      setLicenseInput("");
      notify({
        tone: "success",
        title: "Commercial License Activated",
        message: `Licensed to ${updated.pharmacyName ?? updated.licensedTo ?? "Pharmacy"}.`,
      });
    } catch (err) {
      notify({
        tone: "error",
        title: "Activation Failed",
        message: err instanceof IpcError ? err.message : "Invalid license key.",
      });
    } finally {
      setActivatingLicense(false);
    }
  };

  const handleDetectHardware = async () => {
    setDetectingHw(true);
    try {
      const res = await hardwareApi.detect();
      setHardware(res);
      const defPrinter = res.printers.find((p) => p.isDefault) ?? res.printers[0];
      if (defPrinter && !prName.trim()) {
        setPrName(defPrinter.name);
      }
      notify({
        tone: "info",
        title: "Hardware Scan Complete",
        message: `Found ${res.printers.length} printer(s) and ${res.scanners.length} scanner device(s).`,
      });
    } catch (err) {
      notify({
        tone: "error",
        title: "Hardware Detection Failed",
        message: err instanceof IpcError ? err.message : "Could not scan local devices.",
      });
    } finally {
      setDetectingHw(false);
    }
  };

  // Security & Backup state
  const [secLock, setSecLock] = useState("15");
  const [secMaxFail, setSecMaxFail] = useState("5");
  const [secLockout, setSecLockout] = useState("5");
  const [bkDir, setBkDir] = useState("");
  const [bkKeep, setBkKeep] = useState("10");
  const [bkAutoClose, setBkAutoClose] = useState(false);
  const [recordRetentionYears, setRecordRetentionYears] = useState("0");

  const hydrate = (s: FullSettings) => {
    setSettings(s);
    setPName(s.pharmacyName);
    setPOwner(s.ownerName ?? "");
    setPLicense(s.licenseNo ?? "");
    setPNtn(s.ntnNo ?? "");
    setPPhone(s.phone ?? "");
    setPEmail(s.email ?? "");
    setPAddress(s.address ?? "");
    setPFooter(s.receiptFooter);
    setPReturnPolicy(s.returnPolicyText ?? "");

    setLCurrCode(s.currencyCode);
    setLCurrSym(s.currencySymbol);
    setLDispFmt(s.currencyDisplayFormat);
    setLDateFmt(s.dateFormat);
    setLTimeFmt(s.timeFormat);
    setLTimezone(s.timezone);

    setILowThresh(String(s.lowStockThreshold));
    setIExpDays(String(s.expiryWarningDays));
    setINegStock(s.allowNegativeStock);
    setIRestock(s.allowRestockOnReturn);

    setPosDefPay(s.defaultPaymentMethod);
    setPosMaxDisc(String(s.maxDiscountBps));
    setPosReqCash(s.requireCashSession);
    setPosInvPrefix(s.invoicePrefix);

    setPrFmt(s.receiptFormat);
    setPrName(s.printerName ?? "");
    setPrCopies(String(s.receiptCopies));
    setPrAuto(s.autoPrintReceipt);
    setPrBatch(s.showBatchExpiryOnReceipt);

    setSecLock(String(s.inactivityLockMinutes));
    setSecMaxFail(String(s.failedLoginMaxAttempts));
    setSecLockout(String(s.failedLoginLockoutMinutes));
    setBkDir(s.backupDirectory ?? "");
    setBkKeep(String(s.backupRetentionCount));
    setBkAutoClose(s.backupAutoOnClose);
    void settingsApi
      .getRecordRetentionYears()
      .then((yrs) => setRecordRetentionYears(String(yrs)))
      .catch(() => undefined);
  };

  useEffect(() => {
    let cancelled = false;
    void settingsApi
      .getAll()
      .then((s) => {
        if (cancelled) return;
        hydrate(s);
        setError(null);
      })
      .catch((err: unknown) => {
        if (cancelled) return;
        setError(err instanceof IpcError ? err.message : "Failed to load settings.");
      });
    void emailApi
      .getSettings()
      .then((es) => {
        if (cancelled) return;
        setEmailEnabled(es.enabled);
        setEmailRecipient(es.recipientEmail);
        setEmailUser(es.smtpUsername);
        setEmailPass(es.smtpPassword);
        setEmailLastSent(es.lastSentDate);
      })
      .catch(() => undefined);
    return () => {
      cancelled = true;
    };
  }, []);

  const applySaved = (next: FullSettings, label: string) => {
    hydrate(next);
    onSettingsUpdated?.(next);
    notify({ tone: "success", title: `${label} Saved` });
  };

  const handleSaveProfile = async (e: FormEvent) => {
    e.preventDefault();
    try {
      const next = await settingsApi.updateProfile({
        pharmacyName: pName,
        ownerName: pOwner || undefined,
        licenseNo: pLicense || undefined,
        ntnNo: pNtn || undefined,
        phone: pPhone || undefined,
        email: pEmail || undefined,
        address: pAddress || undefined,
        receiptFooter: pFooter || undefined,
        returnPolicyText: pReturnPolicy || undefined,
      });
      applySaved(next, "Pharmacy Profile");
    } catch (err) {
      notify({
        tone: "error",
        title: "Save Failed",
        message: err instanceof IpcError ? err.message : "Error",
      });
    }
  };

  const handleSaveLocalization = async (e: FormEvent) => {
    e.preventDefault();
    try {
      const next = await settingsApi.updateLocalization({
        currencyCode: lCurrCode,
        currencySymbol: lCurrSym,
        currencyDisplayFormat: lDispFmt,
        dateFormat: lDateFmt,
        timeFormat: lTimeFmt,
        timezone: lTimezone,
      });
      applySaved(next, "Localization");
    } catch (err) {
      notify({
        tone: "error",
        title: "Save Failed",
        message: err instanceof IpcError ? err.message : "Error",
      });
    }
  };

  const handleAddTax = async (e: FormEvent) => {
    e.preventDefault();
    const bps = Number.parseInt(tRateBps, 10);
    if (!Number.isFinite(bps) || bps < 0 || bps > 10000) {
      notify({
        tone: "error",
        title: "Invalid Tax Rate",
        message: "Enter basis points between 0 and 10000 (e.g. 1800 = 18%).",
      });
      return;
    }
    try {
      const next = await settingsApi.upsertTaxRate({
        name: tName,
        rateBps: bps,
        isInclusive: tInclusive,
        isDefault: false,
        isActive: true,
      });
      setTName("");
      setTRateBps("0");
      applySaved(next, "Tax Rate");
    } catch (err) {
      notify({
        tone: "error",
        title: "Save Failed",
        message: err instanceof IpcError ? err.message : "Error",
      });
    }
  };

  const handleSaveInventory = async (e: FormEvent) => {
    e.preventDefault();
    try {
      const next = await settingsApi.updateInventory({
        lowStockThreshold: Number.parseInt(iLowThresh, 10) || 10,
        expiryWarningDays: Number.parseInt(iExpDays, 10) || 90,
        allowNegativeStock: iNegStock,
        allowRestockOnReturn: iRestock,
      });
      applySaved(next, "Inventory Settings");
    } catch (err) {
      notify({
        tone: "error",
        title: "Save Failed",
        message: err instanceof IpcError ? err.message : "Error",
      });
    }
  };

  const handleSavePos = async (e: FormEvent) => {
    e.preventDefault();
    try {
      const next = await settingsApi.updatePos({
        defaultPaymentMethod: posDefPay,
        maxDiscountBps: Number.parseInt(posMaxDisc, 10) || 0,
        requireCashSession: posReqCash,
        invoicePrefix: posInvPrefix,
      });
      applySaved(next, "POS Settings");
    } catch (err) {
      notify({
        tone: "error",
        title: "Save Failed",
        message: err instanceof IpcError ? err.message : "Error",
      });
    }
  };

  const handleSavePrinter = async (e: FormEvent) => {
    e.preventDefault();
    try {
      const next = await settingsApi.updatePrinter({
        receiptFormat: prFmt,
        printerName: prName || undefined,
        receiptCopies: Number.parseInt(prCopies, 10) || 1,
        autoPrintReceipt: prAuto,
        showBatchExpiryOnReceipt: prBatch,
      });
      applySaved(next, "Printer & Receipt");
    } catch (err) {
      notify({
        tone: "error",
        title: "Save Failed",
        message: err instanceof IpcError ? err.message : "Error",
      });
    }
  };

  const handleSaveSecurity = async (e: FormEvent) => {
    e.preventDefault();
    try {
      const next = await settingsApi.updateSecurityAndBackup({
        inactivityLockMinutes: Number.parseInt(secLock, 10) || 15,
        failedLoginMaxAttempts: Number.parseInt(secMaxFail, 10) || 5,
        failedLoginLockoutMinutes: Number.parseInt(secLockout, 10) || 5,
        backupDirectory: bkDir || undefined,
        backupRetentionCount: Number.parseInt(bkKeep, 10) || 10,
        backupAutoOnClose: bkAutoClose,
      });
      await settingsApi.saveRecordRetentionYears(Number.parseInt(recordRetentionYears, 10) || 0);
      applySaved(next, "Security & Backup Config");
    } catch (err) {
      notify({
        tone: "error",
        title: "Save Failed",
        message: err instanceof IpcError ? err.message : "Error",
      });
    }
  };

  return (
    <div className="space-y-3">
      <div>
        <h1 className="text-base font-semibold text-ink">Application Settings</h1>
        <p className="text-2xs text-ink-muted">
          Centralized offline pharmacy configuration with RBAC enforcement and audit logging
        </p>
      </div>

      {error && (
        <div className="rounded border border-red-200 bg-red-50 px-3 py-2 text-xs text-red-700">
          {error}
        </div>
      )}

      <div className="grid gap-3 md:grid-cols-12">
        <Card className="p-2 md:col-span-3">
          <div className="space-y-1 text-xs">
            {(
              [
                ["profile", "Pharmacy Profile"],
                ["localization", "Currency & Localization"],
                ["tax", "Tax Rates & History"],
                ["inventory", "Inventory & Expiry"],
                ["pos", "POS & Billing Rules"],
                ["printer", "Printer & Receipt"],
                ["security", "Security & Backup Config"],
                ["email", "Daily Auto-Email"],
                ["updates", "App Updates"],
                ["license", "License & Activation"],
              ] as const
            ).map(([k, label]) => (
              <button
                key={k}
                type="button"
                onClick={() => setCat(k)}
                className={`block w-full rounded px-2.5 py-1.5 text-left font-medium ${
                  cat === k
                    ? "bg-accent text-white"
                    : "text-ink-secondary hover:bg-surface-subtle"
                }`}
              >
                {label}
              </button>
            ))}
          </div>
        </Card>

        <Card className="p-4 md:col-span-9">
          {cat === "profile" && (
            <form onSubmit={handleSaveProfile} className="space-y-3">
              <div className="grid grid-cols-2 gap-2.5">
                <Input label="Pharmacy Name *" value={pName} onChange={(e) => setPName(e.target.value)} disabled={!canPharm} required />
                <Input label="Owner Name" value={pOwner} onChange={(e) => setPOwner(e.target.value)} disabled={!canPharm} />
                <Input label="License #" value={pLicense} onChange={(e) => setPLicense(e.target.value)} disabled={!canPharm} />
                <Input label="Tax / NTN #" value={pNtn} onChange={(e) => setPNtn(e.target.value)} disabled={!canPharm} />
                <Input label="Phone" value={pPhone} onChange={(e) => setPPhone(e.target.value)} disabled={!canPharm} />
                <Input label="Email" value={pEmail} onChange={(e) => setPEmail(e.target.value)} disabled={!canPharm} />
              </div>
              <Input label="Address" value={pAddress} onChange={(e) => setPAddress(e.target.value)} disabled={!canPharm} />
              <Input label="Receipt Footer" value={pFooter} onChange={(e) => setPFooter(e.target.value)} disabled={!canPharm} />
              <Textarea label="Return Policy Text" rows={2} value={pReturnPolicy} onChange={(e) => setPReturnPolicy(e.target.value)} disabled={!canPharm} />
              {canPharm && (
                <Button type="submit" size="sm">
                  <Save className="h-3.5 w-3.5" />
                  Save Pharmacy Profile
                </Button>
              )}
            </form>
          )}

          {cat === "localization" && (
            <form onSubmit={handleSaveLocalization} className="space-y-3">
              <div className="grid grid-cols-2 gap-2.5">
                <Input label="Currency Code *" value={lCurrCode} onChange={(e) => setLCurrCode(e.target.value)} disabled={!canPharm} required />
                <Input label="Currency Symbol *" value={lCurrSym} onChange={(e) => setLCurrSym(e.target.value)} disabled={!canPharm} required />
                <Select
                  label="Display Format"
                  value={lDispFmt}
                  onChange={(e) => setLDispFmt(e.target.value)}
                  disabled={!canPharm}
                  options={[
                    { value: "SYMBOL_BEFORE", label: "Symbol Before (Rs. 100.00)" },
                    { value: "SYMBOL_AFTER", label: "Symbol After (100.00 Rs.)" },
                    { value: "CODE_BEFORE", label: "Code Before (PKR 100.00)" },
                  ]}
                />
                <Input label="Timezone" value={lTimezone} onChange={(e) => setLTimezone(e.target.value)} disabled={!canPharm} />
                <Input label="Date Format" value={lDateFmt} onChange={(e) => setLDateFmt(e.target.value)} disabled={!canPharm} />
                <Select
                  label="Time Format"
                  value={lTimeFmt}
                  onChange={(e) => setLTimeFmt(e.target.value)}
                  disabled={!canPharm}
                  options={[
                    { value: "24h", label: "24-hour" },
                    { value: "12h", label: "12-hour" },
                  ]}
                />
              </div>
              {canPharm && (
                <Button type="submit" size="sm">
                  <Save className="h-3.5 w-3.5" />
                  Save Localization
                </Button>
              )}
            </form>
          )}

          {cat === "tax" && (
            <div className="space-y-4">
              {canTax && (
                <form onSubmit={handleAddTax} className="grid grid-cols-12 items-end gap-2">
                  <div className="col-span-5">
                    <Input label="Tax Name *" value={tName} onChange={(e) => setTName(e.target.value)} required />
                  </div>
                  <div className="col-span-3">
                    <Input label="Rate (bps, 1700=17%)" type="number" value={tRateBps} onChange={(e) => setTRateBps(e.target.value)} required />
                  </div>
                  <div className="col-span-2 pb-1.5 text-xs">
                    <label className="flex items-center gap-1">
                      <input type="checkbox" checked={tInclusive} onChange={(e) => setTInclusive(e.target.checked)} />
                      Inclusive
                    </label>
                  </div>
                  <div className="col-span-2">
                    <Button type="submit" size="sm">
                      <Plus className="h-3.5 w-3.5" />
                      Add Tax
                    </Button>
                  </div>
                </form>
              )}

              <div className="overflow-auto rounded border border-border">
                <table className="w-full text-left text-2xs">
                  <thead className="bg-surface-muted font-semibold text-ink-muted">
                    <tr>
                      <th className="px-2.5 py-1.5">Name</th>
                      <th className="px-2.5 py-1.5 text-right">Rate (bps)</th>
                      <th className="px-2.5 py-1.5">Mode</th>
                      <th className="px-2.5 py-1.5">Status</th>
                    </tr>
                  </thead>
                  <tbody className="divide-y divide-border">
                    {settings?.taxRates.map((tr) => (
                      <tr key={tr.id}>
                        <td className="px-2.5 py-1 font-medium">{tr.name}</td>
                        <td className="px-2.5 py-1 text-right font-mono">{tr.rateBps}</td>
                        <td className="px-2.5 py-1">{tr.isInclusive ? "Inclusive" : "Exclusive"}</td>
                        <td className="px-2.5 py-1">
                          <Badge tone={tr.isActive ? "green" : "neutral"}>
                            {tr.isActive ? "Active" : "Inactive"}
                          </Badge>
                        </td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            </div>
          )}

          {cat === "inventory" && (
            <form onSubmit={handleSaveInventory} className="space-y-3">
              <div className="grid grid-cols-2 gap-2.5">
                <Input label="Low-Stock Warning Threshold" type="number" value={iLowThresh} onChange={(e) => setILowThresh(e.target.value)} disabled={!canInv} />
                <Input label="Expiry Warning Days" type="number" value={iExpDays} onChange={(e) => setIExpDays(e.target.value)} disabled={!canInv} />
              </div>
              <div className="space-y-1.5 text-xs">
                <label className="flex items-center gap-2">
                  <input type="checkbox" checked={iNegStock} onChange={(e) => setINegStock(e.target.checked)} disabled={!canInv} />
                  Allow Negative Stock (Not Recommended)
                </label>
                <label className="flex items-center gap-2">
                  <input type="checkbox" checked={iRestock} onChange={(e) => setIRestock(e.target.checked)} disabled={!canInv} />
                  Default to Restocking Eligible Sales Returns
                </label>
              </div>
              {canInv && (
                <Button type="submit" size="sm">
                  <Save className="h-3.5 w-3.5" />
                  Save Inventory Settings
                </Button>
              )}
            </form>
          )}

          {cat === "pos" && (
            <form onSubmit={handleSavePos} className="space-y-3">
              <div className="grid grid-cols-2 gap-2.5">
                <Select
                  label="Default Payment Method"
                  value={posDefPay}
                  onChange={(e) => setPosDefPay(e.target.value)}
                  disabled={!canPos}
                  options={[
                    { value: "CASH", label: "Cash" },
                    { value: "CARD", label: "Card" },
                    { value: "BANK", label: "Bank" },
                    { value: "OTHER", label: "Other" },
                  ]}
                />
                <Input label="Max Discount (bps, 10000=100%)" type="number" value={posMaxDisc} onChange={(e) => setPosMaxDisc(e.target.value)} disabled={!canPos} />
                <Input label="Invoice Prefix" value={posInvPrefix} onChange={(e) => setPosInvPrefix(e.target.value)} disabled={!canPos} />
              </div>
              <label className="flex items-center gap-2 text-xs">
                <input type="checkbox" checked={posReqCash} onChange={(e) => setPosReqCash(e.target.checked)} disabled={!canPos} />
                Require Open Cash Session for Cash Payments
              </label>
              {canPos && (
                <Button type="submit" size="sm">
                  <Save className="h-3.5 w-3.5" />
                  Save POS Settings
                </Button>
              )}
            </form>
          )}

          {cat === "printer" && (
            <div className="space-y-4">
              <div className="rounded border border-border bg-surface-muted p-3">
                <div className="flex flex-wrap items-center justify-between gap-2">
                  <div>
                    <div className="text-xs font-semibold text-ink">
                      Auto-Detect Printers & Barcode Scanners
                    </div>
                    <div className="text-2xs text-ink-muted">
                      Scans local OS printers (CUPS / USB thermal / Windows Print Spooler) and USB HID / serial barcode scanners offline.
                    </div>
                  </div>
                  <Button
                    type="button"
                    size="sm"
                    variant="secondary"
                    onClick={() => void handleDetectHardware()}
                    disabled={detectingHw}
                  >
                    <RefreshCw className={`h-3.5 w-3.5 ${detectingHw ? "animate-spin" : ""}`} />
                    {detectingHw ? "Scanning..." : "Auto-Detect Devices"}
                  </Button>
                </div>

                {hardware && (
                  <div className="mt-3 grid grid-cols-1 gap-3 md:grid-cols-2">
                    <div className="rounded border border-border bg-white p-2.5">
                      <div className="mb-1.5 flex items-center gap-1.5 text-2xs font-semibold text-ink">
                        <Printer className="h-3.5 w-3.5 text-accent" />
                        Detected Printers ({hardware.printers.length})
                      </div>
                      {hardware.printers.length === 0 ? (
                        <div className="text-2xs text-ink-muted">
                          No printers reported by OS. Manual printer name still works and never blocks POS checkout.
                        </div>
                      ) : (
                        <ul className="space-y-1 text-2xs">
                          {hardware.printers.map((p) => (
                            <li
                              key={`${p.name}-${p.portOrUri ?? ""}`}
                              className="flex items-center justify-between gap-2 rounded bg-surface-muted px-2 py-1"
                            >
                              <div className="min-w-0">
                                <div className="truncate font-medium text-ink">{p.name}</div>
                                <div className="flex items-center gap-1 text-[10px] text-ink-muted">
                                  <Badge tone={p.kind === "THERMAL" ? "green" : "neutral"}>
                                    {p.kind}
                                  </Badge>
                                  {p.isDefault && <Badge tone="blue">Default</Badge>}
                                </div>
                              </div>
                              {canPrint && (
                                <Button
                                  type="button"
                                  size="sm"
                                  variant="secondary"
                                  onClick={() => {
                                    setPrName(p.name);
                                    if (p.kind === "THERMAL" && prFmt === "A4") {
                                      setPrFmt("80mm");
                                    }
                                  }}
                                >
                                  Select
                                </Button>
                              )}
                            </li>
                          ))}
                        </ul>
                      )}
                    </div>

                    <div className="rounded border border-border bg-white p-2.5">
                      <div className="mb-1.5 flex items-center gap-1.5 text-2xs font-semibold text-ink">
                        <ScanBarcode className="h-3.5 w-3.5 text-accent" />
                        Barcode Scanners ({hardware.scanners.length})
                      </div>
                      <div className="mb-1.5 text-[11px] text-emerald-700">
                        POS Global HID Keyboard-Wedge Auto-Detector: Active
                      </div>
                      {hardware.scanners.length === 0 ? (
                        <div className="text-2xs text-ink-muted">
                          No dedicated serial/USB scanner IDs found; plug-and-play USB HID scanners are auto-detected on POS keystrokes.
                        </div>
                      ) : (
                        <ul className="space-y-1 text-2xs">
                          {hardware.scanners.map((s) => (
                            <li
                              key={s.devicePath}
                              className="flex items-center justify-between gap-2 rounded bg-surface-muted px-2 py-1"
                            >
                              <span className="truncate font-medium text-ink">{s.name}</span>
                              <Badge tone={s.isLikelyScanner ? "green" : "neutral"}>
                                {s.connectionType}
                              </Badge>
                            </li>
                          ))}
                        </ul>
                      )}
                    </div>
                  </div>
                )}
              </div>

              <form onSubmit={handleSavePrinter} className="space-y-3">
              <div className="grid grid-cols-2 gap-2.5">
                <Select
                  label="Default Receipt Format"
                  value={prFmt}
                  onChange={(e) => setPrFmt(e.target.value)}
                  disabled={!canPrint}
                  options={[
                    { value: "58mm", label: "58mm Thermal" },
                    { value: "80mm", label: "80mm Thermal" },
                    { value: "A4", label: "A4 Invoice" },
                  ]}
                />
                <Input label="Printer Name" value={prName} onChange={(e) => setPrName(e.target.value)} disabled={!canPrint} />
                <Input label="Receipt Copies (1-5)" type="number" min={1} max={5} value={prCopies} onChange={(e) => setPrCopies(e.target.value)} disabled={!canPrint} />
              </div>
              <div className="space-y-1.5 text-xs">
                <label className="flex items-center gap-2">
                  <input type="checkbox" checked={prAuto} onChange={(e) => setPrAuto(e.target.checked)} disabled={!canPrint} />
                  Auto-print Receipt After Checkout
                </label>
                <label className="flex items-center gap-2">
                  <input type="checkbox" checked={prBatch} onChange={(e) => setPrBatch(e.target.checked)} disabled={!canPrint} />
                  Show Batch & Expiry on Receipts
                </label>
              </div>
              {canPrint && (
                <Button type="submit" size="sm">
                  <Save className="h-3.5 w-3.5" />
                  Save Printer Settings
                </Button>
              )}
              </form>
            </div>
          )}

          {cat === "security" && (
            <form onSubmit={handleSaveSecurity} className="space-y-3">
              <div className="grid grid-cols-2 gap-2.5">
                <Input label="Inactivity Lock (minutes)" type="number" min={1} value={secLock} onChange={(e) => setSecLock(e.target.value)} disabled={!canSec} />
                <Input label="Max Failed Logins" type="number" min={3} value={secMaxFail} onChange={(e) => setSecMaxFail(e.target.value)} disabled={!canSec} />
                <Input label="Lockout Duration (minutes)" type="number" min={1} value={secLockout} onChange={(e) => setSecLockout(e.target.value)} disabled={!canSec} />
                <Input label="Backup Retention Count" type="number" min={1} value={bkKeep} onChange={(e) => setBkKeep(e.target.value)} disabled={!canSec} />
              </div>
              <Input label="Backup Directory (for Phase 8)" value={bkDir} onChange={(e) => setBkDir(e.target.value)} disabled={!canSec} />
              <Select
                label="Record Retention Policy (Sales, Purchases & Audit History)"
                value={recordRetentionYears}
                onChange={(e) => setRecordRetentionYears(e.target.value)}
                disabled={!canSec}
                options={[
                  { value: "0", label: "Keep Forever / Unlimited (1, 2, 5, 10+ Years — Recommended)" },
                  { value: "1", label: "1 Year" },
                  { value: "2", label: "2 Years" },
                  { value: "3", label: "3 Years" },
                  { value: "5", label: "5 Years" },
                ]}
              />
              <div className="rounded border border-border bg-surface-muted px-3 py-2 text-[11px] text-ink-secondary">
                All pharmacy records (sales, purchases, inventory, prescriptions, and accounting) are stored locally in SQLite and kept safely across years. Even 5–10 years of pharmacy records take very little disk space (~100–200 MB).
              </div>
              <label className="flex items-center gap-2 text-xs">
                <input type="checkbox" checked={bkAutoClose} onChange={(e) => setBkAutoClose(e.target.checked)} disabled={!canSec} />
                Auto-Backup on Application Close (Phase 8)
              </label>
              {canSec && (
                <Button type="submit" size="sm">
                  <Save className="h-3.5 w-3.5" />
                  Save Security & Backup Config
                </Button>
              )}
            </form>
          )}

          {cat === "email" && (
            <div className="space-y-4">
              <div className="flex items-center justify-between border-b border-border pb-2">
                <div>
                  <h3 className="text-sm font-semibold text-ink">Daily Sales Auto-Email</h3>
                  <p className="text-xs text-ink-muted">
                    Automatically email daily sales summary to the owner when the register closes.
                  </p>
                </div>
                {emailLastSent && (
                  <Badge tone="green">Last sent: {emailLastSent}</Badge>
                )}
              </div>
              <label className="flex items-center gap-2 text-xs font-medium text-ink">
                <input
                  type="checkbox"
                  checked={emailEnabled}
                  onChange={(e) => setEmailEnabled(e.target.checked)}
                />
                Enable automatic daily sales email
              </label>
              <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
                <Input
                  label="Send Report To (Owner Email) *"
                  type="email"
                  value={emailRecipient}
                  onChange={(e) => setEmailRecipient(e.target.value)}
                  placeholder="owner@gmail.com"
                />
                <Input
                  label="Send From (Your Gmail) *"
                  type="email"
                  value={emailUser}
                  onChange={(e) => setEmailUser(e.target.value)}
                  placeholder="your-gmail@gmail.com"
                />
                <Input
                  label="Gmail App Password *"
                  type="password"
                  value={emailPass}
                  onChange={(e) => setEmailPass(e.target.value)}
                  placeholder="16-char Gmail App Password"
                />
              </div>
              <div className="flex flex-wrap gap-2 border-t border-border pt-3">
                <Button
                  type="button"
                  size="sm"
                  disabled={savingEmail}
                  onClick={async () => {
                    setSavingEmail(true);
                    try {
                      const saved = await emailApi.saveSettings({
                        enabled: emailEnabled,
                        recipientEmail: emailRecipient,
                        smtpHost: emailHost,
                        smtpPort: Number.parseInt(emailPort, 10) || 587,
                        smtpUsername: emailUser,
                        smtpPassword: emailPass,
                      });
                      setEmailLastSent(saved.lastSentDate);
                      notify({ tone: "success", title: "Email Settings Saved", message: "Daily auto-email configuration updated." });
                    } catch (err) {
                      notify({
                        tone: "error",
                        title: "Save Failed",
                        message: err instanceof IpcError ? err.message : "Could not save email settings.",
                      });
                    } finally {
                      setSavingEmail(false);
                    }
                  }}
                >
                  <Mail className="h-3.5 w-3.5" />
                  {savingEmail ? "Saving..." : "Save Email Settings"}
                </Button>
                <Button
                  type="button"
                  size="sm"
                  variant="secondary"
                  disabled={sendingEmail}
                  onClick={async () => {
                    setSendingEmail(true);
                    try {
                      const msg = await emailApi.sendDailyReport();
                      notify({ tone: "success", title: "Email Sent", message: msg });
                    } catch (err) {
                      notify({
                        tone: "error",
                        title: "Email Failed",
                        message: err instanceof IpcError ? err.message : "Could not send daily report email.",
                      });
                    } finally {
                      setSendingEmail(false);
                    }
                  }}
                >
                  <Send className="h-3.5 w-3.5" />
                  {sendingEmail ? "Sending..." : "Send Today's Report Now"}
                </Button>
              </div>
            </div>
          )}

          {cat === "updates" && (
            <div className="space-y-4">
              <div className="border-b border-border pb-2">
                <h3 className="text-sm font-semibold text-ink">Automatic App Updates</h3>
                <p className="text-xs text-ink-muted">
                  Check for new PharmaDesk releases online and update in-place without reinstalling or losing any data.
                </p>
              </div>
              {updateStatus && (
                <div className="rounded border border-border bg-surface-muted px-3 py-2 text-xs text-ink">
                  {updateStatus}
                </div>
              )}
              <Button
                type="button"
                size="sm"
                disabled={checkingUpdate}
                onClick={async () => {
                  setCheckingUpdate(true);
                  setUpdateStatus("Checking for updates...");
                  try {
                    const { check } = await import("@tauri-apps/plugin-updater");
                    const update = await check();
                    if (!update) {
                      setUpdateStatus("You are already on the latest version of PharmaDesk.");
                      notify({ tone: "info", title: "Up to Date", message: "No new updates available." });
                    } else {
                      setUpdateStatus(`Update v${update.version} found! Downloading and installing...`);
                      await update.downloadAndInstall();
                      setUpdateStatus(`Update v${update.version} installed! Please restart PharmaDesk.`);
                      notify({ tone: "success", title: "Update Installed", message: `v${update.version} ready. Restart app to apply.` });
                    }
                  } catch (err) {
                    const msg =
                      typeof err === "string"
                        ? err
                        : err instanceof Error
                          ? err.message
                          : "Update check failed (check internet or GitHub release).";
                    setUpdateStatus(msg);
                    notify({ tone: "error", title: "Update Check Failed", message: msg });
                  } finally {
                    setCheckingUpdate(false);
                  }
                }}
              >
                <Download className="h-3.5 w-3.5" />
                {checkingUpdate ? "Checking..." : "Check & Install Updates"}
              </Button>
            </div>
          )}

          {cat === "license" && (
            <div className="space-y-4">
              <div className="flex flex-wrap items-center justify-between gap-2 rounded border border-border bg-surface-muted p-3">
                <div>
                  <div className="flex items-center gap-2 text-xs font-semibold text-ink">
                    <KeyRound className="h-4 w-4 text-accent" />
                    Offline Commercial License
                  </div>
                  <div className="mt-1 text-2xs text-ink-muted">
                    {licenseStatus?.status === "LICENSED"
                      ? `Licensed to ${licenseStatus.pharmacyName ?? "Pharmacy"} (${licenseStatus.licensedTo ?? "Owner"}) · Max ${licenseStatus.maxBranches} branch(es)`
                      : `Offline Trial Mode${licenseStatus?.daysRemaining !== null && licenseStatus?.daysRemaining !== undefined ? ` (${licenseStatus.daysRemaining} day(s) remaining)` : ""} — POS remains non-blocking.`}
                  </div>
                </div>
                <Badge
                  tone={
                    licenseStatus?.status === "LICENSED"
                      ? "green"
                      : licenseStatus?.status === "EXPIRED"
                        ? "red"
                        : "amber"
                  }
                >
                  {licenseStatus?.status ?? "TRIAL"}
                </Badge>
              </div>

              {licenseStatus?.keyPreview && (
                <div className="rounded border border-border bg-white px-3 py-2 font-mono text-2xs text-ink-secondary">
                  Active Key: {licenseStatus.keyPreview}
                  {licenseStatus.expiresAt ? ` · Expires ${licenseStatus.expiresAt.slice(0, 10)}` : " · Perpetual"}
                </div>
              )}

              <form onSubmit={handleActivateLicense} className="space-y-2.5">
                <Input
                  label="Enter Signed Offline License Key (PD1....)"
                  value={licenseInput}
                  onChange={(e) => setLicenseInput(e.target.value)}
                  placeholder="PD1.<payload>.<signature>"
                  disabled={!canPharm}
                  required
                />
                {canPharm && (
                  <Button type="submit" size="sm" disabled={activatingLicense}>
                    <KeyRound className="h-3.5 w-3.5" />
                    {activatingLicense ? "Activating..." : "Activate Offline License"}
                  </Button>
                )}
              </form>
            </div>
          )}
        </Card>
      </div>
    </div>
  );
}
