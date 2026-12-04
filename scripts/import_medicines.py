#!/usr/bin/env python3
"""
PharmaDesk Token-Safe Streaming Medicine Importer.

Streams CSV medicine files in batches, normalizes and validates fields,
deduplicates without merging different strengths or dosage forms, and
inserts into the existing PharmaDesk SQLite `medicines` catalog.
"""

import argparse
import csv
import hashlib
import json
import os
import re
import sqlite3
import sys
import uuid
from datetime import datetime, timezone

DOSAGE_FORMS = [
    "Tablet", "Capsule", "Injection", "Syrup", "Suspension", "Drops",
    "Cream", "Ointment", "Gel", "Inhaler", "Powder", "Solution", "Spray",
    "Suppository", "Lotion", "Patch", "Granules", "Sachet", "Liquid",
    "Infusion", "Respules", "Rotacap", "Nebuliser", "Wash", "Shampoo",
]

STRENGTH_RE = re.compile(
    r"\b(\d+(?:\.\d+)?(?:\s*/\s*\d+(?:\.\d+)?)?\s*(?:mg|mcg|g|kg|ml|l|iu|%|w/v|w/w|v/v)(?:\s*/\s*\d*\s*(?:mg|mcg|g|ml|l))?)\b",
    re.IGNORECASE,
)
DOSAGE_RE = re.compile(
    r"\b(" + "|".join(DOSAGE_FORMS) + r")s?\b",
    re.IGNORECASE,
)
PACK_SIZE_RE = re.compile(r"(\d+)\s*(?:Tablet|Capsule|ml|g|Unit|Strip|Vial|Ampoule|Sachet)", re.IGNORECASE)
DISEASE_COUNT_RE = re.compile(r"\s*\(\d+\)\s*$")


def now_iso() -> str:
    return datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")


def clean_text(val: str | None) -> str:
    if not val:
        return ""
    return " ".join(val.strip().split())


def parse_price_minor(val: str | None) -> tuple[int, bool]:
    """Parse price string like '₹335.68' into minor units (33568). Returns (minor, valid)."""
    s = clean_text(val)
    if not s:
        return 0, True
    s = re.sub(r"[₹$,\s]", "", s)
    try:
        amount = float(s)
        if amount < 0:
            return 0, False
        return int(round(amount * 100)), True
    except ValueError:
        return 0, True


def extract_strength(name: str) -> str | None:
    m = STRENGTH_RE.search(name)
    return m.group(1).strip() if m else None


def extract_dosage_form(name: str) -> str | None:
    m = DOSAGE_RE.search(name)
    if not m:
        return None
    word = m.group(1).capitalize()
    return word


def parse_packaging(variant: str | None) -> tuple[str | None, int]:
    s = clean_text(variant).lstrip("*").strip()
    if not s:
        return None, 1
    m = PACK_SIZE_RE.search(s)
    pack_size = int(m.group(1)) if m and int(m.group(1)) > 0 else 1
    return s, pack_size


def normalize_manufacturer(raw: str | None) -> str | None:
    s = clean_text(raw)
    s = re.sub(r"^\*\s*Mkt:\s*", "", s, flags=re.IGNORECASE).strip()
    return s or None


def normalize_generic(raw: str | None) -> str | None:
    s = clean_text(raw)
    s = re.sub(r"^Generic Name\s+", "", s, flags=re.IGNORECASE).strip()
    return s or None


def normalize_category(raw: str | None) -> str | None:
    s = clean_text(raw)
    s = DISEASE_COUNT_RE.sub("", s).strip()
    return s or None


def make_sku(name: str, strength: str | None, dosage_form: str | None, manufacturer: str | None) -> str:
    key = f"{name.lower()}|{(strength or '').lower()}|{(dosage_form or '').lower()}|{(manufacturer or '').lower()}"
    digest = hashlib.sha1(key.encode("utf-8")).hexdigest()[:10].upper()
    return f"IMP-{digest}"


def dedup_key(name: str, strength: str | None, dosage_form: str | None, manufacturer: str | None) -> tuple[str, str, str, str]:
    return (
        name.lower(),
        (strength or "").lower(),
        (dosage_form or "").lower(),
        (manufacturer or "").lower(),
    )


def get_or_create_lookup(conn: sqlite3.Connection, table: str, name: str, cache: dict[str, str]) -> str:
    key = name.lower()
    if key in cache:
        return cache[key]
    row = conn.execute(f"SELECT id FROM {table} WHERE LOWER(name) = ?", (key,)).fetchone()
    if row:
        cache[key] = row[0]
        return row[0]
    new_id = str(uuid.uuid4())
    if table == "manufacturers":
        conn.execute(
            "INSERT INTO manufacturers (id, name, is_active) VALUES (?, ?, 1)",
            (new_id, name),
        )
    elif table == "generic_medicines":
        conn.execute(
            "INSERT INTO generic_medicines (id, name) VALUES (?, ?)",
            (new_id, name),
        )
    elif table == "medicine_categories":
        conn.execute(
            "INSERT INTO medicine_categories (id, name, is_active) VALUES (?, ?, 1)",
            (new_id, name),
        )
    cache[key] = new_id
    return new_id


def load_existing_keys(conn: sqlite3.Connection) -> tuple[set[tuple[str, str, str, str]], set[str]]:
    keys: set[tuple[str, str, str, str]] = set()
    skus: set[str] = set()
    rows = conn.execute(
        """
        SELECT m.name, COALESCE(m.strength, ''), COALESCE(m.dosage_form, ''),
               COALESCE(mf.name, ''), m.sku
        FROM medicines m
        LEFT JOIN manufacturers mf ON mf.id = m.manufacturer_id
        """
    )
    for name, strength, dosage_form, mfg, sku in rows:
        keys.add((name.lower(), strength.lower(), dosage_form.lower(), mfg.lower()))
        skus.add(sku)
    return keys, skus


def import_csv(
    db_path: str,
    csv_files: list[str],
    batch_size: int = 500,
    report_path: str | None = None,
) -> dict:
    conn = sqlite3.connect(db_path)
    conn.execute("PRAGMA foreign_keys = ON")
    conn.execute("PRAGMA journal_mode = WAL")

    existing_keys, existing_skus = load_existing_keys(conn)
    mfg_cache: dict[str, str] = {}
    gen_cache: dict[str, str] = {}
    cat_cache: dict[str, str] = {}

    report = {
        "database": db_path,
        "timestamp": now_iso(),
        "files": [],
        "totals": {
            "total_records": 0,
            "processed": 0,
            "newly_imported": 0,
            "duplicates": 0,
            "merged": 0,
            "invalid": 0,
            "manual_review": 0,
            "failed_or_skipped": 0,
        },
    }

    for csv_path in csv_files:
        file_stats = {
            "file": os.path.basename(csv_path),
            "total_records": 0,
            "processed": 0,
            "newly_imported": 0,
            "duplicates": 0,
            "merged": 0,
            "invalid": 0,
            "manual_review": 0,
            "failed_or_skipped": 0,
            "error_reasons": {},
        }

        def add_reason(reason: str) -> None:
            file_stats["error_reasons"][reason] = file_stats["error_reasons"].get(reason, 0) + 1

        batch: list[tuple] = []
        ts = now_iso()

        def flush_batch(items: list[tuple]) -> None:
            if not items:
                return
            try:
                conn.execute("BEGIN")
                for item in items:
                    (
                        med_id, sku, name, gen_name, mfg_name, cat_name,
                        dosage_form, strength, packaging, pack_size,
                        price_minor, rx_type, desc
                    ) = item
                    gen_id = get_or_create_lookup(conn, "generic_medicines", gen_name, gen_cache) if gen_name else None
                    mfg_id = get_or_create_lookup(conn, "manufacturers", mfg_name, mfg_cache) if mfg_name else None
                    cat_id = get_or_create_lookup(conn, "medicine_categories", cat_name, cat_cache) if cat_name else None
                    conn.execute(
                        """
                        INSERT INTO medicines (
                            id, sku, name, brand_name, generic_id, manufacturer_id, category_id,
                            dosage_form, strength, packaging, pack_size,
                            default_purchase_price_minor, default_selling_price_minor,
                            prescription_type, is_active, description, created_at, updated_at,
                            strips_per_box, tablets_per_strip
                        ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, 0, ?, ?, 1, ?, ?, ?, 1, ?)
                        """,
                        (
                            med_id, sku, name, name, gen_id, mfg_id, cat_id,
                            dosage_form, strength, packaging, pack_size,
                            price_minor, rx_type, desc, ts, ts, pack_size,
                        ),
                    )
                conn.commit()
                file_stats["newly_imported"] += len(items)
            except Exception as exc:
                conn.rollback()
                file_stats["failed_or_skipped"] += len(items)
                add_reason(f"db_batch_error: {exc}")

        with open(csv_path, "r", encoding="utf-8", errors="replace", newline="") as f:
            reader = csv.DictReader(f)
            for row_num, row in enumerate(reader, start=1):
                file_stats["total_records"] += 1
                name = clean_text(row.get("med_name"))
                if not name:
                    file_stats["invalid"] += 1
                    add_reason("missing_med_name")
                    continue

                price_minor, price_ok = parse_price_minor(row.get("final_price"))
                if not price_ok:
                    file_stats["invalid"] += 1
                    add_reason("invalid_price")
                    continue

                strength = extract_strength(name)
                dosage_form = extract_dosage_form(name)
                packaging, pack_size = parse_packaging(row.get("drug_varient"))
                mfg_name = normalize_manufacturer(row.get("drug_manufacturer"))
                gen_name = normalize_generic(row.get("generic_name"))
                cat_name = normalize_category(row.get("disease_name"))
                rx_type = "RX" if clean_text(row.get("prescription_required")).lower() == "rx required" else "OTC"

                dkey = dedup_key(name, strength, dosage_form, mfg_name)
                if dkey in existing_keys:
                    file_stats["duplicates"] += 1
                    file_stats["processed"] += 1
                    continue

                sku = make_sku(name, strength, dosage_form, mfg_name)
                if sku in existing_skus:
                    file_stats["duplicates"] += 1
                    file_stats["processed"] += 1
                    continue

                existing_keys.add(dkey)
                existing_skus.add(sku)
                desc = f"source:{os.path.basename(csv_path)}#{row_num}"
                batch.append((
                    str(uuid.uuid4()), sku, name, gen_name, mfg_name, cat_name,
                    dosage_form, strength, packaging, pack_size,
                    price_minor, rx_type, desc,
                ))
                file_stats["processed"] += 1

                if len(batch) >= batch_size:
                    flush_batch(batch)
                    batch.clear()

            if batch:
                flush_batch(batch)
                batch.clear()

        report["files"].append(file_stats)
        for k in report["totals"]:
            report["totals"][k] += file_stats[k]

    conn.close()

    if report_path:
        with open(report_path, "w", encoding="utf-8") as rf:
            json.dump(report, rf, indent=2)

    return report


def main() -> int:
    parser = argparse.ArgumentParser(description="PharmaDesk streaming medicine importer")
    parser.add_argument("--db", required=True, help="Path to SQLite database")
    parser.add_argument("--files", nargs="+", required=True, help="CSV files to import")
    parser.add_argument("--batch-size", type=int, default=500, help="Batch size")
    parser.add_argument("--report", help="Optional JSON report output path")
    args = parser.parse_args()

    report = import_csv(args.db, args.files, args.batch_size, args.report)
    print(json.dumps(report, indent=2))
    return 0


if __name__ == "__main__":
    sys.exit(main())
