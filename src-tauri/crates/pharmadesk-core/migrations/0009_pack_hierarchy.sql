-- 3-level packaging hierarchy: Box -> Strip -> Tablet/Unit (base unit = 1 smallest sellable unit)
ALTER TABLE medicines ADD COLUMN strips_per_box INTEGER NOT NULL DEFAULT 1;
ALTER TABLE medicines ADD COLUMN tablets_per_strip INTEGER NOT NULL DEFAULT 1;

UPDATE medicines
SET tablets_per_strip = CASE WHEN pack_size > 1 THEN pack_size ELSE 1 END
WHERE strips_per_box = 1 AND tablets_per_strip = 1 AND pack_size > 1;

ALTER TABLE reference_medicines ADD COLUMN strips_per_box INTEGER NOT NULL DEFAULT 1;
ALTER TABLE reference_medicines ADD COLUMN tablets_per_strip INTEGER NOT NULL DEFAULT 1;

UPDATE reference_medicines
SET tablets_per_strip = CASE WHEN pack_size > 1 THEN pack_size ELSE 1 END
WHERE strips_per_box = 1 AND tablets_per_strip = 1 AND pack_size > 1;
