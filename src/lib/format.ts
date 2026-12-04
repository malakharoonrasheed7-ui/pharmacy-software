/**
 * Display/parse helpers for integer minor currency units.
 * All financial storage and arithmetic happens in integer minor units (e.g., paisa).
 */
export function formatMoneyMinor(
  amountMinor: number,
  symbol = "Rs.",
  minorUnit = 100
): string {
  const negative = amountMinor < 0;
  const abs = Math.abs(Math.trunc(amountMinor));
  const major = Math.floor(abs / minorUnit);
  const minor = abs % minorUnit;
  const formattedMajor = major.toLocaleString("en-US");
  const decimals = minorUnit === 100 ? minor.toString().padStart(2, "0") : String(minor);
  const formatted = minorUnit > 1 ? `${formattedMajor}.${decimals}` : formattedMajor;
  return `${negative ? "-" : ""}${symbol} ${formatted}`;
}

/**
 * Parses a decimal string (e.g. "125.50") into integer minor units (e.g. 12550) without floats.
 */
export function parseMoneyToMinor(raw: string): number | null {
  const s = raw.trim();
  if (!s) return 0;
  if (!/^\d+(\.\d{0,2})?$/.test(s)) return null;
  const [majorStr = "0", fracStr = ""] = s.split(".");
  const major = Number.parseInt(majorStr, 10);
  const minor =
    fracStr.length === 0
      ? 0
      : fracStr.length === 1
        ? Number.parseInt(fracStr, 10) * 10
        : Number.parseInt(fracStr, 10);
  return major * 100 + minor;
}

export function minorToInputString(minor: number): string {
  const abs = Math.abs(Math.trunc(minor));
  return `${Math.floor(abs / 100)}.${(abs % 100).toString().padStart(2, "0")}`;
}

/**
 * Formats an ISO timestamp or Date in the configured pharmacy timezone (default Asia/Karachi).
 */
export function formatDateTime(
  value: string | Date,
  timeZone = "Asia/Karachi"
): string {
  const date = typeof value === "string" ? new Date(value) : value;
  if (Number.isNaN(date.getTime())) return String(value);
  return new Intl.DateTimeFormat("en-PK", {
    timeZone,
    year: "numeric",
    month: "short",
    day: "2-digit",
    hour: "2-digit",
    minute: "2-digit",
    hour12: true,
  }).format(date);
}

export function formatClockTime(date: Date, timeZone = "Asia/Karachi"): string {
  return new Intl.DateTimeFormat("en-PK", {
    timeZone,
    weekday: "short",
    day: "2-digit",
    month: "short",
    year: "numeric",
    hour: "2-digit",
    minute: "2-digit",
    second: "2-digit",
    hour12: true,
  }).format(date);
}

/**
 * Formats base unit stock into Box · Strip · Unit breakdown when packSize > 1.
 */
export function formatPackBreakdown(
  totalUnits: number,
  packSize = 1,
  tabletsPerStrip = 1
): string {
  const safeUnits = Math.max(0, Math.floor(totalUnits));
  const safePack = Math.max(1, Math.floor(packSize));
  const safeStrip = Math.max(1, Math.floor(tabletsPerStrip));
  if (safePack <= 1 && safeStrip <= 1) return `${safeUnits}`;
  if (safeUnits === 0) return "0";

  const parts: string[] = [];
  let rem = safeUnits;
  if (safePack > 1) {
    const boxes = Math.floor(rem / safePack);
    if (boxes > 0) parts.push(`${boxes} Box`);
    rem = rem % safePack;
  }
  if (safeStrip > 1 && safeStrip < safePack) {
    const strips = Math.floor(rem / safeStrip);
    if (strips > 0) parts.push(`${strips} Strip`);
    rem = rem % safeStrip;
  }
  if (rem > 0) {
    parts.push(`${rem} Unit`);
  }
  return parts.length > 0 ? parts.join(" · ") : `${safeUnits}`;
}
