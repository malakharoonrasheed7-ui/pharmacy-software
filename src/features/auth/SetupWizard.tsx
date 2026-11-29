import { useState, type FormEvent } from "react";
import { ShieldCheck } from "lucide-react";
import { Button } from "@/components/ui/Button";
import { Input } from "@/components/ui/Input";
import { authApi, IpcError } from "@/lib/ipc";
import type { BootstrapState } from "@/types/core";

export function SetupWizard({
  onInitialized,
}: {
  onInitialized: (state: BootstrapState) => void;
}) {
  const [pharmacyName, setPharmacyName] = useState("");
  const [ownerName, setOwnerName] = useState("");
  const [pharmacyPhone, setPharmacyPhone] = useState("");
  const [pharmacyAddress, setPharmacyAddress] = useState("");
  const [licenseNo, setLicenseNo] = useState("");
  const [currencyCode, setCurrencyCode] = useState("PKR");
  const [currencySymbol, setCurrencySymbol] = useState("Rs.");
  const [timezone, setTimezone] = useState("Asia/Karachi");
  const [adminFullName, setAdminFullName] = useState("");
  const [adminUsername, setAdminUsername] = useState("admin");
  const [adminPassword, setAdminPassword] = useState("");
  const [confirmPassword, setConfirmPassword] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [submitting, setSubmitting] = useState(false);

  const handleSubmit = async (e: FormEvent) => {
    e.preventDefault();
    setError(null);

    if (pharmacyName.trim().length < 2) {
      setError("Please enter your pharmacy name.");
      return;
    }
    if (ownerName.trim().length < 2) {
      setError("Please enter the pharmacy owner name.");
      return;
    }
    if (adminPassword.length < 8) {
      setError("Administrator password must be at least 8 characters.");
      return;
    }
    if (adminPassword !== confirmPassword) {
      setError("Passwords do not match.");
      return;
    }

    setSubmitting(true);
    try {
      const nextState = await authApi.initializeSetup({
        pharmacyName: pharmacyName.trim(),
        ownerName: ownerName.trim(),
        pharmacyPhone: pharmacyPhone.trim() || undefined,
        pharmacyAddress: pharmacyAddress.trim() || undefined,
        licenseNo: licenseNo.trim() || undefined,
        currencyCode: currencyCode.trim() || "PKR",
        currencySymbol: currencySymbol.trim() || "Rs.",
        timezone: timezone.trim() || "Asia/Karachi",
        adminFullName: adminFullName.trim() || ownerName.trim(),
        adminUsername: adminUsername.trim(),
        adminPassword,
      });
      onInitialized(nextState);
    } catch (err) {
      setError(err instanceof IpcError ? err.message : "Failed to initialize PharmaDesk.");
    } finally {
      setSubmitting(false);
    }
  };

  return (
    <div className="flex min-h-screen items-center justify-center bg-surface-muted p-4">
      <div className="w-full max-w-2xl rounded-md border border-border bg-white shadow-sm">
        <div className="flex items-center justify-between border-b border-border px-5 py-3.5">
          <div className="flex items-center gap-2.5">
            <div className="flex h-8 w-8 items-center justify-center rounded bg-accent text-white">
              <ShieldCheck className="h-4 w-4" />
            </div>
            <div>
              <h1 className="text-sm font-semibold text-ink">
                PharmaDesk — Initial Installation Setup
              </h1>
              <p className="text-2xs text-ink-muted">
                Configure your local pharmacy profile and create the first Owner account (100% offline).
              </p>
            </div>
          </div>
          <span className="rounded border border-emerald-200 bg-emerald-50 px-2 py-0.5 text-2xs font-medium text-emerald-700">
            Local SQLite
          </span>
        </div>

        <form onSubmit={handleSubmit} className="space-y-4 p-5">
          {error && (
            <div className="rounded border border-red-200 bg-red-50 px-3 py-2 text-xs text-red-700">
              {error}
            </div>
          )}

          <div>
            <h2 className="mb-2 text-xs font-semibold uppercase tracking-wide text-ink-muted">
              1. Pharmacy Profile
            </h2>
            <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
              <Input
                label="Pharmacy Name *"
                placeholder="e.g. Al-Shifa Pharmacy"
                value={pharmacyName}
                onChange={(e) => setPharmacyName(e.target.value)}
                required
                autoFocus
              />
              <Input
                label="Owner Name *"
                placeholder="e.g. Dr. Haroon Rasheed"
                value={ownerName}
                onChange={(e) => {
                  setOwnerName(e.target.value);
                  if (!adminFullName) setAdminFullName(e.target.value);
                }}
                required
              />
              <Input
                label="Contact Number"
                placeholder="e.g. 0300-1234567"
                value={pharmacyPhone}
                onChange={(e) => setPharmacyPhone(e.target.value)}
              />
              <Input
                label="Address"
                placeholder="Street, City"
                value={pharmacyAddress}
                onChange={(e) => setPharmacyAddress(e.target.value)}
              />
              <Input
                label="Drug License No."
                placeholder="Optional"
                value={licenseNo}
                onChange={(e) => setLicenseNo(e.target.value)}
              />
            </div>
            <div className="mt-3 grid grid-cols-3 gap-3">
              <Input
                label="Currency Code"
                value={currencyCode}
                onChange={(e) => setCurrencyCode(e.target.value)}
              />
              <Input
                label="Currency Symbol"
                value={currencySymbol}
                onChange={(e) => setCurrencySymbol(e.target.value)}
              />
              <Input
                label="Timezone"
                value={timezone}
                onChange={(e) => setTimezone(e.target.value)}
              />
            </div>
          </div>

          <div className="border-t border-border pt-3">
            <h2 className="mb-2 text-xs font-semibold uppercase tracking-wide text-ink-muted">
              2. First Administrator (Owner)
            </h2>
            <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
              <Input
                label="Full Name *"
                placeholder="e.g. Dr. Haroon Rasheed"
                value={adminFullName}
                onChange={(e) => setAdminFullName(e.target.value)}
                required
              />
              <Input
                label="Username *"
                placeholder="admin"
                value={adminUsername}
                onChange={(e) => setAdminUsername(e.target.value)}
                required
              />
              <Input
                label="Password (min 8 chars) *"
                type="password"
                value={adminPassword}
                onChange={(e) => setAdminPassword(e.target.value)}
                required
              />
              <Input
                label="Confirm Password *"
                type="password"
                value={confirmPassword}
                onChange={(e) => setConfirmPassword(e.target.value)}
                required
              />
            </div>
          </div>

          <div className="flex items-center justify-end gap-2 border-t border-border pt-3">
            <Button type="submit" disabled={submitting}>
              {submitting ? "Initializing Database..." : "Create Pharmacy & Sign In"}
            </Button>
          </div>
        </form>
      </div>
    </div>
  );
}
