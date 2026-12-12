import type { Medicine } from "@/types/inventory";

export interface ParsedMedicineScan {
  raw: string;
  format: "GS1" | "JSON" | "KEY_VALUE" | "BARCODE";
  barcode?: string;
  name?: string;
  brandName?: string;
  genericName?: string;
  categoryName?: string;
  dosageForm?: string;
  strength?: string;
  packSize?: number;
  stripsPerBox?: number;
  tabletsPerStrip?: number;
  batchNumber?: string;
  expiryDate?: string; // YYYY-MM-DD
  manufacturingDate?: string; // YYYY-MM-DD
  purchasePrice?: string;
  sellingPrice?: string;
  quantity?: number;
}

export interface MedicineTemplateMatch {
  source: "LOCAL_CATALOG" | "REFERENCE_CSV" | "OFFLINE_REFERENCE";
  existingMedicineId?: string;
  name: string;
  brandName?: string;
  genericName?: string;
  categoryName: string;
  dosageForm: string;
  strength: string;
  packSize: number;
  stripsPerBox?: number;
  tabletsPerStrip?: number;
  barcode?: string;
  defaultPurchasePrice: string;
  defaultSellingPrice: string;
  prescriptionType: "OTC" | "RX" | "CONTROLLED";
}

export const OFFLINE_MEDICINE_REFERENCE: Omit<MedicineTemplateMatch, "source">[] = [
  {
    name: "Panadol 500mg",
    brandName: "Panadol",
    genericName: "Paracetamol",
    categoryName: "Analgesic & Antipyretic",
    dosageForm: "Tablet",
    strength: "500mg",
    packSize: 10,
    barcode: "8901001001",
    defaultPurchasePrice: "28.00",
    defaultSellingPrice: "35.00",
    prescriptionType: "OTC",
  },
  {
    name: "Panadol Extra",
    brandName: "Panadol Extra",
    genericName: "Paracetamol + Caffeine",
    categoryName: "Analgesic & Antipyretic",
    dosageForm: "Tablet",
    strength: "500mg/65mg",
    packSize: 10,
    barcode: "8901001002",
    defaultPurchasePrice: "35.00",
    defaultSellingPrice: "45.00",
    prescriptionType: "OTC",
  },
  {
    name: "Augmentin 625mg",
    brandName: "Augmentin",
    genericName: "Co-Amoxiclav",
    categoryName: "Antibiotic",
    dosageForm: "Tablet",
    strength: "625mg",
    packSize: 6,
    barcode: "8901001003",
    defaultPurchasePrice: "290.00",
    defaultSellingPrice: "350.00",
    prescriptionType: "RX",
  },
  {
    name: "Augmentin 1g",
    brandName: "Augmentin",
    genericName: "Co-Amoxiclav",
    categoryName: "Antibiotic",
    dosageForm: "Tablet",
    strength: "1000mg",
    packSize: 6,
    barcode: "8901001004",
    defaultPurchasePrice: "410.00",
    defaultSellingPrice: "490.00",
    prescriptionType: "RX",
  },
  {
    name: "Amoxil 500mg",
    brandName: "Amoxil",
    genericName: "Amoxicillin",
    categoryName: "Antibiotic",
    dosageForm: "Capsule",
    strength: "500mg",
    packSize: 10,
    barcode: "8901001005",
    defaultPurchasePrice: "140.00",
    defaultSellingPrice: "180.00",
    prescriptionType: "RX",
  },
  {
    name: "Azomax 500mg",
    brandName: "Azomax",
    genericName: "Azithromycin",
    categoryName: "Antibiotic",
    dosageForm: "Tablet",
    strength: "500mg",
    packSize: 6,
    barcode: "8901001006",
    defaultPurchasePrice: "260.00",
    defaultSellingPrice: "320.00",
    prescriptionType: "RX",
  },
  {
    name: "Brufen 400mg",
    brandName: "Brufen",
    genericName: "Ibuprofen",
    categoryName: "NSAID / Pain Relief",
    dosageForm: "Tablet",
    strength: "400mg",
    packSize: 10,
    barcode: "8901001007",
    defaultPurchasePrice: "40.00",
    defaultSellingPrice: "55.00",
    prescriptionType: "OTC",
  },
  {
    name: "Flagyl 400mg",
    brandName: "Flagyl",
    genericName: "Metronidazole",
    categoryName: "Antibiotic / Antiprotozoal",
    dosageForm: "Tablet",
    strength: "400mg",
    packSize: 10,
    barcode: "8901001008",
    defaultPurchasePrice: "32.00",
    defaultSellingPrice: "42.00",
    prescriptionType: "RX",
  },
  {
    name: "Risek 20mg",
    brandName: "Risek",
    genericName: "Omeprazole",
    categoryName: "Gastrointestinal / PPI",
    dosageForm: "Capsule",
    strength: "20mg",
    packSize: 14,
    barcode: "8901001009",
    defaultPurchasePrice: "190.00",
    defaultSellingPrice: "240.00",
    prescriptionType: "OTC",
  },
  {
    name: "Risek 40mg",
    brandName: "Risek",
    genericName: "Omeprazole",
    categoryName: "Gastrointestinal / PPI",
    dosageForm: "Capsule",
    strength: "40mg",
    packSize: 14,
    barcode: "8901001010",
    defaultPurchasePrice: "310.00",
    defaultSellingPrice: "385.00",
    prescriptionType: "RX",
  },
  {
    name: "Disprin 300mg",
    brandName: "Disprin",
    genericName: "Aspirin",
    categoryName: "Analgesic & Antipyretic",
    dosageForm: "Tablet",
    strength: "300mg",
    packSize: 10,
    barcode: "8901001011",
    defaultPurchasePrice: "20.00",
    defaultSellingPrice: "28.00",
    prescriptionType: "OTC",
  },
  {
    name: "Calpol 120mg/5ml Syrup",
    brandName: "Calpol",
    genericName: "Paracetamol",
    categoryName: "Pediatric / Antipyretic",
    dosageForm: "Syrup",
    strength: "120mg/5ml",
    packSize: 1,
    barcode: "8901001012",
    defaultPurchasePrice: "95.00",
    defaultSellingPrice: "120.00",
    prescriptionType: "OTC",
  },
  {
    name: "Rigix 10mg",
    brandName: "Rigix",
    genericName: "Cetirizine",
    categoryName: "Antihistamine / Allergy",
    dosageForm: "Tablet",
    strength: "10mg",
    packSize: 10,
    barcode: "8901001013",
    defaultPurchasePrice: "75.00",
    defaultSellingPrice: "98.00",
    prescriptionType: "OTC",
  },
  {
    name: "Arinac 200/30mg",
    brandName: "Arinac",
    genericName: "Ibuprofen + Pseudoephedrine",
    categoryName: "Cold & Flu",
    dosageForm: "Tablet",
    strength: "200mg/30mg",
    packSize: 10,
    barcode: "8901001014",
    defaultPurchasePrice: "65.00",
    defaultSellingPrice: "85.00",
    prescriptionType: "OTC",
  },
  {
    name: "Glucophage 500mg",
    brandName: "Glucophage",
    genericName: "Metformin",
    categoryName: "Antidiabetic",
    dosageForm: "Tablet",
    strength: "500mg",
    packSize: 10,
    barcode: "8901001015",
    defaultPurchasePrice: "45.00",
    defaultSellingPrice: "60.00",
    prescriptionType: "RX",
  },
  {
    name: "Concor 5mg",
    brandName: "Concor",
    genericName: "Bisoprolol",
    categoryName: "Cardiovascular",
    dosageForm: "Tablet",
    strength: "5mg",
    packSize: 14,
    barcode: "8901001016",
    defaultPurchasePrice: "210.00",
    defaultSellingPrice: "260.00",
    prescriptionType: "RX",
  },
  {
    name: "Lipitor 20mg",
    brandName: "Lipitor",
    genericName: "Atorvastatin",
    categoryName: "Cardiovascular / Lipid",
    dosageForm: "Tablet",
    strength: "20mg",
    packSize: 10,
    barcode: "8901001017",
    defaultPurchasePrice: "350.00",
    defaultSellingPrice: "430.00",
    prescriptionType: "RX",
  },
  {
    name: "Ventolin Inhaler 100mcg",
    brandName: "Ventolin",
    genericName: "Salbutamol",
    categoryName: "Respiratory / Inhaler",
    dosageForm: "Inhaler",
    strength: "100mcg",
    packSize: 1,
    barcode: "8901001018",
    defaultPurchasePrice: "390.00",
    defaultSellingPrice: "465.00",
    prescriptionType: "RX",
  },
  {
    name: "Ciproxin 500mg",
    brandName: "Ciproxin",
    genericName: "Ciprofloxacin",
    categoryName: "Antibiotic",
    dosageForm: "Tablet",
    strength: "500mg",
    packSize: 10,
    barcode: "8901001019",
    defaultPurchasePrice: "330.00",
    defaultSellingPrice: "410.00",
    prescriptionType: "RX",
  },
  {
    name: "Voltaren 50mg",
    brandName: "Voltaren",
    genericName: "Diclofenac Sodium",
    categoryName: "NSAID / Pain Relief",
    dosageForm: "Tablet",
    strength: "50mg",
    packSize: 10,
    barcode: "8901001020",
    defaultPurchasePrice: "110.00",
    defaultSellingPrice: "145.00",
    prescriptionType: "RX",
  },
  {
    name: "Ponstan 250mg",
    brandName: "Ponstan",
    genericName: "Mefenamic Acid",
    categoryName: "NSAID / Pain Relief",
    dosageForm: "Tablet",
    strength: "250mg",
    packSize: 10,
    barcode: "8901001021",
    defaultPurchasePrice: "35.00",
    defaultSellingPrice: "48.00",
    prescriptionType: "OTC",
  },
  {
    name: "Motilium 10mg",
    brandName: "Motilium",
    genericName: "Domperidone",
    categoryName: "Gastrointestinal",
    dosageForm: "Tablet",
    strength: "10mg",
    packSize: 10,
    barcode: "8901001022",
    defaultPurchasePrice: "48.00",
    defaultSellingPrice: "62.00",
    prescriptionType: "OTC",
  },
  {
    name: "CaC-1000 Plus",
    brandName: "CaC-1000 Plus",
    genericName: "Calcium + Vitamin C + D3",
    categoryName: "Vitamins & Supplements",
    dosageForm: "Effervescent Tablet",
    strength: "1000mg",
    packSize: 10,
    barcode: "8901001023",
    defaultPurchasePrice: "195.00",
    defaultSellingPrice: "245.00",
    prescriptionType: "OTC",
  },
  {
    name: "Neurobion",
    brandName: "Neurobion",
    genericName: "Vitamin B1 + B6 + B12",
    categoryName: "Vitamins & Supplements",
    dosageForm: "Tablet",
    strength: "100mg/200mg/200mcg",
    packSize: 10,
    barcode: "8901001024",
    defaultPurchasePrice: "160.00",
    defaultSellingPrice: "205.00",
    prescriptionType: "OTC",
  },
];

function gs1DateToIso(yymmdd: string): string | undefined {
  if (!/^\d{6}$/.test(yymmdd)) return undefined;
  const yy = Number.parseInt(yymmdd.slice(0, 2), 10);
  const mm = yymmdd.slice(2, 4);
  const dd = yymmdd.slice(4, 6);
  const year = 2000 + yy;
  const monthNum = Number.parseInt(mm, 10);
  if (monthNum < 1 || monthNum > 12) return undefined;
  // GS1 allows day "00" meaning end of month
  const day =
    dd === "00"
      ? String(new Date(Date.UTC(year, monthNum, 0)).getUTCDate()).padStart(2, "0")
      : dd;
  const dayNum = Number.parseInt(day, 10);
  if (dayNum < 1 || dayNum > 31) return undefined;
  return `${year}-${mm}-${day}`;
}

function normalizeDateInput(val: unknown): string | undefined {
  if (typeof val !== "string") return undefined;
  const s = val.trim();
  if (/^\d{4}-\d{2}-\d{2}$/.test(s)) return s;
  if (/^\d{6}$/.test(s)) return gs1DateToIso(s);
  return undefined;
}

function parseGs1Payload(raw: string): ParsedMedicineScan | null {
  // Parenthesized GS1: (01)08901001001002(17)270630(10)BATCH123
  if (raw.includes("(01)") || raw.includes("(17)") || raw.includes("(10)")) {
    const out: ParsedMedicineScan = { raw, format: "GS1" };
    const re = /\((\d{2,4})\)([^()]+)/g;
    let match: RegExpExecArray | null;
    while ((match = re.exec(raw)) !== null) {
      const ai = match[1];
      const val = (match[2] ?? "").trim();
      if (ai === "01") out.barcode = val;
      if (ai === "17") out.expiryDate = gs1DateToIso(val);
      if (ai === "11") out.manufacturingDate = gs1DateToIso(val);
      if (ai === "10") out.batchNumber = val;
    }
    if (out.barcode || out.expiryDate || out.batchNumber) return out;
  }

  // Raw GS1 FNC1 / ASCII GS (\x1d) without parentheses starting with 01<14-digit GTIN>
  const stripped = raw.replace(/^\]d2|^\]C1/, "");
  if (/^01\d{14}/.test(stripped)) {
    const out: ParsedMedicineScan = { raw, format: "GS1" };
    let idx = 0;
    while (idx < stripped.length) {
      if (stripped[idx] === "\x1d") {
        idx += 1;
        continue;
      }
      const ai = stripped.slice(idx, idx + 2);
      if (ai === "01" && idx + 16 <= stripped.length) {
        out.barcode = stripped.slice(idx + 2, idx + 16);
        idx += 16;
      } else if ((ai === "17" || ai === "11") && idx + 8 <= stripped.length) {
        const d = gs1DateToIso(stripped.slice(idx + 2, idx + 8));
        if (ai === "17") out.expiryDate = d;
        else out.manufacturingDate = d;
        idx += 8;
      } else if (ai === "10" || ai === "21") {
        const nextGs = stripped.indexOf("\x1d", idx + 2);
        if (nextGs !== -1) {
          const val = stripped.slice(idx + 2, nextGs).trim();
          if (ai === "10") out.batchNumber = val;
          idx = nextGs + 1;
        } else {
          // Keyboard-wedge scanners often strip FNC1/GS (\x1d).
          // Detect embedded AI 17 (Expiry YYMMDD) or AI 11 (Mfg YYMMDD) after up to 20 chars.
          const rest = stripped.slice(idx + 2);
          let splitAt = -1;
          const maxVarLen = Math.min(20, rest.length);
          for (let pos = 1; pos <= maxVarLen; pos++) {
            const cand = rest.slice(pos);
            if (/^(17|11)\d{6}/.test(cand)) {
              const yymmdd = cand.slice(2, 8);
              const yy = Number.parseInt(yymmdd.slice(0, 2), 10);
              const mm = Number.parseInt(yymmdd.slice(2, 4), 10);
              const dd = Number.parseInt(yymmdd.slice(4, 6), 10);
              const afterDate = cand.slice(8);
              const validAfter =
                afterDate.length === 0 ||
                afterDate.startsWith("10") ||
                afterDate.startsWith("21") ||
                afterDate.startsWith("17") ||
                afterDate.startsWith("11");
              if (yy >= 20 && yy <= 50 && mm >= 1 && mm <= 12 && dd <= 31 && validAfter) {
                splitAt = pos;
                break;
              }
            }
          }
          if (splitAt !== -1) {
            const val = rest.slice(0, splitAt).trim();
            if (ai === "10") out.batchNumber = val;
            idx = idx + 2 + splitAt;
          } else {
            const val = rest.trim();
            if (ai === "10") out.batchNumber = val;
            idx = stripped.length;
          }
        }
      } else {
        break;
      }
    }
    if (out.barcode || out.expiryDate || out.batchNumber) return out;
  }

  return null;
}

export function parseMedicineScanPayload(input: string): ParsedMedicineScan {
  const raw = input.trim();
  if (!raw) {
    return { raw: "", format: "BARCODE" };
  }

  // 1. JSON QR payload
  if (raw.startsWith("{") && raw.endsWith("}")) {
    try {
      const obj = JSON.parse(raw) as Record<string, unknown>;
      const toStr = (v: unknown) =>
        typeof v === "string" || typeof v === "number" ? String(v).trim() : undefined;
      return {
        raw,
        format: "JSON",
        barcode: toStr(obj.barcode ?? obj.gtin ?? obj.ean),
        name: toStr(obj.name ?? obj.medicine ?? obj.product),
        brandName: toStr(obj.brandName ?? obj.brand),
        genericName: toStr(obj.genericName ?? obj.generic),
        categoryName: toStr(obj.category ?? obj.categoryName),
        dosageForm: toStr(obj.dosageForm ?? obj.form),
        strength: toStr(obj.strength),
        packSize: obj.packSize ? Number(obj.packSize) : undefined,
        batchNumber: toStr(obj.batch ?? obj.batchNumber ?? obj.lot),
        expiryDate: normalizeDateInput(obj.expiry ?? obj.expiryDate ?? obj.exp),
        manufacturingDate: normalizeDateInput(obj.mfg ?? obj.mfgDate ?? obj.manufacturingDate),
        purchasePrice: toStr(obj.cost ?? obj.purchasePrice),
        sellingPrice: toStr(obj.price ?? obj.sellingPrice ?? obj.mrp),
        quantity: obj.qty || obj.quantity ? Number(obj.qty ?? obj.quantity) : undefined,
      };
    } catch {
      // fall through
    }
  }

  // 2. GS1 DataMatrix / GS1-128 / GS1 QR
  const gs1 = parseGs1Payload(raw);
  if (gs1) return gs1;

  // 3. Key-value / semicolon / pipe / URL query QR
  if (raw.includes("=") && (raw.includes(";") || raw.includes("|") || raw.includes("&") || raw.includes("?"))) {
    const queryPart = raw.includes("?") ? raw.split("?").slice(1).join("?") : raw;
    const pairs = queryPart.split(/[;|&]/);
    const out: ParsedMedicineScan = { raw, format: "KEY_VALUE" };
    for (const pair of pairs) {
      const eq = pair.indexOf("=");
      if (eq <= 0) continue;
      const k = pair.slice(0, eq).trim().toLowerCase();
      const v = decodeURIComponent(pair.slice(eq + 1).trim());
      if (!v) continue;
      if (["barcode", "gtin", "ean"].includes(k)) out.barcode = v;
      else if (["name", "medicine", "med"].includes(k)) out.name = v;
      else if (["brand", "brandname"].includes(k)) out.brandName = v;
      else if (["generic", "genericname"].includes(k)) out.genericName = v;
      else if (["cat", "category"].includes(k)) out.categoryName = v;
      else if (["form", "dosageform"].includes(k)) out.dosageForm = v;
      else if (["strength"].includes(k)) out.strength = v;
      else if (["batch", "lot", "batchnumber"].includes(k)) out.batchNumber = v;
      else if (["exp", "expiry", "expirydate"].includes(k)) out.expiryDate = normalizeDateInput(v);
      else if (["mfg", "mfgdate"].includes(k)) out.manufacturingDate = normalizeDateInput(v);
      else if (["cost", "purchase", "purchaseprice"].includes(k)) out.purchasePrice = v;
      else if (["price", "mrp", "selling", "sellingprice"].includes(k)) out.sellingPrice = v;
      else if (["qty", "quantity"].includes(k)) out.quantity = Number(v);
    }
    return out;
  }

  // 4. Plain barcode / GTIN
  return {
    raw,
    format: "BARCODE",
    barcode: raw,
  };
}

export function searchOfflineMedicineTemplates(
  query: string,
  localMedicines: Medicine[]
): MedicineTemplateMatch[] {
  const q = query.trim().toLowerCase();
  if (!q) return [];

  const localMatches: MedicineTemplateMatch[] = localMedicines
    .filter(
      (m) =>
        m.name.toLowerCase().includes(q) ||
        (m.genericName ?? "").toLowerCase().includes(q) ||
        (m.barcode ?? "").toLowerCase().includes(q) ||
        m.sku.toLowerCase().includes(q)
    )
    .slice(0, 6)
    .map((m) => {
      const pack = Math.max(1, m.packSize || 1);
      return {
        source: "LOCAL_CATALOG" as const,
        existingMedicineId: m.id,
        name: m.name,
        brandName: m.brandName ?? undefined,
        genericName: m.genericName ?? undefined,
        categoryName: m.categoryName ?? "General",
        dosageForm: m.dosageForm ?? "Tablet",
        strength: m.strength ?? "",
        packSize: pack,
        stripsPerBox: m.stripsPerBox || 1,
        tabletsPerStrip: m.tabletsPerStrip || pack,
        barcode: m.barcode ?? undefined,
        defaultPurchasePrice: ((m.defaultPurchasePriceMinor * pack) / 100).toFixed(2),
        defaultSellingPrice: ((m.defaultSellingPriceMinor * pack) / 100).toFixed(2),
        prescriptionType:
          m.prescriptionType === "RX" || m.prescriptionType === "CONTROLLED"
            ? m.prescriptionType
            : "OTC",
      };
    });

  const localNames = new Set(localMatches.map((m) => m.name.toLowerCase()));
  const refMatches: MedicineTemplateMatch[] = OFFLINE_MEDICINE_REFERENCE.filter(
    (r) =>
      !localNames.has(r.name.toLowerCase()) &&
      (r.name.toLowerCase().includes(q) ||
        (r.genericName ?? "").toLowerCase().includes(q) ||
        r.categoryName.toLowerCase().includes(q) ||
        (r.barcode ?? "").toLowerCase().includes(q))
  )
    .slice(0, 6)
    .map((r) => ({ ...r, source: "OFFLINE_REFERENCE" }));

  return [...localMatches, ...refMatches];
}
