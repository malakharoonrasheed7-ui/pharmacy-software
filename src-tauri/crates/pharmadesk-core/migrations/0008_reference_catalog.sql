-- Phase 10+ Extension: Isolated Global/External Reference Medicine Catalog
-- Medicines imported here are ONLY used for QR/Barcode/Name auto-fill during Stock-In.
-- They NEVER appear in POS, active shop catalog, or stock valuation until explicitly stocked.

CREATE TABLE IF NOT EXISTS reference_medicines (
    id TEXT PRIMARY KEY,
    sku TEXT,
    barcode TEXT,
    name TEXT NOT NULL,
    brand_name TEXT,
    generic_name TEXT,
    category_name TEXT,
    manufacturer_name TEXT,
    dosage_form TEXT,
    strength TEXT,
    pack_size INTEGER NOT NULL DEFAULT 1,
    default_purchase_price_minor INTEGER NOT NULL DEFAULT 0,
    default_selling_price_minor INTEGER NOT NULL DEFAULT 0,
    prescription_type TEXT NOT NULL DEFAULT 'OTC',
    updated_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_ref_med_barcode ON reference_medicines(barcode);
CREATE INDEX IF NOT EXISTS idx_ref_med_name ON reference_medicines(LOWER(name));
CREATE INDEX IF NOT EXISTS idx_ref_med_generic ON reference_medicines(LOWER(generic_name));
CREATE INDEX IF NOT EXISTS idx_ref_med_sku ON reference_medicines(LOWER(sku));
