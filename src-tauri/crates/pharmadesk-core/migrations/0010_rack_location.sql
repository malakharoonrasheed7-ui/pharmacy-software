-- 0010_rack_location.sql
-- Adds optional rack / shelf location (e.g. "Rack A-3", "Fridge 1") to medicines.

ALTER TABLE medicines ADD COLUMN rack_location TEXT;
