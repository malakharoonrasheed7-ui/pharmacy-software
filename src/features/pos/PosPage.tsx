import { useCallback, useEffect, useMemo, useRef, useState, type FormEvent } from "react";
import {
  Barcode,
  Clock,
  CreditCard,
  FileText,
  PauseCircle,
  PlayCircle,
  Plus,
  ShoppingCart,
  Trash2,
  UserPlus,
} from "lucide-react";
import { Badge } from "@/components/ui/Badge";
import { Button } from "@/components/ui/Button";
import { Card } from "@/components/ui/Card";
import { Dialog } from "@/components/ui/Dialog";
import { Input } from "@/components/ui/Input";
import { Select } from "@/components/ui/Select";
import { useToast } from "@/components/ui/Toast";
import { cn } from "@/lib/cn";
import { formatMoneyMinor, formatPackBreakdown, minorToInputString, parseMoneyToMinor } from "@/lib/format";
import { IpcError, posApi, prescriptionsApi } from "@/lib/ipc";
import type { PharmacyProfile, SessionUser } from "@/types/core";
import type {
  CashSession,
  CheckoutPaymentPayload,
  HeldSale,
  PosBatchOption,
  PosCustomer,
  PosSearchMedicine,
  ReceiptPayload,
} from "@/types/pos";
import { CashSessionsTab } from "./CashSessionsTab";
import { PaymentModal } from "./PaymentModal";
import { ReceiptPreviewDialog } from "./ReceiptPreviewDialog";
import { SalesHistoryTab } from "./SalesHistoryTab";

type PosTab = "terminal" | "history" | "sessions";

interface CartLine {
  key: string;
  medicineId: string;
  medicineName: string;
  strength: string | null;
  batchId: string;
  batchNumber: string;
  expiryDate: string;
  availableQty: number;
  unitPriceMinor: number;
  taxRateBps: number;
  packSize: number;
  tabletsPerStrip: number;
  quantity: number;
  discountMinor: number;
  discountPercent?: number;
  prescriptionItemId?: string;
}

export function PosPage({
  pharmacy,
  session,
  initialPrescriptionId,
  onClearInitialPrescription,
}: {
  pharmacy: PharmacyProfile | null;
  session: SessionUser;
  initialPrescriptionId?: string | null;
  onClearInitialPrescription?: () => void;
}) {
  const { notify } = useToast();
  const perms = useMemo(() => new Set(session.permissions), [session.permissions]);
  const canDiscount =
    perms.has("pos.discount.apply") || perms.has("pos.sale.discount");
  const canCredit = perms.has("pos.credit.authorize");
  const canHold = perms.has("pos.sale.hold") || perms.has("pos.sale.create");
  const canReturn = perms.has("pos.return.create") || perms.has("pos.refund.create");
  const canReprint = perms.has("pos.receipt.reprint") || perms.has("pos.sale.view");
  const canOpenCash = perms.has("pos.cash_session.open") || perms.has("accounting.manage");
  const canCloseCash = perms.has("pos.cash_session.close") || perms.has("accounting.manage");
  const canCreateCust = perms.has("customer.manage") || perms.has("customer.create");
  const canDispenseRx = perms.has("prescription.dispense") || perms.has("prescription.manage");
  const [activePrescriptionId, setActivePrescriptionId] = useState<string | undefined>(undefined);
  const [activePrescriptionNo, setActivePrescriptionNo] = useState<string | undefined>(undefined);
  const currencySymbol = pharmacy?.currencySymbol ?? "Rs.";
  const timezone = pharmacy?.timezone ?? "Asia/Karachi";

  const searchInputRef = useRef<HTMLInputElement | null>(null);
  const lastScanKeystrokeRef = useRef<number>(0);

  const [tab, setTab] = useState<PosTab>("terminal");
  const [searchQuery, setSearchQuery] = useState("");
  const [searchResults, setSearchResults] = useState<PosSearchMedicine[]>([]);
  const [searchError, setSearchError] = useState<string | null>(null);
  const [barcodeNotFound, setBarcodeNotFound] = useState<string | null>(null);
  const [lastScannedCode, setLastScannedCode] = useState<string | null>(null);
  const globalScanBufferRef = useRef("");
  const globalScanLastTimeRef = useRef(0);
  const [selectedBatches, setSelectedBatches] = useState<Record<string, string>>({});
  const [unitPickerTarget, setUnitPickerTarget] = useState<{
    med: PosSearchMedicine;
    batch: PosBatchOption;
  } | null>(null);
  const [pickerMode, setPickerMode] = useState<"UNIT" | "STRIP" | "BOX">("STRIP");
  const [pickerQty, setPickerQty] = useState("1");
  const [pickerDiscountPct, setPickerDiscountPct] = useState("0");

  const [customers, setCustomers] = useState<PosCustomer[]>([]);
  const [selectedCustomerId, setSelectedCustomerId] = useState("cust-walk-in");
  const [cashSessions, setCashSessions] = useState<CashSession[]>([]);
  const [activeCashSession, setActiveCashSession] = useState<CashSession | null>(null);
  const [heldSales, setHeldSales] = useState<HeldSale[]>([]);

  // Cart State
  const [cart, setCart] = useState<CartLine[]>([]);
  const [invoiceDiscountStr, setInvoiceDiscountStr] = useState("0.00");
  const [activeHeldSaleId, setActiveHeldSaleId] = useState<string | undefined>(undefined);

  // Dialogs
  const [payOpen, setPayOpen] = useState(false);
  const [checkoutErr, setCheckoutErr] = useState<string | null>(null);
  const [checkingOut, setCheckingOut] = useState(false);
  const [receipt, setReceipt] = useState<ReceiptPayload | null>(null);
  const [lastCompletedSaleId, setLastCompletedSaleId] = useState<string | null>(null);

  const [holdModalOpen, setHoldModalOpen] = useState(false);
  const [holdReference, setHoldReference] = useState("");
  const [heldListOpen, setHeldListOpen] = useState(false);

  const [quickCustOpen, setQuickCustOpen] = useState(false);
  const [qcName, setQcName] = useState("");
  const [qcPhone, setQcPhone] = useState("");
  const [qcLimit, setQcLimit] = useState("0.00");

  const fetchPosContext = useCallback(
    () =>
      Promise.all([
        posApi.listCustomers(),
        posApi.listCashSessions(),
        posApi.getActiveCashSession(),
        posApi.listHeldSales(),
        posApi.searchMedicines(searchQuery),
      ]),
    [searchQuery]
  );

  const refreshPosContext = useCallback(async () => {
    try {
      const [custs, sessions, activeCs, helds, meds] = await fetchPosContext();
      setCustomers(custs);
      setCashSessions(sessions);
      setActiveCashSession(activeCs);
      setHeldSales(helds);
      setSearchResults(meds);
      setSearchError(null);
    } catch (err) {
      setSearchError(err instanceof IpcError ? err.message : "Failed to load POS data.");
    }
  }, [fetchPosContext]);

  useEffect(() => {
    let cancelled = false;
    void fetchPosContext()
      .then(([custs, sessions, activeCs, helds, meds]) => {
        if (cancelled) return;
        setCustomers(custs);
        setCashSessions(sessions);
        setActiveCashSession(activeCs);
        setHeldSales(helds);
        setSearchResults(meds);
        setSearchError(null);
      })
      .catch((err: unknown) => {
        if (cancelled) return;
        setSearchError(err instanceof IpcError ? err.message : "Failed to load POS data.");
      });
    return () => {
      cancelled = true;
    };
  }, [fetchPosContext]);

  const commitBatchUnitsToCart = useCallback(
    (med: PosSearchMedicine, batch: PosBatchOption, unitsToAdd: number, discountPct = 0) => {
      const qtyToAdd = Math.max(1, unitsToAdd);
      const clampedPct = Math.max(0, Math.min(100, discountPct));
      setBarcodeNotFound(null);
      setCart((prev) => {
        const existingIdx = prev.findIndex((c) => c.batchId === batch.batchId);
        if (existingIdx >= 0) {
          const existing = prev[existingIdx];
          if (!existing) return prev;
          const nextQty = existing.quantity + qtyToAdd;
          if (nextQty > batch.availableQty) {
            notify({
              tone: "error",
              title: "Insufficient Batch Stock",
              message: `Only ${batch.availableQty} available in ${batch.batchNumber}.`,
            });
            return prev;
          }
          const nextPct = clampedPct > 0 ? clampedPct : (existing.discountPercent ?? 0);
          const nextDisc = Math.round((existing.unitPriceMinor * nextQty * nextPct) / 100);
          return prev.map((c, idx) =>
            idx === existingIdx
              ? { ...c, quantity: nextQty, discountPercent: nextPct, discountMinor: nextDisc }
              : c
          );
        }
        if (qtyToAdd > batch.availableQty) {
          notify({
            tone: "error",
            title: "Insufficient Batch Stock",
            message: `Only ${batch.availableQty} available in ${batch.batchNumber}.`,
          });
          return prev;
        }
        const discMinor = Math.round((batch.sellingPriceMinor * qtyToAdd * clampedPct) / 100);
        return [
          ...prev,
          {
            key: `${med.medicineId}-${batch.batchId}`,
            medicineId: med.medicineId,
            medicineName: med.name,
            strength: med.strength,
            batchId: batch.batchId,
            batchNumber: batch.batchNumber,
            expiryDate: batch.expiryDate,
            availableQty: batch.availableQty,
            unitPriceMinor: batch.sellingPriceMinor,
            taxRateBps: med.taxRateBps,
            packSize: Math.max(1, med.packSize ?? 1),
            tabletsPerStrip: Math.max(1, med.tabletsPerStrip ?? med.packSize ?? 1),
            quantity: qtyToAdd,
            discountMinor: discMinor,
            discountPercent: clampedPct,
          },
        ];
      });
    },
    [notify]
  );

  const addBatchToCart = useCallback(
    (med: PosSearchMedicine, batch: PosBatchOption) => {
      const packSize = Math.max(1, med.packSize ?? 1);
      const tabsPerStrip = Math.max(1, med.tabletsPerStrip ?? med.packSize ?? 1);
      if (packSize > 1 || tabsPerStrip > 1) {
        const canBox = batch.availableQty >= packSize;
        const canStrip = batch.availableQty >= tabsPerStrip;
        setPickerMode(
          tabsPerStrip > 1 && tabsPerStrip < packSize && canStrip
            ? "STRIP"
            : packSize > 1 && canBox
              ? "BOX"
              : canStrip && tabsPerStrip > 1
                ? "STRIP"
                : "UNIT"
        );
        setPickerQty("1");
        setPickerDiscountPct("0");
        setUnitPickerTarget({ med, batch });
        return;
      }
      commitBatchUnitsToCart(med, batch, 1, 0);
    },
    [commitBatchUnitsToCart]
  );

  // Keyboard shortcuts (F2 Search, F4 Hold, F6 Held List, F9 Checkout)
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if (tab !== "terminal") return;
      if (e.key === "F2") {
        e.preventDefault();
        searchInputRef.current?.focus();
        searchInputRef.current?.select();
      } else if (e.key === "F4" && cart.length > 0 && canHold) {
        e.preventDefault();
        setHoldReference("");
        setHoldModalOpen(true);
      } else if (e.key === "F6") {
        e.preventDefault();
        setHeldListOpen(true);
      } else if (e.key === "F9" && cart.length > 0 && !payOpen) {
        e.preventDefault();
        setCheckoutErr(null);
        setPayOpen(true);
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [tab, cart.length, canHold, payOpen]);

  const lookupAndAddBarcode = useCallback(
    async (rawCode: string) => {
      const q = rawCode.trim();
      if (!q) return false;
      setBarcodeNotFound(null);
      try {
        const med = await posApi.lookupBarcode(q);
        const firstBatch = med.eligibleBatches[0];
        if (!firstBatch) {
          notify({
            tone: "error",
            title: "Out of Sellable Stock",
            message: `${med.name} has no non-expired available batches.`,
          });
          return true;
        }
        addBatchToCart(med, firstBatch);
        setLastScannedCode(q);
        setSearchQuery("");
        return true;
      } catch {
        return false;
      }
    },
    [addBatchToCart, notify]
  );

  // Global rapid-keystroke HID barcode scanner auto-detector (works even when search box is unfocused)
  useEffect(() => {
    const onGlobalScanKey = (e: KeyboardEvent) => {
      if (tab !== "terminal" || payOpen || holdModalOpen || heldListOpen) return;
      const activeTag = (document.activeElement as HTMLElement | null)?.tagName ?? "";
      if (
        activeTag === "INPUT" ||
        activeTag === "TEXTAREA" ||
        activeTag === "SELECT"
      ) {
        return;
      }
      const now = Date.now();
      if (now - globalScanLastTimeRef.current > 65) {
        globalScanBufferRef.current = "";
      }
      globalScanLastTimeRef.current = now;

      if (e.key === "Enter") {
        const code = globalScanBufferRef.current.trim();
        globalScanBufferRef.current = "";
        if (code.length >= 4) {
          e.preventDefault();
          void lookupAndAddBarcode(code).then((matched) => {
            if (!matched) {
              setBarcodeNotFound(`No exact barcode match for '${code}'`);
            }
          });
        }
        return;
      }

      if (e.key.length === 1 && !e.ctrlKey && !e.metaKey && !e.altKey) {
        globalScanBufferRef.current += e.key;
      }
    };
    window.addEventListener("keydown", onGlobalScanKey);
    return () => window.removeEventListener("keydown", onGlobalScanKey);
  }, [heldListOpen, holdModalOpen, lookupAndAddBarcode, payOpen, tab]);

  const handleBarcodeOrSearchSubmit = async (e: FormEvent) => {
    e.preventDefault();
    const q = searchQuery.trim();
    if (!q) return;
    const matched = await lookupAndAddBarcode(q);
    if (!matched) {
      // Not an exact barcode -> keep search results visible or show feedback if zero results
      if (searchResults.length === 0) {
        setBarcodeNotFound(q);
      } else if (searchResults.length === 1 && searchResults[0]?.eligibleBatches[0]) {
        addBatchToCart(searchResults[0], searchResults[0].eligibleBatches[0]);
        setSearchQuery("");
      } else {
        setBarcodeNotFound(`No exact barcode match for '${q}'`);
      }
    }
  };

  // Cart Calculations (integer minor units, preview matching Rust backend)
  const subtotalMinor = cart.reduce(
    (acc, item) => acc + item.unitPriceMinor * item.quantity,
    0
  );
  const itemDiscountMinor = cart.reduce((acc, item) => acc + item.discountMinor, 0);
  const netAfterItemDisc = Math.max(0, subtotalMinor - itemDiscountMinor);
  const invDiscountMinor = canDiscount
    ? Math.min(netAfterItemDisc, parseMoneyToMinor(invoiceDiscountStr) ?? 0)
    : 0;
  const taxableBase = Math.max(0, netAfterItemDisc - invDiscountMinor);
  const taxMinor =
    netAfterItemDisc > 0
      ? cart.reduce((acc, item) => {
          const itemNet = Math.max(
            0,
            item.unitPriceMinor * item.quantity - item.discountMinor
          );
          const itemInvShare = Math.round(
            (invDiscountMinor * itemNet) / netAfterItemDisc
          );
          const itemTaxable = Math.max(0, itemNet - itemInvShare);
          return acc + Math.round((itemTaxable * item.taxRateBps) / 10_000);
        }, 0)
      : 0;
  const grandTotalMinor = taxableBase + taxMinor;

  useEffect(() => {
    if (!initialPrescriptionId) return;
    let cancelled = false;
    void prescriptionsApi
      .getDetail(initialPrescriptionId)
      .then(async (detail) => {
        if (cancelled) return;
        const rx = detail.prescription;
        if (rx.status === "CANCELLED" || rx.status === "DISPENSED") {
          notify({
            tone: "error",
            title: "Prescription Unavailable",
            message: `Prescription ${rx.prescriptionNo} is ${rx.status}.`,
          });
          return;
        }
        const nextLines: CartLine[] = [];
        for (const item of rx.items) {
          if (item.remainingQty <= 0) continue;
          const matches = await posApi.searchMedicines(item.matchedMedicineName);
          const med = matches.find((m) => m.medicineId === item.medicineId);
          const fefo = med?.eligibleBatches[0];
          if (!med || !fefo) {
            notify({
              tone: "error",
              title: `No Sellable Batch for ${item.matchedMedicineName}`,
              message: "Skipped item without non-expired stock.",
            });
            continue;
          }
          nextLines.push({
            key: `${med.medicineId}-${fefo.batchId}`,
            medicineId: med.medicineId,
            medicineName: med.name,
            strength: med.strength,
            batchId: fefo.batchId,
            batchNumber: fefo.batchNumber,
            expiryDate: fefo.expiryDate,
            availableQty: fefo.availableQty,
            unitPriceMinor: fefo.sellingPriceMinor,
            taxRateBps: med.taxRateBps,
            packSize: Math.max(1, med.packSize ?? 1),
            tabletsPerStrip: Math.max(1, med.tabletsPerStrip ?? med.packSize ?? 1),
            quantity: Math.min(item.remainingQty, fefo.availableQty),
            discountMinor: 0,
            prescriptionItemId: item.id,
          });
        }
        if (cancelled) return;
        if (rx.customerId) setSelectedCustomerId(rx.customerId);
        if (nextLines.length > 0) {
          setCart(nextLines);
          setActivePrescriptionId(rx.id);
          setActivePrescriptionNo(rx.prescriptionNo);
          notify({
            tone: "info",
            title: `Loaded ${rx.prescriptionNo}`,
            message: `${nextLines.length} item(s) allocated via FEFO.`,
          });
        }
      })
      .catch((err: unknown) => {
        if (cancelled) return;
        notify({
          tone: "error",
          title: "Failed to load prescription",
          message: err instanceof IpcError ? err.message : "Error",
        });
      })
      .finally(() => {
        onClearInitialPrescription?.();
      });
    return () => {
      cancelled = true;
    };
  }, [initialPrescriptionId, notify, onClearInitialPrescription]);

  const selectedCustomer =
    customers.find((c) => c.id === selectedCustomerId) ?? customers[0] ?? null;

  const handleConfirmCheckout = async (payments: CheckoutPaymentPayload[]) => {
    setCheckoutErr(null);
    setCheckingOut(true);
    try {
      const sale = await posApi.checkoutSale({
        idempotencyKey: `pos-${Date.now()}-${Math.random().toString(36).slice(2, 9)}`,
        customerId: selectedCustomerId,
        prescriptionId: activePrescriptionId,
        cashSessionId: activeCashSession?.id,
        heldSaleId: activeHeldSaleId,
        invoiceDiscountMinor: invDiscountMinor,
        items: cart.map((c) => ({
          medicineId: c.medicineId,
          batchId: c.batchId,
          quantity: c.quantity,
          discountMinor: c.discountMinor,
          prescriptionItemId: c.prescriptionItemId,
        })),
        payments,
      });
      setPayOpen(false);
      setCart([]);
      setInvoiceDiscountStr("0.00");
      setActiveHeldSaleId(undefined);
      setActivePrescriptionId(undefined);
      setActivePrescriptionNo(undefined);
      setSelectedCustomerId("cust-walk-in");
      setLastCompletedSaleId(sale.id);
      notify({
        tone: "success",
        title: "Sale Completed",
        message: `${sale.invoiceNumber} • ${formatMoneyMinor(sale.totalMinor, currencySymbol)}`,
      });
      const rec = await posApi.getReceipt(sale.id);
      setReceipt(rec);
      await refreshPosContext();
      searchInputRef.current?.focus();
    } catch (err) {
      setCheckoutErr(err instanceof IpcError ? err.message : "Checkout failed.");
    } finally {
      setCheckingOut(false);
    }
  };

  const handleHoldCart = async (e: FormEvent) => {
    e.preventDefault();
    if (holdReference.trim().length < 2) return;
    try {
      const held = await posApi.holdSale({
        holdReference: holdReference.trim(),
        customerId: selectedCustomerId,
        invoiceDiscountMinor: invDiscountMinor,
        items: cart.map((c) => ({
          medicineId: c.medicineId,
          batchId: c.batchId,
          quantity: c.quantity,
          discountMinor: c.discountMinor,
        })),
      });
      setHoldModalOpen(false);
      setCart([]);
      setInvoiceDiscountStr("0.00");
      setActiveHeldSaleId(undefined);
      notify({
        tone: "info",
        title: "Sale Held",
        message: `${held.holdNumber} — ${held.holdReference}`,
      });
      await refreshPosContext();
    } catch (err) {
      notify({
        tone: "error",
        title: "Hold Failed",
        message: err instanceof IpcError ? err.message : "Failed to hold cart.",
      });
    }
  };

  const handleResumeHeld = async (heldId: string) => {
    try {
      const resumed = await posApi.resumeHeldSale(heldId);
      const anyWarning = resumed.validatedItems.find((i) => !i.stockOk);
      if (anyWarning?.warning) {
        notify({
          tone: "error",
          title: "Stock Warning on Resumed Cart",
          message: anyWarning.warning,
        });
      }
      setCart(
        resumed.validatedItems.map((it) => ({
          key: `${it.medicineId}-${it.batchId}`,
          medicineId: it.medicineId,
          medicineName: it.medicineName,
          strength: null,
          batchId: it.batchId,
          batchNumber: it.batchNumber,
          expiryDate: it.expiryDate,
          availableQty: it.availableQty,
          unitPriceMinor: it.currentUnitPriceMinor,
          taxRateBps: it.taxRateBps,
          packSize: 1,
          tabletsPerStrip: 1,
          quantity: Math.min(it.requestedQty, Math.max(1, it.availableQty)),
          discountMinor: it.discountMinor,
        }))
      );
      setSelectedCustomerId(resumed.heldSale.customerId ?? "cust-walk-in");
      setInvoiceDiscountStr(minorToInputString(resumed.heldSale.invoiceDiscountMinor));
      setActiveHeldSaleId(resumed.heldSale.id);
      setHeldListOpen(false);
      setTab("terminal");
    } catch (err) {
      notify({
        tone: "error",
        title: "Resume Failed",
        message: err instanceof IpcError ? err.message : "Unable to resume cart.",
      });
    }
  };

  const handleCreateQuickCustomer = async (e: FormEvent) => {
    e.preventDefault();
    const limitMinor = parseMoneyToMinor(qcLimit) ?? 0;
    try {
      const cust = await posApi.createQuickCustomer(
        qcName,
        qcPhone || undefined,
        limitMinor
      );
      setQuickCustOpen(false);
      setQcName("");
      setQcPhone("");
      setQcLimit("0.00");
      await refreshPosContext();
      setSelectedCustomerId(cust.id);
      notify({ tone: "success", title: "Customer Added", message: cust.name });
    } catch (err) {
      notify({
        tone: "error",
        title: "Customer Error",
        message: err instanceof IpcError ? err.message : "Failed to create customer.",
      });
    }
  };

  return (
    <div className="flex h-full flex-col space-y-2.5">
      {/* Top POS Bar */}
      <div className="flex flex-wrap items-center justify-between gap-2 border-b border-border pb-2">
        <div className="flex items-center gap-1">
          {[
            { id: "terminal" as const, label: "Billing Terminal" },
            { id: "history" as const, label: "Sales History & Returns" },
            { id: "sessions" as const, label: `Cash Sessions (${cashSessions.length})` },
          ].map((t) => (
            <button
              key={t.id}
              type="button"
              onClick={() => setTab(t.id)}
              className={cn(
                "rounded px-2.5 py-1 text-xs font-medium transition-colors",
                tab === t.id
                  ? "bg-accent text-white"
                  : "border border-border bg-white text-ink-secondary hover:bg-surface-subtle hover:text-ink"
              )}
            >
              {t.label}
            </button>
          ))}
        </div>

        <div className="flex flex-wrap items-center gap-2">
          {activeCashSession ? (
            <>
              <Badge tone="green">
                Shift Open • Drawer{" "}
                {formatMoneyMinor(activeCashSession.expectedCashMinor, currencySymbol)}
              </Badge>
              <Button size="sm" variant="secondary" onClick={() => setTab("sessions")}>
                Close Register
              </Button>
            </>
          ) : (
            <Button size="sm" onClick={() => setTab("sessions")}>
              Open Register
            </Button>
          )}

          {canHold && (
            <Button
              size="sm"
              variant="secondary"
              onClick={() => setHeldListOpen(true)}
            >
              <Clock className="h-3.5 w-3.5" />
              Held ({heldSales.length}) [F6]
            </Button>
          )}
        </div>
      </div>

      {tab === "terminal" && (
        <div className="grid min-h-0 flex-1 grid-cols-1 gap-3 lg:grid-cols-12">
          {/* LEFT / MAIN AREA: Search, Barcode Scanner & FEFO Batch Selection */}
          <div className="flex min-h-0 flex-col space-y-2.5 lg:col-span-7">
            <Card className="p-2.5">
              <form onSubmit={handleBarcodeOrSearchSubmit} className="flex gap-2">
                <div className="relative flex-1">
                  <Barcode className="pointer-events-none absolute left-2.5 top-2 h-4 w-4 text-ink-muted" />
                  <input
                    ref={searchInputRef}
                    type="text"
                    value={searchQuery}
                    onChange={(e) => {
                      lastScanKeystrokeRef.current = Date.now();
                      setSearchQuery(e.target.value);
                      if (barcodeNotFound) setBarcodeNotFound(null);
                    }}
                    placeholder="Scan barcode or search medicine / generic / SKU [F2]..."
                    className="h-8 w-full rounded border border-border bg-surface-muted pl-8 pr-3 text-xs text-ink placeholder:text-ink-muted focus:border-accent focus:bg-white focus:outline-none focus:ring-2 focus:ring-accent/20"
                    autoFocus
                  />
                </div>
                <Button type="submit" size="sm" variant="secondary">
                  Lookup / Add
                </Button>
                <Badge tone="green" className="hidden sm:inline-flex">
                  {lastScannedCode ? `Scanned: ${lastScannedCode}` : "Scanner: Auto-Detect"}
                </Badge>
              </form>

              {barcodeNotFound && (
                <div className="mt-2 rounded border border-amber-200 bg-amber-50 px-2.5 py-1 text-2xs text-amber-800">
                  {barcodeNotFound} — showing partial text matches below.
                </div>
              )}
              {searchError && (
                <div className="mt-2 rounded border border-red-200 bg-red-50 px-2.5 py-1 text-2xs text-red-700">
                  {searchError}
                </div>
              )}
            </Card>

            <Card className="min-h-0 flex-1 overflow-y-auto">
              <table className="w-full border-collapse text-left text-xs">
                <thead className="sticky top-0 bg-surface-muted text-2xs font-semibold uppercase text-ink-muted">
                  <tr className="border-b border-border">
                    <th className="px-3 py-2">Medicine</th>
                    <th className="px-3 py-2">Batch (FEFO)</th>
                    <th className="px-3 py-2 text-right">Stock</th>
                    <th className="px-3 py-2 text-right">Price</th>
                    <th className="px-3 py-2 text-right">Add</th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-border">
                  {searchResults.length === 0 ? (
                    <tr>
                      <td
                        colSpan={5}
                        className="px-4 py-8 text-center text-xs text-ink-muted"
                      >
                        No active medicines found.
                      </td>
                    </tr>
                  ) : (
                    searchResults.map((med) => {
                      const chosenBatchId =
                        selectedBatches[med.medicineId] ??
                        med.eligibleBatches[0]?.batchId ??
                        "";
                      const chosenBatch =
                        med.eligibleBatches.find((b) => b.batchId === chosenBatchId) ??
                        med.eligibleBatches[0] ??
                        null;
                      return (
                        <tr key={med.medicineId} className="hover:bg-surface-muted/60">
                          <td className="px-3 py-1.5">
                            <div className="font-medium text-ink">
                              {med.name}{" "}
                              {med.strength && (
                                <span className="text-ink-secondary">{med.strength}</span>
                              )}
                            </div>
                            <div className="text-2xs text-ink-muted">
                              {med.genericName ?? "—"} • {med.sku}
                              {med.barcode ? ` • ${med.barcode}` : ""}
                              {med.rackLocation ? (
                                <span className="ml-1.5 inline-flex items-center rounded bg-blue-50 px-1.5 py-0.5 text-[10px] font-semibold text-blue-700 border border-blue-200">
                                  {med.rackLocation}
                                </span>
                              ) : null}
                            </div>
                          </td>
                          <td className="px-3 py-1.5">
                            {med.eligibleBatches.length === 0 ? (
                              <Badge tone="red">No Sellable Batch</Badge>
                            ) : (
                              <select
                                aria-label={`Batch for ${med.name}`}
                                value={chosenBatch?.batchId ?? ""}
                                onChange={(e) =>
                                  setSelectedBatches((prev) => ({
                                    ...prev,
                                    [med.medicineId]: e.target.value,
                                  }))
                                }
                                className="h-8 max-w-[200px] rounded border border-border bg-white px-2 py-0 font-mono text-xs leading-normal text-ink"
                              >
                                {med.eligibleBatches.map((b) => (
                                  <option key={b.batchId} value={b.batchId}>
                                    {b.isFefoRecommended ? "★ " : ""}
                                    {b.batchNumber} • {b.expiryDate} ({b.availableQty})
                                  </option>
                                ))}
                              </select>
                            )}
                          </td>
                          <td className="px-3 py-1.5 text-right font-mono">
                            <div>{chosenBatch ? chosenBatch.availableQty : 0}</div>
                            {chosenBatch && (med.packSize ?? 1) > 1 && (
                              <div className="font-sans text-[10px] text-ink-muted">
                                {formatPackBreakdown(
                                  chosenBatch.availableQty,
                                  med.packSize ?? 1,
                                  med.tabletsPerStrip ?? med.packSize ?? 1
                                )}
                              </div>
                            )}
                          </td>
                          <td className="px-3 py-1.5 text-right font-mono">
                            {(() => {
                              const unitMinor = chosenBatch
                                ? chosenBatch.sellingPriceMinor
                                : med.defaultSellingPriceMinor;
                              const pack = Math.max(1, med.packSize ?? 1);
                              return (
                                <>
                                  <div>
                                    {formatMoneyMinor(unitMinor * pack, currencySymbol)}
                                  </div>
                                  {pack > 1 && (
                                    <div className="font-sans text-[10px] text-ink-muted">
                                      Box ({pack}) · {formatMoneyMinor(unitMinor, currencySymbol)}/unit
                                    </div>
                                  )}
                                </>
                              );
                            })()}
                          </td>
                          <td className="px-3 py-1.5 text-right">
                            <Button
                              size="sm"
                              disabled={!chosenBatch}
                              onClick={() =>
                                chosenBatch && addBatchToCart(med, chosenBatch)
                              }
                            >
                              <Plus className="h-3 w-3" />
                              Add
                            </Button>
                          </td>
                        </tr>
                      );
                    })
                  )}
                </tbody>
              </table>
            </Card>
          </div>

          {/* RIGHT / CART AREA */}
          <div className="flex min-h-0 flex-col space-y-2.5 lg:col-span-5">
            <Card className="p-2.5">
              <div className="flex items-end gap-2">
                <div className="flex-1">
                  <Select
                    label="Customer"
                    value={selectedCustomerId}
                    onChange={(e) => setSelectedCustomerId(e.target.value)}
                    options={customers.map((c) => ({
                      value: c.id,
                      label: c.isWalkIn
                        ? c.name
                        : `${c.name}${c.phone ? ` (${c.phone})` : ""} — Bal ${formatMoneyMinor(c.currentBalanceMinor, currencySymbol)}`,
                    }))}
                  />
                </div>
                {canCreateCust && (
                  <Button
                    variant="secondary"
                    size="sm"
                    onClick={() => setQuickCustOpen(true)}
                    title="Quick Add Customer"
                  >
                    <UserPlus className="h-3.5 w-3.5" />
                  </Button>
                )}
              </div>
            </Card>

            <Card className="flex min-h-0 flex-1 flex-col">
              <div className="flex items-center justify-between border-b border-border px-3 py-2">
                <span className="inline-flex items-center gap-1.5 text-xs font-semibold text-ink">
                  <ShoppingCart className="h-3.5 w-3.5" />
                  Cart ({cart.length} line{cart.length === 1 ? "" : "s"})
                </span>
                <div className="flex items-center gap-1">
                  {activePrescriptionNo && canDispenseRx && (
                    <Badge tone="blue">
                      <FileText className="mr-1 h-3 w-3" />
                      {activePrescriptionNo}
                    </Badge>
                  )}
                  {activeHeldSaleId && <Badge tone="amber">Resumed Cart</Badge>}
                </div>
              </div>

              <div className="min-h-0 flex-1 divide-y divide-border overflow-y-auto">
                {cart.length === 0 ? (
                  <div className="px-4 py-10 text-center text-xs text-ink-muted">
                    Scan a barcode or select a medicine on the left to build a bill.
                  </div>
                ) : (
                  cart.map((line) => (
                    <div key={line.key} className="space-y-1 px-3 py-2 text-xs">
                      <div className="flex items-start justify-between gap-2">
                        <div className="min-w-0">
                          <div className="truncate font-medium text-ink">
                            {line.medicineName} {line.strength ?? ""}
                          </div>
                          <div className="font-mono text-2xs text-ink-muted">
                            Lot {line.batchNumber} • Exp {line.expiryDate} (Max {line.availableQty})
                          </div>
                        </div>
                        <button
                          type="button"
                          onClick={() =>
                            setCart((prev) => prev.filter((c) => c.key !== line.key))
                          }
                          className="rounded p-1 text-ink-muted hover:bg-red-50 hover:text-red-700"
                          aria-label={`Remove ${line.medicineName}`}
                        >
                          <Trash2 className="h-3.5 w-3.5" />
                        </button>
                      </div>

                      <div className="flex items-center justify-between gap-2">
                        <div className="flex items-center gap-1">
                          <button
                            type="button"
                            onClick={() =>
                              setCart((prev) =>
                                prev.map((c) => {
                                  if (c.key !== line.key) return c;
                                  const q = Math.max(1, c.quantity - 1);
                                  const pct = c.discountPercent ?? 0;
                                  return {
                                    ...c,
                                    quantity: q,
                                    discountMinor: Math.round((c.unitPriceMinor * q * pct) / 100),
                                  };
                                })
                              )
                            }
                            className="h-6 w-6 rounded border border-border bg-white text-xs hover:bg-surface-subtle"
                          >
                            -
                          </button>
                          <input
                            type="number"
                            min={1}
                            max={line.availableQty}
                            value={line.quantity}
                            onChange={(e) => {
                              const nextQty = Math.max(
                                1,
                                Math.min(
                                  line.availableQty,
                                  Number.parseInt(e.target.value, 10) || 1
                                )
                              );
                              setCart((prev) =>
                                prev.map((c) => {
                                  if (c.key !== line.key) return c;
                                  const pct = c.discountPercent ?? 0;
                                  return {
                                    ...c,
                                    quantity: nextQty,
                                    discountMinor: Math.round(
                                      (c.unitPriceMinor * nextQty * pct) / 100
                                    ),
                                  };
                                })
                              );
                            }}
                            className="h-6 w-12 rounded border border-border text-center font-mono text-xs"
                          />
                          <button
                            type="button"
                            onClick={() =>
                              setCart((prev) =>
                                prev.map((c) => {
                                  if (c.key !== line.key) return c;
                                  const q = Math.min(line.availableQty, c.quantity + 1);
                                  const pct = c.discountPercent ?? 0;
                                  return {
                                    ...c,
                                    quantity: q,
                                    discountMinor: Math.round((c.unitPriceMinor * q * pct) / 100),
                                  };
                                })
                              )
                            }
                            className="h-6 w-6 rounded border border-border bg-white text-xs hover:bg-surface-subtle"
                          >
                            +
                          </button>
                          {[
                            ...(line.tabletsPerStrip > 1 && line.tabletsPerStrip < line.packSize
                              ? [{ label: `+Strip(${line.tabletsPerStrip})`, delta: line.tabletsPerStrip, title: `Add 1 Strip (${line.tabletsPerStrip} units)` }]
                              : []),
                            ...(line.packSize > 1
                              ? [{ label: `+Box(${line.packSize})`, delta: line.packSize, title: `Add 1 Box (${line.packSize} units)` }]
                              : []),
                          ].map((btn) => (
                            <button
                              key={btn.label}
                              type="button"
                              onClick={() =>
                                setCart((prev) =>
                                  prev.map((c) => {
                                    if (c.key !== line.key) return c;
                                    const q = Math.min(line.availableQty, c.quantity + btn.delta);
                                    const pct = c.discountPercent ?? 0;
                                    return {
                                      ...c,
                                      quantity: q,
                                      discountMinor: Math.round(
                                        (c.unitPriceMinor * q * pct) / 100
                                      ),
                                    };
                                  })
                                )
                              }
                              className="h-6 rounded border border-border bg-surface-muted px-1.5 text-[10px] font-medium text-ink-secondary hover:bg-surface-subtle hover:text-ink"
                              title={btn.title}
                            >
                              {btn.label}
                            </button>
                          ))}
                          <span className="ml-1 font-mono text-2xs text-ink-muted">
                            × {formatMoneyMinor(line.unitPriceMinor, currencySymbol)}
                          </span>
                        </div>

                        <div className="text-right font-mono">
                          {line.discountMinor > 0 && (
                            <div className="text-[10px] text-ink-muted line-through">
                              {formatMoneyMinor(
                                line.unitPriceMinor * line.quantity,
                                currencySymbol
                              )}
                            </div>
                          )}
                          <div className="font-semibold text-ink">
                            {formatMoneyMinor(
                              line.unitPriceMinor * line.quantity - line.discountMinor,
                              currencySymbol
                            )}
                          </div>
                        </div>
                      </div>
                      {canDiscount && (
                        <div className="mt-1.5 flex flex-wrap items-center justify-between gap-1.5 border-t border-border/60 pt-1 text-[11px]">
                          <span className="text-ink-muted">Discount %:</span>
                          <div className="flex items-center gap-1">
                            {[0, 5, 10].map((pct) => {
                              const active = (line.discountPercent ?? 0) === pct;
                              return (
                                <button
                                  key={pct}
                                  type="button"
                                  onClick={() =>
                                    setCart((prev) =>
                                      prev.map((c) =>
                                        c.key === line.key
                                          ? {
                                              ...c,
                                              discountPercent: pct,
                                              discountMinor: Math.round(
                                                (c.unitPriceMinor * c.quantity * pct) / 100
                                              ),
                                            }
                                          : c
                                      )
                                    )
                                  }
                                  className={`rounded border px-1.5 py-0.5 font-mono text-[10px] font-medium ${
                                    active
                                      ? "border-accent bg-accent text-white"
                                      : "border-border bg-white text-ink-secondary hover:bg-surface-subtle"
                                  }`}
                                >
                                  {pct}%
                                </button>
                              );
                            })}
                            <input
                              type="number"
                              min={0}
                              max={100}
                              step="0.5"
                              aria-label={`Discount percent for ${line.medicineName}`}
                              value={line.discountPercent ?? 0}
                              onChange={(e) => {
                                const pct = Math.max(
                                  0,
                                  Math.min(100, Number.parseFloat(e.target.value) || 0)
                                );
                                setCart((prev) =>
                                  prev.map((c) =>
                                    c.key === line.key
                                      ? {
                                          ...c,
                                          discountPercent: pct,
                                          discountMinor: Math.round(
                                            (c.unitPriceMinor * c.quantity * pct) / 100
                                          ),
                                        }
                                      : c
                                  )
                                );
                              }}
                              className="h-5 w-12 rounded border border-border bg-white px-1 text-right font-mono text-[10px]"
                            />
                            <span className="text-[10px] text-ink-muted">%</span>
                          </div>
                        </div>
                      )}
                    </div>
                  ))
                )}
              </div>

              <div className="space-y-2 border-t border-border bg-surface-muted p-3 text-xs">
                <div className="flex justify-between">
                  <span className="text-ink-secondary">Original Subtotal</span>
                  <span
                    className={`font-mono ${
                      itemDiscountMinor > 0 ? "text-ink-muted line-through" : ""
                    }`}
                  >
                    {formatMoneyMinor(subtotalMinor, currencySymbol)}
                  </span>
                </div>
                {itemDiscountMinor > 0 && (
                  <div className="flex justify-between text-emerald-700">
                    <span>After Medicine Discount</span>
                    <span className="font-mono font-semibold">
                      {formatMoneyMinor(netAfterItemDisc, currencySymbol)}
                    </span>
                  </div>
                )}
                {canDiscount && (
                  <>
                    <div className="flex items-center justify-between gap-2">
                      <span className="text-ink-secondary">Apply Bill Discount %</span>
                      <div className="flex items-center gap-1">
                        {[0, 5, 10].map((pct) => (
                          <button
                            key={pct}
                            type="button"
                            onClick={() => {
                              setInvoiceDiscountStr("0.00");
                              setCart((prev) =>
                                prev.map((c) => ({
                                  ...c,
                                  discountPercent: pct,
                                  discountMinor: Math.round(
                                    (c.unitPriceMinor * c.quantity * pct) / 100
                                  ),
                                }))
                              );
                            }}
                            className="rounded border border-border bg-white px-2 py-0.5 font-mono text-[11px] font-medium text-ink-secondary hover:border-accent hover:text-accent"
                          >
                            {pct}%
                          </button>
                        ))}
                      </div>
                    </div>
                    <div className="flex items-center justify-between gap-2">
                      <span className="text-ink-secondary">Extra Discount ({currencySymbol})</span>
                      <input
                        type="text"
                        value={invoiceDiscountStr}
                        onChange={(e) => setInvoiceDiscountStr(e.target.value)}
                        className="h-6 w-24 rounded border border-border bg-white px-2 text-right font-mono text-xs"
                      />
                    </div>
                  </>
                )}
                {taxMinor > 0 && (
                  <div className="flex justify-between">
                    <span className="text-ink-secondary">Tax</span>
                    <span className="font-mono">
                      {formatMoneyMinor(taxMinor, currencySymbol)}
                    </span>
                  </div>
                )}
                <div className="flex justify-between border-t border-border pt-1.5 text-sm font-bold text-ink">
                  <span>Grand Total</span>
                  <span className="font-mono">
                    {formatMoneyMinor(grandTotalMinor, currencySymbol)}
                  </span>
                </div>

                <div className="grid grid-cols-3 gap-2 pt-1">
                  {canHold && (
                    <Button
                      variant="secondary"
                      disabled={cart.length === 0}
                      onClick={() => {
                        setHoldReference("");
                        setHoldModalOpen(true);
                      }}
                    >
                      <PauseCircle className="h-3.5 w-3.5" />
                      Hold [F4]
                    </Button>
                  )}
                  <Button
                    className={canHold ? "col-span-2" : "col-span-3"}
                    disabled={cart.length === 0}
                    onClick={() => {
                      setCheckoutErr(null);
                      setPayOpen(true);
                    }}
                  >
                    <CreditCard className="h-3.5 w-3.5" />
                    Pay & Checkout [F9]
                  </Button>
                </div>
              </div>
            </Card>
          </div>
        </div>
      )}

      {tab === "history" && (
        <SalesHistoryTab
          currencySymbol={currencySymbol}
          canReturn={canReturn}
          canReprint={canReprint}
          onSaleChanged={refreshPosContext}
        />
      )}

      {tab === "sessions" && (
        <CashSessionsTab
          sessions={cashSessions}
          activeSession={activeCashSession}
          currencySymbol={currencySymbol}
          timezone={timezone}
          canOpen={canOpenCash}
          canClose={canCloseCash}
          onChanged={refreshPosContext}
        />
      )}

      {payOpen && (
        <PaymentModal
          open={payOpen}
          totalMinor={grandTotalMinor}
          currencySymbol={currencySymbol}
          customer={selectedCustomer}
          canCredit={canCredit}
          submitting={checkingOut}
          error={checkoutErr}
          onClose={() => setPayOpen(false)}
          onConfirm={handleConfirmCheckout}
        />
      )}

      <ReceiptPreviewDialog
        open={Boolean(receipt)}
        saleId={lastCompletedSaleId}
        receipt={receipt}
        onChangeFormat={(fmt) => {
          if (!lastCompletedSaleId) return;
          void posApi.getReceipt(lastCompletedSaleId, fmt).then(setReceipt);
        }}
        onClose={() => setReceipt(null)}
      />

      {/* Hold Cart Modal */}
      <Dialog
        open={holdModalOpen}
        title="Hold Current Sale"
        subtitle="Does not deduct stock until resumed and checked out"
        onClose={() => setHoldModalOpen(false)}
      >
        <form onSubmit={handleHoldCart} className="space-y-3">
          <Input
            label="Hold Reference *"
            placeholder="e.g. Counter 2 - Mr. Bilal"
            value={holdReference}
            onChange={(e) => setHoldReference(e.target.value)}
            required
            autoFocus
          />
          <div className="flex justify-end gap-2 border-t border-border pt-3">
            <Button variant="secondary" size="sm" onClick={() => setHoldModalOpen(false)}>
              Cancel
            </Button>
            <Button type="submit" size="sm">
              Hold Cart
            </Button>
          </div>
        </form>
      </Dialog>

      {/* Held Sales List Modal */}
      <Dialog
        open={heldListOpen}
        title={`Held Sales (${heldSales.length})`}
        onClose={() => setHeldListOpen(false)}
        widthClass="max-w-lg"
      >
        <div className="max-h-72 space-y-2 overflow-y-auto text-xs">
          {heldSales.length === 0 ? (
            <div className="py-6 text-center text-ink-muted">No held sales waiting.</div>
          ) : (
            heldSales.map((h) => (
              <div
                key={h.id}
                className="flex items-center justify-between rounded border border-border p-2.5"
              >
                <div>
                  <div className="font-medium">
                    <span className="font-mono text-2xs text-ink-muted">
                      {h.holdNumber}
                    </span>{" "}
                    • {h.holdReference}
                  </div>
                  <div className="text-2xs text-ink-muted">
                    {h.customerName} • {h.items.length} item(s) • @{h.cashierUsername}
                  </div>
                </div>
                <div className="flex items-center gap-1">
                  <Button size="sm" onClick={() => void handleResumeHeld(h.id)}>
                    <PlayCircle className="h-3.5 w-3.5" />
                    Resume
                  </Button>
                  <Button
                    size="sm"
                    variant="ghost"
                    onClick={() =>
                      void posApi
                        .cancelHeldSale(h.id, "Cancelled by cashier")
                        .then(refreshPosContext)
                    }
                  >
                    <Trash2 className="h-3.5 w-3.5 text-red-600" />
                  </Button>
                </div>
              </div>
            ))
          )}
        </div>
      </Dialog>

      {/* Pack / Strip / Unit Picker Modal on Add to Cart */}
      <Dialog
        open={unitPickerTarget !== null}
        title={unitPickerTarget ? `Select Quantity — ${unitPickerTarget.med.name}` : "Select Quantity"}
        subtitle={
          unitPickerTarget
            ? `Batch ${unitPickerTarget.batch.batchNumber} • Available: ${formatPackBreakdown(
                unitPickerTarget.batch.availableQty,
                Math.max(1, unitPickerTarget.med.packSize ?? 1),
                Math.max(1, unitPickerTarget.med.tabletsPerStrip ?? unitPickerTarget.med.packSize ?? 1)
              )}`
            : undefined
        }
        onClose={() => setUnitPickerTarget(null)}
      >
        {unitPickerTarget && (() => {
          const { med, batch } = unitPickerTarget;
          const packSize = Math.max(1, med.packSize ?? 1);
          const tabsPerStrip = Math.max(1, med.tabletsPerStrip ?? med.packSize ?? 1);
          const qtyNum = Math.max(1, Number.parseInt(pickerQty, 10) || 1);
          const mult = pickerMode === "BOX" ? packSize : pickerMode === "STRIP" ? tabsPerStrip : 1;
          const totalUnits = qtyNum * mult;
          const totalMinor = totalUnits * batch.sellingPriceMinor;
          const pctNum = Math.max(0, Math.min(100, Number.parseFloat(pickerDiscountPct) || 0));
          const discMinor = Math.round((totalMinor * pctNum) / 100);
          const finalMinor = totalMinor - discMinor;
          const exceedsStock = totalUnits > batch.availableQty;
          const formLower = (med.dosageForm ?? "").toLowerCase();
          const itemWord = formLower.includes("cap")
            ? "Capsule"
            : formLower.includes("tab") || formLower === ""
              ? "Tablet"
              : "Piece";
          const itemWordPlural = `${itemWord}s`;
          const showStripOption = tabsPerStrip > 1;

          return (
            <form
              onSubmit={(e) => {
                e.preventDefault();
                if (exceedsStock) return;
                commitBatchUnitsToCart(med, batch, totalUnits, pctNum);
                setUnitPickerTarget(null);
              }}
              className="space-y-3 text-xs"
            >
              <div className={`grid grid-cols-1 gap-2 ${showStripOption ? "sm:grid-cols-3" : "sm:grid-cols-2"}`}>
                {packSize > 1 && (
                  <button
                    type="button"
                    onClick={() => setPickerMode("BOX")}
                    className={`rounded border p-2.5 text-left transition ${
                      pickerMode === "BOX"
                        ? "border-accent bg-accent/10 ring-1 ring-accent"
                        : "border-border bg-white hover:border-accent/60"
                    }`}
                  >
                    <div className="font-semibold text-ink">Full Box</div>
                    <div className="text-[11px] text-ink-muted">{packSize} {itemWordPlural}</div>
                    <div className="mt-1 font-mono font-semibold text-accent">
                      {formatMoneyMinor(packSize * batch.sellingPriceMinor, currencySymbol)}
                    </div>
                  </button>
                )}
                {showStripOption && (
                  <button
                    type="button"
                    onClick={() => setPickerMode("STRIP")}
                    className={`rounded border p-2.5 text-left transition ${
                      pickerMode === "STRIP"
                        ? "border-accent bg-accent/10 ring-1 ring-accent"
                        : "border-border bg-white hover:border-accent/60"
                    }`}
                  >
                    <div className="font-semibold text-ink">1 Strip</div>
                    <div className="text-[11px] text-ink-muted">{tabsPerStrip} {itemWordPlural}</div>
                    <div className="mt-1 font-mono font-semibold text-accent">
                      {formatMoneyMinor(tabsPerStrip * batch.sellingPriceMinor, currencySymbol)}
                    </div>
                  </button>
                )}
                <button
                  type="button"
                  onClick={() => setPickerMode("UNIT")}
                  className={`rounded border p-2.5 text-left transition ${
                    pickerMode === "UNIT"
                      ? "border-accent bg-accent/10 ring-1 ring-accent"
                      : "border-border bg-white hover:border-accent/60"
                  }`}
                >
                  <div className="font-semibold text-ink">1 {itemWord}</div>
                  <div className="text-[11px] text-ink-muted">Single {itemWord}</div>
                  <div className="mt-1 font-mono font-semibold text-accent">
                    {formatMoneyMinor(batch.sellingPriceMinor, currencySymbol)}
                  </div>
                </button>
              </div>

              <div className="grid grid-cols-2 items-end gap-3">
                <Input
                  label={
                    pickerMode === "BOX"
                      ? "How many Boxes?"
                      : pickerMode === "STRIP"
                        ? "How many Strips?"
                        : `How many ${itemWordPlural}?`
                  }
                  type="number"
                  min={1}
                  value={pickerQty}
                  onChange={(e) => setPickerQty(e.target.value)}
                  autoFocus
                />
                <div className="rounded border border-border bg-surface-muted px-3 py-2 text-right">
                  <div className="text-[11px] text-ink-muted">
                    Total: <span className="font-mono font-semibold text-ink">{totalUnits}</span>{" "}
                    {totalUnits === 1 ? itemWord : itemWordPlural}
                  </div>
                  {pctNum > 0 && (
                    <div className="font-mono text-[11px] text-ink-muted line-through">
                      {formatMoneyMinor(totalMinor, currencySymbol)}
                    </div>
                  )}
                  <div className="font-mono text-sm font-bold text-ink">
                    {formatMoneyMinor(finalMinor, currencySymbol)}
                    {pctNum > 0 && (
                      <span className="ml-1 text-[11px] font-semibold text-emerald-600">
                        (-{pctNum}%)
                      </span>
                    )}
                  </div>
                </div>
              </div>

              {canDiscount && (
                <div className="flex flex-wrap items-center justify-between gap-2 rounded border border-border bg-white px-3 py-2">
                  <span className="font-medium text-ink">Discount on this medicine:</span>
                  <div className="flex items-center gap-1.5">
                    {[0, 5, 10].map((pct) => (
                      <button
                        key={pct}
                        type="button"
                        onClick={() => setPickerDiscountPct(String(pct))}
                        className={`rounded border px-2 py-0.5 font-mono text-xs font-medium ${
                          pctNum === pct
                            ? "border-accent bg-accent text-white"
                            : "border-border bg-surface-muted text-ink-secondary hover:text-ink"
                        }`}
                      >
                        {pct}%
                      </button>
                    ))}
                    <input
                      type="number"
                      min={0}
                      max={100}
                      step="0.5"
                      value={pickerDiscountPct}
                      onChange={(e) => setPickerDiscountPct(e.target.value)}
                      className="h-6 w-14 rounded border border-border px-1.5 text-right font-mono text-xs"
                    />
                    <span className="text-ink-muted">%</span>
                  </div>
                </div>
              )}

              {exceedsStock && (
                <div className="rounded border border-red-200 bg-red-50 px-2.5 py-1.5 text-xs text-red-700">
                  Only {batch.availableQty} {batch.availableQty === 1 ? itemWord : itemWordPlural} available in stock (you selected {totalUnits}).
                </div>
              )}

              <div className="flex justify-end gap-2 border-t border-border pt-2">
                <Button type="button" variant="secondary" size="sm" onClick={() => setUnitPickerTarget(null)}>
                  Cancel
                </Button>
                <Button type="submit" size="sm" disabled={exceedsStock}>
                  Add to Cart
                </Button>
              </div>
            </form>
          );
        })()}
      </Dialog>

      {/* Quick Customer Modal */}
      <Dialog
        open={quickCustOpen}
        title="Quick Add Customer"
        onClose={() => setQuickCustOpen(false)}
      >
        <form onSubmit={handleCreateQuickCustomer} className="space-y-3">
          <Input
            label="Customer Name *"
            value={qcName}
            onChange={(e) => setQcName(e.target.value)}
            required
            autoFocus
          />
          <Input
            label="Phone Number"
            value={qcPhone}
            onChange={(e) => setQcPhone(e.target.value)}
          />
          <Input
            label={`Credit Limit (${currencySymbol})`}
            value={qcLimit}
            onChange={(e) => setQcLimit(e.target.value)}
          />
          <div className="flex justify-end gap-2 border-t border-border pt-3">
            <Button variant="secondary" size="sm" onClick={() => setQuickCustOpen(false)}>
              Cancel
            </Button>
            <Button type="submit" size="sm">
              Save Customer
            </Button>
          </div>
        </form>
      </Dialog>
    </div>
  );
}
