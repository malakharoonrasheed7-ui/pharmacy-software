import { useCallback, useEffect, useMemo, useState, type FormEvent } from "react";
import {
  AlertTriangle,
  CheckCircle2,
  Edit3,
  Eye,
  FilePlus2,
  Paperclip,
  Plus,
  ShoppingCart,
  Trash2,
} from "lucide-react";
import { Badge } from "@/components/ui/Badge";
import { Button } from "@/components/ui/Button";
import { Card } from "@/components/ui/Card";
import { DataTable, type ColumnDef } from "@/components/ui/DataTable";
import { Dialog } from "@/components/ui/Dialog";
import { Input } from "@/components/ui/Input";
import { Select } from "@/components/ui/Select";
import { Textarea } from "@/components/ui/Textarea";
import { useToast } from "@/components/ui/Toast";
import { customersApi, IpcError, medicineApi, prescriptionsApi } from "@/lib/ipc";
import type { SessionUser } from "@/types/core";
import type { Customer } from "@/types/customers";
import type { Medicine } from "@/types/inventory";
import type {
  Prescription,
  PrescriptionDetail,
  PrescriptionItemInput,
} from "@/types/prescriptions";

interface DraftRxItem {
  key: string;
  medicineId: string;
  medicineNameWritten: string;
  strength: string;
  dosageInstructions: string;
  frequency: string;
  duration: string;
  prescribedQty: string;
}

export function PrescriptionsPage({
  session,
  onSendToPos,
}: {
  session: SessionUser;
  onSendToPos?: (prescriptionId: string) => void;
}) {
  const { notify } = useToast();
  const perms = useMemo(() => new Set(session.permissions), [session.permissions]);
  const canCreate = perms.has("prescription.create") || perms.has("prescription.manage");
  const canAmend = perms.has("prescription.update") || perms.has("prescription.manage");
  const canVerify = perms.has("prescription.verify") || perms.has("prescription.manage");
  const canDispense = perms.has("prescription.dispense") || perms.has("prescription.manage");

  const [list, setList] = useState<Prescription[]>([]);
  const [customers, setCustomers] = useState<Customer[]>([]);
  const [medicines, setMedicines] = useState<Medicine[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [search, setSearch] = useState("");
  const [statusFilter, setStatusFilter] = useState("");

  // Create / Amend Modal
  const [formOpen, setFormOpen] = useState(false);
  const [amendingId, setAmendingId] = useState<string | null>(null);
  const [fCustomerId, setFCustomerId] = useState("");
  const [fPatientName, setFPatientName] = useState("");
  const [fPatientAge, setFPatientAge] = useState("");
  const [fPrescriber, setFPrescriber] = useState("");
  const [fLicense, setFLicense] = useState("");
  const [fExpiry, setFExpiry] = useState("");
  const [fNotes, setFNotes] = useState("");
  const [fReason, setFReason] = useState("");
  const [fItems, setFItems] = useState<DraftRxItem[]>([]);
  const [formErr, setFormErr] = useState<string | null>(null);
  const [formBusy, setFormBusy] = useState(false);

  // Detail Modal
  const [detail, setDetail] = useState<PrescriptionDetail | null>(null);

  const fetchAll = useCallback(
    () =>
      Promise.all([
        prescriptionsApi.list({
          search: search.trim() || undefined,
          status: statusFilter || undefined,
        }),
        customersApi.list({ isActive: true }),
        medicineApi.list({ isActive: true }),
      ]),
    [search, statusFilter]
  );

  const reload = useCallback(async () => {
    setError(null);
    setLoading(true);
    try {
      const [rxList, custs, meds] = await fetchAll();
      setList(rxList);
      setCustomers(custs);
      setMedicines(meds);
    } catch (err) {
      setError(err instanceof IpcError ? err.message : "Failed to load prescriptions.");
    } finally {
      setLoading(false);
    }
  }, [fetchAll]);

  useEffect(() => {
    let cancelled = false;
    void fetchAll()
      .then(([rxList, custs, meds]) => {
        if (cancelled) return;
        setList(rxList);
        setCustomers(custs);
        setMedicines(meds);
        setError(null);
      })
      .catch((err: unknown) => {
        if (cancelled) return;
        setError(err instanceof IpcError ? err.message : "Failed to load prescriptions.");
      })
      .finally(() => {
        if (!cancelled) setLoading(false);
      });
    return () => {
      cancelled = true;
    };
  }, [fetchAll]);

  const makeBlankItem = useCallback(
    (): DraftRxItem => ({
      key: `${Date.now()}-${Math.random()}`,
      medicineId: medicines[0]?.id ?? "",
      medicineNameWritten: "",
      strength: "",
      dosageInstructions: "",
      frequency: "",
      duration: "",
      prescribedQty: "1",
    }),
    [medicines]
  );

  const openCreate = () => {
    setAmendingId(null);
    setFCustomerId("");
    setFPatientName("");
    setFPatientAge("");
    setFPrescriber("");
    setFLicense("");
    setFExpiry("");
    setFNotes("");
    setFReason("");
    setFItems([makeBlankItem()]);
    setFormErr(null);
    setFormOpen(true);
  };

  const openAmend = (rx: Prescription) => {
    setAmendingId(rx.id);
    setFCustomerId(rx.customerId ?? "");
    setFPatientName(rx.patientName);
    setFPatientAge(rx.patientAge ?? "");
    setFPrescriber(rx.prescriberName);
    setFLicense(rx.prescriberLicense ?? "");
    setFExpiry(rx.expiryDate ?? "");
    setFNotes(rx.notes ?? "");
    setFReason("");
    setFItems(
      rx.items.map((it) => ({
        key: it.id,
        medicineId: it.medicineId,
        medicineNameWritten: it.medicineNameWritten,
        strength: it.strength ?? "",
        dosageInstructions: it.dosageInstructions ?? "",
        frequency: it.frequency ?? "",
        duration: it.duration ?? "",
        prescribedQty: String(it.prescribedQty),
      }))
    );
    setFormErr(null);
    setFormOpen(true);
  };

  const handleSave = async (e: FormEvent) => {
    e.preventDefault();
    setFormErr(null);
    const itemsPayload: PrescriptionItemInput[] = [];
    for (const row of fItems) {
      const qty = Number.parseInt(row.prescribedQty, 10);
      if (!row.medicineId || !Number.isFinite(qty) || qty <= 0) {
        setFormErr("Each prescription item requires a matched medicine and positive quantity.");
        return;
      }
      itemsPayload.push({
        medicineId: row.medicineId,
        medicineNameWritten: row.medicineNameWritten.trim() || undefined,
        strength: row.strength.trim() || undefined,
        dosageInstructions: row.dosageInstructions.trim() || undefined,
        frequency: row.frequency.trim() || undefined,
        duration: row.duration.trim() || undefined,
        prescribedQty: qty,
      });
    }

    if (amendingId && fReason.trim().length < 3) {
      setFormErr("Amendment reason (at least 3 characters) is required.");
      return;
    }

    setFormBusy(true);
    try {
      if (amendingId) {
        await prescriptionsApi.amend({
          prescriptionId: amendingId,
          customerId: fCustomerId || undefined,
          patientName: fPatientName.trim(),
          patientAge: fPatientAge.trim() || undefined,
          prescriberName: fPrescriber.trim(),
          prescriberLicense: fLicense.trim() || undefined,
          expiryDate: fExpiry || undefined,
          notes: fNotes.trim() || undefined,
          reason: fReason.trim(),
          items: itemsPayload,
        });
        notify({ tone: "success", title: "Prescription Amended" });
      } else {
        const created = await prescriptionsApi.create({
          customerId: fCustomerId || undefined,
          patientName: fPatientName.trim(),
          patientAge: fPatientAge.trim() || undefined,
          prescriberName: fPrescriber.trim(),
          prescriberLicense: fLicense.trim() || undefined,
          expiryDate: fExpiry || undefined,
          notes: fNotes.trim() || undefined,
          items: itemsPayload,
        });
        notify({
          tone: "success",
          title: "Prescription Created",
          message: `${created.prescriptionNo} requires pharmacist verification.`,
        });
      }
      setFormOpen(false);
      await reload();
    } catch (err) {
      setFormErr(err instanceof IpcError ? err.message : "Failed to save prescription.");
    } finally {
      setFormBusy(false);
    }
  };

  const openDetail = async (rx: Prescription) => {
    try {
      const d = await prescriptionsApi.getDetail(rx.id);
      setDetail(d);
    } catch (err) {
      notify({
        tone: "error",
        title: "Failed to load prescription",
        message: err instanceof IpcError ? err.message : "Error",
      });
    }
  };

  const handleVerify = async (rxId: string) => {
    try {
      await prescriptionsApi.verify(rxId);
      notify({ tone: "success", title: "Prescription Verified" });
      await reload();
      if (detail?.prescription.id === rxId) {
        setDetail(await prescriptionsApi.getDetail(rxId));
      }
    } catch (err) {
      notify({
        tone: "error",
        title: "Verification Failed",
        message: err instanceof IpcError ? err.message : "Error",
      });
    }
  };

  const handleAttachFile = async (rxId: string, file: File | undefined) => {
    if (!file) return;
    try {
      const buf = new Uint8Array(await file.arrayBuffer());
      await prescriptionsApi.attachFile(
        rxId,
        file.name,
        file.type || "application/octet-stream",
        Array.from(buf)
      );
      notify({ tone: "success", title: "Attachment Stored Locally" });
      setDetail(await prescriptionsApi.getDetail(rxId));
    } catch (err) {
      notify({
        tone: "error",
        title: "Attachment Failed",
        message: err instanceof IpcError ? err.message : "Error",
      });
    }
  };

  const statusTone = (st: string) => {
    switch (st) {
      case "VERIFIED":
        return "green" as const;
      case "DISPENSED":
        return "blue" as const;
      case "PARTIAL":
        return "amber" as const;
      case "CANCELLED":
        return "red" as const;
      default:
        return "amber" as const;
    }
  };

  const columns: ColumnDef<Prescription>[] = [
    {
      key: "no",
      header: "Rx #",
      render: (rx) => (
        <div>
          <div className="font-mono text-xs font-semibold text-ink">{rx.prescriptionNo}</div>
          <div className="text-2xs text-ink-muted">{rx.prescriptionDate}</div>
        </div>
      ),
    },
    {
      key: "patient",
      header: "Patient / Customer",
      render: (rx) => (
        <div>
          <div className="font-medium text-ink">{rx.patientName}</div>
          <div className="text-2xs text-ink-muted">
            {rx.customerName ?? "Unlinked"} • Dr. {rx.prescriberName}
          </div>
        </div>
      ),
    },
    {
      key: "items",
      header: "Items",
      render: (rx) => (
        <span className="text-xs text-ink-secondary">
          {rx.items.length} line{rx.items.length === 1 ? "" : "s"}
        </span>
      ),
    },
    {
      key: "flags",
      header: "Status & Flags",
      render: (rx) => (
        <div className="flex flex-wrap gap-1">
          <Badge tone={statusTone(rx.status)}>{rx.status}</Badge>
          {rx.requiresReview && <Badge tone="amber">Needs Review</Badge>}
          {rx.isExpired && (
            <Badge tone="red">
              <AlertTriangle className="mr-1 h-3 w-3" />
              Expired
            </Badge>
          )}
        </div>
      ),
    },
    {
      key: "actions",
      header: "",
      align: "right",
      render: (rx) => (
        <div className="flex justify-end gap-1">
          <Button size="sm" variant="ghost" onClick={() => void openDetail(rx)} title="View Details">
            <Eye className="h-3.5 w-3.5" />
          </Button>
          {canVerify && rx.requiresReview && rx.status !== "CANCELLED" && (
            <Button
              size="sm"
              variant="secondary"
              onClick={() => void handleVerify(rx.id)}
              title="Verify Prescription"
            >
              <CheckCircle2 className="h-3.5 w-3.5 text-emerald-700" />
              Verify
            </Button>
          )}
          {canDispense &&
            onSendToPos &&
            rx.status !== "CANCELLED" &&
            rx.status !== "DISPENSED" && (
              <Button
                size="sm"
                onClick={() => onSendToPos(rx.id)}
                title="Dispense in POS"
              >
                <ShoppingCart className="h-3.5 w-3.5" />
                POS
              </Button>
            )}
          {canAmend && rx.status !== "CANCELLED" && (
            <Button size="sm" variant="ghost" onClick={() => openAmend(rx)} title="Amend">
              <Edit3 className="h-3.5 w-3.5" />
            </Button>
          )}
        </div>
      ),
    },
  ];

  return (
    <div className="space-y-3">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div>
          <h1 className="text-base font-semibold text-ink">Prescription Records</h1>
          <p className="text-2xs text-ink-muted">
            Offline prescription registry, pharmacist verification, audited amendments, and POS dispensing
          </p>
        </div>
        {canCreate && (
          <Button size="sm" onClick={openCreate}>
            <FilePlus2 className="h-3.5 w-3.5" />
            New Prescription
          </Button>
        )}
      </div>

      <Card className="p-2.5">
        <div className="flex flex-wrap items-center gap-2">
          <div className="min-w-[220px] flex-1">
            <Input
              placeholder="Search by Rx #, patient, customer, or doctor..."
              value={search}
              onChange={(e) => setSearch(e.target.value)}
            />
          </div>
          <Select
            value={statusFilter}
            onChange={(e) => setStatusFilter(e.target.value)}
            options={[
              { value: "", label: "All Statuses" },
              { value: "PENDING_REVIEW", label: "Pending Review" },
              { value: "VERIFIED", label: "Verified" },
              { value: "PARTIAL", label: "Partially Dispensed" },
              { value: "DISPENSED", label: "Dispensed" },
              { value: "CANCELLED", label: "Cancelled" },
            ]}
          />
        </div>
      </Card>

      {error && (
        <div className="rounded border border-red-200 bg-red-50 px-3 py-2 text-xs text-red-700">
          {error}
        </div>
      )}

      <DataTable
        columns={columns}
        rows={list}
        rowKey={(r) => r.id}
        loading={loading}
        emptyMessage="No prescription records found."
        pageSize={12}
      />

      {/* Create / Amend Prescription Modal */}
      <Dialog
        open={formOpen}
        title={amendingId ? "Amend Prescription" : "New Prescription Record"}
        subtitle="Prescriptions require pharmacist verification before dispensing"
        onClose={() => setFormOpen(false)}
        widthClass="max-w-3xl"
      >
        <form onSubmit={handleSave} className="space-y-3">
          {formErr && (
            <div className="rounded border border-red-200 bg-red-50 px-3 py-2 text-xs text-red-700">
              {formErr}
            </div>
          )}
          <div className="grid grid-cols-2 gap-2.5 sm:grid-cols-3">
            <Select
              label="Customer (Optional)"
              value={fCustomerId}
              onChange={(e) => {
                setFCustomerId(e.target.value);
                const c = customers.find((x) => x.id === e.target.value);
                if (c && !fPatientName) setFPatientName(c.name);
              }}
              options={[
                { value: "", label: "Walk-in / Unlinked" },
                ...customers
                  .filter((c) => !c.isWalkIn)
                  .map((c) => ({ value: c.id, label: `${c.name} (${c.code})` })),
              ]}
            />
            <Input
              label="Patient Name *"
              value={fPatientName}
              onChange={(e) => setFPatientName(e.target.value)}
              required
            />
            <Input
              label="Patient Age"
              value={fPatientAge}
              onChange={(e) => setFPatientAge(e.target.value)}
            />
            <Input
              label="Prescribing Doctor *"
              value={fPrescriber}
              onChange={(e) => setFPrescriber(e.target.value)}
              required
            />
            <Input
              label="Doctor Reg / License #"
              value={fLicense}
              onChange={(e) => setFLicense(e.target.value)}
            />
            <Input
              label="Expiry Date"
              type="date"
              value={fExpiry}
              onChange={(e) => setFExpiry(e.target.value)}
            />
          </div>

          <div className="space-y-2">
            <div className="flex items-center justify-between">
              <span className="text-xs font-semibold text-ink">Prescribed Items</span>
              <Button
                type="button"
                size="sm"
                variant="secondary"
                onClick={() => setFItems((p) => [...p, makeBlankItem()])}
              >
                <Plus className="h-3 w-3" />
                Add Item
              </Button>
            </div>
            <div className="max-h-56 space-y-2 overflow-y-auto pr-1">
              {fItems.map((row, idx) => (
                <div
                  key={row.key}
                  className="grid grid-cols-12 gap-1.5 rounded border border-border bg-surface-muted p-2"
                >
                  <div className="col-span-4">
                    <Select
                      label="Matched Medicine *"
                      value={row.medicineId}
                      onChange={(e) =>
                        setFItems((p) =>
                          p.map((r, i) =>
                            i === idx ? { ...r, medicineId: e.target.value } : r
                          )
                        )
                      }
                      options={medicines.map((m) => ({
                        value: m.id,
                        label: `${m.name} ${m.strength ?? ""}`.trim(),
                      }))}
                    />
                  </div>
                  <div className="col-span-2">
                    <Input
                      label="Qty *"
                      type="number"
                      min={1}
                      value={row.prescribedQty}
                      onChange={(e) =>
                        setFItems((p) =>
                          p.map((r, i) =>
                            i === idx ? { ...r, prescribedQty: e.target.value } : r
                          )
                        )
                      }
                      required
                    />
                  </div>
                  <div className="col-span-3">
                    <Input
                      label="Dosage (As Supplied)"
                      value={row.dosageInstructions}
                      onChange={(e) =>
                        setFItems((p) =>
                          p.map((r, i) =>
                            i === idx ? { ...r, dosageInstructions: e.target.value } : r
                          )
                        )
                      }
                    />
                  </div>
                  <div className="col-span-2">
                    <Input
                      label="Duration"
                      value={row.duration}
                      onChange={(e) =>
                        setFItems((p) =>
                          p.map((r, i) => (i === idx ? { ...r, duration: e.target.value } : r))
                        )
                      }
                    />
                  </div>
                  <div className="col-span-1 flex items-end justify-end">
                    {fItems.length > 1 && (
                      <Button
                        type="button"
                        size="sm"
                        variant="ghost"
                        onClick={() => setFItems((p) => p.filter((_, i) => i !== idx))}
                      >
                        <Trash2 className="h-3.5 w-3.5 text-red-600" />
                      </Button>
                    )}
                  </div>
                </div>
              ))}
            </div>
          </div>

          <Textarea
            label="Notes"
            rows={2}
            value={fNotes}
            onChange={(e) => setFNotes(e.target.value)}
          />
          {amendingId && (
            <Input
              label="Amendment Reason *"
              value={fReason}
              onChange={(e) => setFReason(e.target.value)}
              required
            />
          )}

          <div className="flex justify-end gap-2 border-t border-border pt-3">
            <Button variant="secondary" size="sm" onClick={() => setFormOpen(false)}>
              Cancel
            </Button>
            <Button type="submit" size="sm" disabled={formBusy}>
              {formBusy ? "Saving..." : amendingId ? "Save Amendment" : "Create Prescription"}
            </Button>
          </div>
        </form>
      </Dialog>

      {/* Detail Dialog */}
      <Dialog
        open={Boolean(detail)}
        title={detail ? `Prescription ${detail.prescription.prescriptionNo}` : ""}
        subtitle={
          detail
            ? `Patient: ${detail.prescription.patientName} • Dr. ${detail.prescription.prescriberName}`
            : undefined
        }
        onClose={() => setDetail(null)}
        widthClass="max-w-3xl"
      >
        {detail && (
          <div className="space-y-3 text-xs">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <div className="flex items-center gap-1.5">
                <Badge tone={statusTone(detail.prescription.status)}>
                  {detail.prescription.status}
                </Badge>
                {detail.prescription.verifiedByUsername && (
                  <span className="text-2xs text-ink-muted">
                    Verified by @{detail.prescription.verifiedByUsername}
                  </span>
                )}
              </div>
              <div className="flex items-center gap-2">
                {canVerify &&
                  detail.prescription.requiresReview &&
                  detail.prescription.status !== "CANCELLED" && (
                    <Button
                      size="sm"
                      variant="secondary"
                      onClick={() => void handleVerify(detail.prescription.id)}
                    >
                      <CheckCircle2 className="h-3.5 w-3.5 text-emerald-700" />
                      Verify Prescription
                    </Button>
                  )}
                {canDispense &&
                  onSendToPos &&
                  detail.prescription.status !== "CANCELLED" &&
                  detail.prescription.status !== "DISPENSED" && (
                    <Button
                      size="sm"
                      onClick={() => {
                        const rxId = detail.prescription.id;
                        setDetail(null);
                        onSendToPos(rxId);
                      }}
                    >
                      <ShoppingCart className="h-3.5 w-3.5" />
                      Dispense in POS
                    </Button>
                  )}
              </div>
            </div>

            <div className="overflow-auto rounded border border-border">
              <table className="w-full text-left text-2xs">
                <thead className="bg-surface-muted font-semibold text-ink-muted">
                  <tr>
                    <th className="px-2.5 py-1.5">Medicine</th>
                    <th className="px-2.5 py-1.5">Dosage / Duration</th>
                    <th className="px-2.5 py-1.5 text-right">Prescribed</th>
                    <th className="px-2.5 py-1.5 text-right">Dispensed</th>
                    <th className="px-2.5 py-1.5 text-right">Remaining</th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-border">
                  {detail.prescription.items.map((it) => (
                    <tr key={it.id}>
                      <td className="px-2.5 py-1 font-medium">
                        {it.matchedMedicineName} {it.strength ?? ""}
                      </td>
                      <td className="px-2.5 py-1 text-ink-muted">
                        {it.dosageInstructions ?? "—"} {it.duration ? `(${it.duration})` : ""}
                      </td>
                      <td className="px-2.5 py-1 text-right font-mono">{it.prescribedQty}</td>
                      <td className="px-2.5 py-1 text-right font-mono">{it.dispensedQty}</td>
                      <td className="px-2.5 py-1 text-right font-mono font-semibold">
                        {it.remainingQty}
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>

            <div className="flex items-center justify-between border-t border-border pt-2">
              <span className="font-semibold">
                Attachments ({detail.attachments.length}) • Amendments ({detail.amendments.length}) • Dispensings ({detail.dispensings.length})
              </span>
              {canAmend && (
                <label className="inline-flex cursor-pointer items-center gap-1 rounded border border-border bg-white px-2.5 py-1 text-2xs font-medium hover:bg-surface-subtle">
                  <Paperclip className="h-3 w-3" />
                  Attach Scan / PDF
                  <input
                    type="file"
                    accept="image/jpeg,image/png,image/webp,application/pdf"
                    className="hidden"
                    onChange={(e) =>
                      void handleAttachFile(detail.prescription.id, e.target.files?.[0])
                    }
                  />
                </label>
              )}
            </div>
          </div>
        )}
      </Dialog>
    </div>
  );
}
