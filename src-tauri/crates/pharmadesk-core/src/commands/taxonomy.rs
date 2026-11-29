use serde::{Deserialize, Serialize};
use serde_json::json;
use uuid::Uuid;

use crate::audit::record_audit;
use crate::error::{CoreError, CoreResult};
use crate::AppContext;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CategoryDto {
    pub id: String,
    pub name: String,
    pub description: Option<String>,
    pub is_active: bool,
    pub medicine_count: i64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpsertCategoryInput {
    pub id: Option<String>,
    pub name: String,
    pub description: Option<String>,
    pub is_active: Option<bool>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ManufacturerDto {
    pub id: String,
    pub name: String,
    pub country: Option<String>,
    pub contact_info: Option<String>,
    pub address: Option<String>,
    pub is_active: bool,
    pub medicine_count: i64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpsertManufacturerInput {
    pub id: Option<String>,
    pub name: String,
    pub country: Option<String>,
    pub contact_info: Option<String>,
    pub address: Option<String>,
    pub is_active: Option<bool>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GenericDto {
    pub id: String,
    pub name: String,
    pub therapeutic_class: Option<String>,
    pub description: Option<String>,
    pub is_active: bool,
    pub medicine_count: i64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpsertGenericInput {
    pub id: Option<String>,
    pub name: String,
    pub therapeutic_class: Option<String>,
    pub description: Option<String>,
    pub is_active: Option<bool>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UnitDto {
    pub id: String,
    pub name: String,
    pub abbreviation: String,
    pub conversion_factor: i64,
    pub is_active: bool,
    pub medicine_count: i64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpsertUnitInput {
    pub id: Option<String>,
    pub name: String,
    pub abbreviation: String,
    pub conversion_factor: i64,
    pub is_active: Option<bool>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TaxRateDto {
    pub id: String,
    pub name: String,
    pub rate_bps: i64,
    pub is_default: bool,
    pub is_active: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BranchDto {
    pub id: String,
    pub code: String,
    pub name: String,
    pub address: Option<String>,
    pub phone: Option<String>,
    pub is_default: bool,
    pub is_active: bool,
}

pub fn list_categories(ctx: &AppContext) -> CoreResult<Vec<CategoryDto>> {
    ctx.session.require_permission("medicine.view")?;
    let conn = ctx.db.lock_conn()?;
    let mut stmt = conn.prepare(
        "SELECT c.id, c.name, c.description, c.is_active,
                (SELECT COUNT(*) FROM medicines m WHERE m.category_id = c.id) AS med_count
         FROM medicine_categories c
         ORDER BY c.name COLLATE NOCASE ASC",
    )?;
    let rows = stmt
        .query_map([], |r| {
            Ok(CategoryDto {
                id: r.get(0)?,
                name: r.get(1)?,
                description: r.get(2)?,
                is_active: r.get::<_, i64>(3)? == 1,
                medicine_count: r.get(4)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}

pub fn upsert_category(ctx: &AppContext, input: UpsertCategoryInput) -> CoreResult<CategoryDto> {
    let session = ctx.session.require_permission("medicine.manage")?;
    let name = input.name.trim();
    if name.len() < 2 {
        return Err(CoreError::Validation(
            "Category name must be at least 2 characters".to_string(),
        ));
    }
    let desc = clean_opt(input.description.as_deref());
    let is_active = input.is_active.unwrap_or(true);

    let id = ctx.db.with_tx(|tx| {
        let dup_count: i64 = tx.query_row(
            "SELECT COUNT(*) FROM medicine_categories WHERE lower(name) = lower(?1) AND id != COALESCE(?2, '')",
            rusqlite::params![name, input.id],
            |r| r.get(0),
        )?;
        if dup_count > 0 {
            return Err(CoreError::Conflict(format!(
                "Category '{}' already exists",
                name
            )));
        }

        let id = match input.id {
            Some(existing_id) => {
                let updated = tx.execute(
                    "UPDATE medicine_categories SET name = ?1, description = ?2, is_active = ?3 WHERE id = ?4",
                    rusqlite::params![name, desc, if is_active { 1 } else { 0 }, existing_id],
                )?;
                if updated == 0 {
                    return Err(CoreError::NotFound("Category not found".to_string()));
                }
                existing_id
            }
            None => {
                let new_id = Uuid::new_v4().to_string();
                tx.execute(
                    "INSERT INTO medicine_categories (id, name, description, is_active) VALUES (?1, ?2, ?3, ?4)",
                    rusqlite::params![new_id, name, desc, if is_active { 1 } else { 0 }],
                )?;
                new_id
            }
        };

        record_audit(
            tx,
            Some(&session.user_id),
            &session.username,
            "CATEGORY_UPSERT",
            "medicines",
            Some("medicine_category"),
            Some(&id),
            &format!("Saved medicine category '{}'", name),
            Some(&json!({ "name": name, "isActive": is_active })),
        )?;
        Ok(id)
    })?;

    list_categories(ctx)?
        .into_iter()
        .find(|c| c.id == id)
        .ok_or_else(|| CoreError::NotFound("Category not found after save".to_string()))
}

pub fn list_manufacturers(ctx: &AppContext) -> CoreResult<Vec<ManufacturerDto>> {
    ctx.session.require_permission("medicine.view")?;
    let conn = ctx.db.lock_conn()?;
    let mut stmt = conn.prepare(
        "SELECT mfr.id, mfr.name, mfr.country, mfr.contact_info, mfr.address, mfr.is_active,
                (SELECT COUNT(*) FROM medicines m WHERE m.manufacturer_id = mfr.id) AS med_count
         FROM manufacturers mfr
         ORDER BY mfr.name COLLATE NOCASE ASC",
    )?;
    let rows = stmt
        .query_map([], |r| {
            Ok(ManufacturerDto {
                id: r.get(0)?,
                name: r.get(1)?,
                country: r.get(2)?,
                contact_info: r.get(3)?,
                address: r.get(4)?,
                is_active: r.get::<_, i64>(5)? == 1,
                medicine_count: r.get(6)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}

pub fn upsert_manufacturer(
    ctx: &AppContext,
    input: UpsertManufacturerInput,
) -> CoreResult<ManufacturerDto> {
    let session = ctx.session.require_permission("medicine.manage")?;
    let name = input.name.trim();
    if name.len() < 2 {
        return Err(CoreError::Validation(
            "Manufacturer name must be at least 2 characters".to_string(),
        ));
    }
    let country = clean_opt(input.country.as_deref());
    let contact_info = clean_opt(input.contact_info.as_deref());
    let address = clean_opt(input.address.as_deref());
    let is_active = input.is_active.unwrap_or(true);

    let id = ctx.db.with_tx(|tx| {
        let dup_count: i64 = tx.query_row(
            "SELECT COUNT(*) FROM manufacturers WHERE lower(name) = lower(?1) AND id != COALESCE(?2, '')",
            rusqlite::params![name, input.id],
            |r| r.get(0),
        )?;
        if dup_count > 0 {
            return Err(CoreError::Conflict(format!(
                "Manufacturer '{}' already exists",
                name
            )));
        }

        let id = match input.id {
            Some(existing_id) => {
                let updated = tx.execute(
                    "UPDATE manufacturers SET name = ?1, country = ?2, contact_info = ?3, address = ?4, is_active = ?5 WHERE id = ?6",
                    rusqlite::params![name, country, contact_info, address, if is_active { 1 } else { 0 }, existing_id],
                )?;
                if updated == 0 {
                    return Err(CoreError::NotFound("Manufacturer not found".to_string()));
                }
                existing_id
            }
            None => {
                let new_id = Uuid::new_v4().to_string();
                tx.execute(
                    "INSERT INTO manufacturers (id, name, country, contact_info, address, is_active) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                    rusqlite::params![new_id, name, country, contact_info, address, if is_active { 1 } else { 0 }],
                )?;
                new_id
            }
        };

        record_audit(
            tx,
            Some(&session.user_id),
            &session.username,
            "MANUFACTURER_UPSERT",
            "medicines",
            Some("manufacturer"),
            Some(&id),
            &format!("Saved manufacturer '{}'", name),
            None,
        )?;
        Ok(id)
    })?;

    list_manufacturers(ctx)?
        .into_iter()
        .find(|m| m.id == id)
        .ok_or_else(|| CoreError::NotFound("Manufacturer not found after save".to_string()))
}

pub fn list_generics(ctx: &AppContext) -> CoreResult<Vec<GenericDto>> {
    ctx.session.require_permission("medicine.view")?;
    let conn = ctx.db.lock_conn()?;
    let mut stmt = conn.prepare(
        "SELECT g.id, g.name, g.therapeutic_class, COALESCE(g.description, g.notes), g.is_active,
                (SELECT COUNT(*) FROM medicines m WHERE m.generic_id = g.id) AS med_count
         FROM generic_medicines g
         ORDER BY g.name COLLATE NOCASE ASC",
    )?;
    let rows = stmt
        .query_map([], |r| {
            Ok(GenericDto {
                id: r.get(0)?,
                name: r.get(1)?,
                therapeutic_class: r.get(2)?,
                description: r.get(3)?,
                is_active: r.get::<_, i64>(4)? == 1,
                medicine_count: r.get(5)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}

pub fn upsert_generic(ctx: &AppContext, input: UpsertGenericInput) -> CoreResult<GenericDto> {
    let session = ctx.session.require_permission("medicine.manage")?;
    let name = input.name.trim();
    if name.len() < 2 {
        return Err(CoreError::Validation(
            "Generic name must be at least 2 characters".to_string(),
        ));
    }
    let therapeutic_class = clean_opt(input.therapeutic_class.as_deref());
    let description = clean_opt(input.description.as_deref());
    let is_active = input.is_active.unwrap_or(true);

    let id = ctx.db.with_tx(|tx| {
        let dup_count: i64 = tx.query_row(
            "SELECT COUNT(*) FROM generic_medicines WHERE lower(name) = lower(?1) AND id != COALESCE(?2, '')",
            rusqlite::params![name, input.id],
            |r| r.get(0),
        )?;
        if dup_count > 0 {
            return Err(CoreError::Conflict(format!(
                "Generic medicine '{}' already exists",
                name
            )));
        }

        let id = match input.id {
            Some(existing_id) => {
                let updated = tx.execute(
                    "UPDATE generic_medicines SET name = ?1, therapeutic_class = ?2, description = ?3, is_active = ?4 WHERE id = ?5",
                    rusqlite::params![name, therapeutic_class, description, if is_active { 1 } else { 0 }, existing_id],
                )?;
                if updated == 0 {
                    return Err(CoreError::NotFound("Generic medicine not found".to_string()));
                }
                existing_id
            }
            None => {
                let new_id = Uuid::new_v4().to_string();
                tx.execute(
                    "INSERT INTO generic_medicines (id, name, therapeutic_class, description, is_active) VALUES (?1, ?2, ?3, ?4, ?5)",
                    rusqlite::params![new_id, name, therapeutic_class, description, if is_active { 1 } else { 0 }],
                )?;
                new_id
            }
        };

        record_audit(
            tx,
            Some(&session.user_id),
            &session.username,
            "GENERIC_UPSERT",
            "medicines",
            Some("generic_medicine"),
            Some(&id),
            &format!("Saved generic medicine '{}'", name),
            None,
        )?;
        Ok(id)
    })?;

    list_generics(ctx)?
        .into_iter()
        .find(|g| g.id == id)
        .ok_or_else(|| CoreError::NotFound("Generic not found after save".to_string()))
}

pub fn list_units(ctx: &AppContext) -> CoreResult<Vec<UnitDto>> {
    ctx.session.require_permission("medicine.view")?;
    let conn = ctx.db.lock_conn()?;
    let mut stmt = conn.prepare(
        "SELECT u.id, u.name, u.abbreviation, u.conversion_factor, u.is_active,
                (SELECT COUNT(*) FROM medicines m WHERE m.base_unit_id = u.id) AS med_count
         FROM medicine_units u
         ORDER BY u.name COLLATE NOCASE ASC",
    )?;
    let rows = stmt
        .query_map([], |r| {
            Ok(UnitDto {
                id: r.get(0)?,
                name: r.get(1)?,
                abbreviation: r.get(2)?,
                conversion_factor: r.get(3)?,
                is_active: r.get::<_, i64>(4)? == 1,
                medicine_count: r.get(5)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}

pub fn upsert_unit(ctx: &AppContext, input: UpsertUnitInput) -> CoreResult<UnitDto> {
    let session = ctx.session.require_permission("medicine.manage")?;
    let name = input.name.trim();
    let abbr = input.abbreviation.trim();
    if name.len() < 2 || abbr.is_empty() {
        return Err(CoreError::Validation(
            "Unit name and abbreviation are required".to_string(),
        ));
    }
    if input.conversion_factor <= 0 {
        return Err(CoreError::Validation(
            "Conversion factor must be at least 1".to_string(),
        ));
    }
    let is_active = input.is_active.unwrap_or(true);

    let id = ctx.db.with_tx(|tx| {
        let dup_count: i64 = tx.query_row(
            "SELECT COUNT(*) FROM medicine_units WHERE lower(name) = lower(?1) AND id != COALESCE(?2, '')",
            rusqlite::params![name, input.id],
            |r| r.get(0),
        )?;
        if dup_count > 0 {
            return Err(CoreError::Conflict(format!("Unit '{}' already exists", name)));
        }

        let id = match input.id {
            Some(existing_id) => {
                let updated = tx.execute(
                    "UPDATE medicine_units SET name = ?1, abbreviation = ?2, conversion_factor = ?3, is_active = ?4 WHERE id = ?5",
                    rusqlite::params![name, abbr, input.conversion_factor, if is_active { 1 } else { 0 }, existing_id],
                )?;
                if updated == 0 {
                    return Err(CoreError::NotFound("Unit not found".to_string()));
                }
                existing_id
            }
            None => {
                let new_id = Uuid::new_v4().to_string();
                tx.execute(
                    "INSERT INTO medicine_units (id, name, abbreviation, conversion_factor, is_active) VALUES (?1, ?2, ?3, ?4, ?5)",
                    rusqlite::params![new_id, name, abbr, input.conversion_factor, if is_active { 1 } else { 0 }],
                )?;
                new_id
            }
        };

        record_audit(
            tx,
            Some(&session.user_id),
            &session.username,
            "UNIT_UPSERT",
            "medicines",
            Some("medicine_unit"),
            Some(&id),
            &format!("Saved unit '{}' ({})", name, abbr),
            None,
        )?;
        Ok(id)
    })?;

    list_units(ctx)?
        .into_iter()
        .find(|u| u.id == id)
        .ok_or_else(|| CoreError::NotFound("Unit not found after save".to_string()))
}

/// Safely deletes an unreferenced taxonomy record, or rejects deletion when referenced by medicines.
pub fn delete_taxonomy_record(ctx: &AppContext, kind: &str, id: &str) -> CoreResult<()> {
    let session = ctx.session.require_permission("medicine.manage")?;
    let (table, fk_col, label) = match kind {
        "category" => ("medicine_categories", "category_id", "Category"),
        "manufacturer" => ("manufacturers", "manufacturer_id", "Manufacturer"),
        "generic" => ("generic_medicines", "generic_id", "Generic medicine"),
        "unit" => ("medicine_units", "base_unit_id", "Unit"),
        _ => return Err(CoreError::Validation(format!("Unknown taxonomy kind: {kind}"))),
    };

    ctx.db.with_tx(|tx| {
        let ref_sql = format!("SELECT COUNT(*) FROM medicines WHERE {fk_col} = ?1");
        let refs: i64 = tx.query_row(&ref_sql, rusqlite::params![id], |r| r.get(0))?;
        if refs > 0 {
            return Err(CoreError::Conflict(format!(
                "{label} is referenced by {refs} medicine(s) and cannot be deleted. Deactivate it instead."
            )));
        }

        let del_sql = format!("DELETE FROM {table} WHERE id = ?1");
        let deleted = tx.execute(&del_sql, rusqlite::params![id])?;
        if deleted == 0 {
            return Err(CoreError::NotFound(format!("{label} not found")));
        }

        record_audit(
            tx,
            Some(&session.user_id),
            &session.username,
            "TAXONOMY_DELETE",
            "medicines",
            Some(table),
            Some(id),
            &format!("Deleted unreferenced {label} ({id})"),
            None,
        )?;
        Ok(())
    })
}

pub fn list_tax_rates(ctx: &AppContext) -> CoreResult<Vec<TaxRateDto>> {
    ctx.session.require_authenticated()?;
    let conn = ctx.db.lock_conn()?;
    let mut stmt = conn.prepare(
        "SELECT id, name, rate_bps, is_default, is_active FROM tax_rates WHERE is_active = 1 ORDER BY rate_bps ASC",
    )?;
    let rows = stmt
        .query_map([], |r| {
            Ok(TaxRateDto {
                id: r.get(0)?,
                name: r.get(1)?,
                rate_bps: r.get(2)?,
                is_default: r.get::<_, i64>(3)? == 1,
                is_active: r.get::<_, i64>(4)? == 1,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}

pub fn list_branches(ctx: &AppContext) -> CoreResult<Vec<BranchDto>> {
    ctx.session.require_authenticated()?;
    let conn = ctx.db.lock_conn()?;
    let mut stmt = conn.prepare(
        "SELECT id, code, name, address, phone, is_default, is_active FROM branches ORDER BY is_default DESC, name ASC",
    )?;
    let rows = stmt
        .query_map([], |r| {
            Ok(BranchDto {
                id: r.get(0)?,
                code: r.get(1)?,
                name: r.get(2)?,
                address: r.get(3)?,
                phone: r.get(4)?,
                is_default: r.get::<_, i64>(5)? == 1,
                is_active: r.get::<_, i64>(6)? == 1,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}

fn clean_opt(value: Option<&str>) -> Option<String> {
    value
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned)
}
