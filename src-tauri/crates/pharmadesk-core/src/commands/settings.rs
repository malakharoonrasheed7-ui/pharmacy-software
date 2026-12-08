use chrono::Utc;
use rusqlite::OptionalExtension;
use serde::{Deserialize, Serialize};
use serde_json::json;
use uuid::Uuid;

use crate::audit::record_audit;
use crate::error::{CoreError, CoreResult};
use crate::AppContext;

fn clean_opt(s: Option<&str>) -> Option<String> {
    s.map(str::trim)
        .filter(|v| !v.is_empty())
        .map(str::to_string)
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TaxRateDetailDto {
    pub id: String,
    pub name: String,
    pub rate_bps: i64,
    pub is_inclusive: bool,
    pub is_default: bool,
    pub is_active: bool,
    pub effective_from: Option<String>,
    pub effective_to: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TaxRateHistoryDto {
    pub id: String,
    pub tax_rate_id: String,
    pub name: String,
    pub rate_bps: i64,
    pub is_inclusive: bool,
    pub is_active: bool,
    pub effective_from: Option<String>,
    pub effective_to: Option<String>,
    pub changed_by_username: String,
    pub changed_at: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FullSettingsDto {
    // Pharmacy profile
    pub pharmacy_id: String,
    pub pharmacy_name: String,
    pub owner_name: Option<String>,
    pub legal_name: Option<String>,
    pub license_no: Option<String>,
    pub ntn_no: Option<String>,
    pub phone: Option<String>,
    pub email: Option<String>,
    pub address: Option<String>,
    pub logo_path: Option<String>,
    // Localization
    pub currency_code: String,
    pub currency_symbol: String,
    pub currency_minor_unit: i64,
    pub currency_display_format: String,
    pub date_format: String,
    pub time_format: String,
    pub timezone: String,
    // Inventory
    pub low_stock_threshold: i64,
    pub expiry_warning_days: i64,
    pub allow_negative_stock: bool,
    pub allow_restock_on_return: bool,
    // POS
    pub default_payment_method: String,
    pub max_discount_bps: i64,
    pub require_cash_session: bool,
    pub invoice_prefix: String,
    // Printer & Receipt
    pub receipt_format: String,
    pub receipt_footer: String,
    pub return_policy_text: Option<String>,
    pub printer_name: Option<String>,
    pub receipt_copies: i64,
    pub auto_print_receipt: bool,
    pub show_batch_expiry_on_receipt: bool,
    // Security & Backup Config
    pub inactivity_lock_minutes: i64,
    pub failed_login_max_attempts: i64,
    pub failed_login_lockout_minutes: i64,
    pub backup_directory: Option<String>,
    pub backup_retention_count: i64,
    pub backup_auto_on_close: bool,
    // Tax
    pub tax_rates: Vec<TaxRateDetailDto>,
    pub tax_history: Vec<TaxRateHistoryDto>,
}

fn load_full_settings(conn: &rusqlite::Connection) -> CoreResult<FullSettingsDto> {
    let mut dto = conn
        .query_row(
            "SELECT p.id, p.name, p.owner_name, p.legal_name, p.license_no, p.ntn_no,
                    p.phone, p.email, p.address, p.logo_path,
                    s.currency_code, s.currency_symbol, s.currency_minor_unit, s.currency_display_format,
                    s.date_format, s.time_format, s.timezone,
                    s.low_stock_threshold, s.expiry_warning_days, s.allow_negative_stock, s.allow_restock_on_return,
                    s.default_payment_method, s.max_discount_bps, s.require_cash_session, s.invoice_prefix,
                    s.receipt_format, s.receipt_footer, s.return_policy_text, s.printer_name,
                    s.receipt_copies, s.auto_print_receipt, s.show_batch_expiry_on_receipt,
                    s.inactivity_lock_minutes, s.failed_login_max_attempts, s.failed_login_lockout_minutes,
                    s.backup_directory, s.backup_retention_count, s.backup_auto_on_close
             FROM pharmacies p
             JOIN pharmacy_settings s ON s.pharmacy_id = p.id
             WHERE p.is_active = 1
             ORDER BY p.created_at ASC LIMIT 1",
            [],
            |r| {
                Ok(FullSettingsDto {
                    pharmacy_id: r.get(0)?,
                    pharmacy_name: r.get(1)?,
                    owner_name: r.get(2)?,
                    legal_name: r.get(3)?,
                    license_no: r.get(4)?,
                    ntn_no: r.get(5)?,
                    phone: r.get(6)?,
                    email: r.get(7)?,
                    address: r.get(8)?,
                    logo_path: r.get(9)?,
                    currency_code: r.get(10)?,
                    currency_symbol: r.get(11)?,
                    currency_minor_unit: r.get(12)?,
                    currency_display_format: r.get(13)?,
                    date_format: r.get(14)?,
                    time_format: r.get(15)?,
                    timezone: r.get(16)?,
                    low_stock_threshold: r.get(17)?,
                    expiry_warning_days: r.get(18)?,
                    allow_negative_stock: r.get::<_, i64>(19)? == 1,
                    allow_restock_on_return: r.get::<_, i64>(20)? == 1,
                    default_payment_method: r.get(21)?,
                    max_discount_bps: r.get(22)?,
                    require_cash_session: r.get::<_, i64>(23)? == 1,
                    invoice_prefix: r.get(24)?,
                    receipt_format: r.get(25)?,
                    receipt_footer: r.get(26)?,
                    return_policy_text: r.get(27)?,
                    printer_name: r.get(28)?,
                    receipt_copies: r.get(29)?,
                    auto_print_receipt: r.get::<_, i64>(30)? == 1,
                    show_batch_expiry_on_receipt: r.get::<_, i64>(31)? == 1,
                    inactivity_lock_minutes: r.get(32)?,
                    failed_login_max_attempts: r.get(33)?,
                    failed_login_lockout_minutes: r.get(34)?,
                    backup_directory: r.get(35)?,
                    backup_retention_count: r.get(36)?,
                    backup_auto_on_close: r.get::<_, i64>(37)? == 1,
                    tax_rates: Vec::new(),
                    tax_history: Vec::new(),
                })
            },
        )
        .optional()?
        .ok_or_else(|| CoreError::NotFound("Pharmacy settings not initialized".to_string()))?;

    let mut t_stmt = conn.prepare(
        "SELECT id, name, rate_bps, is_inclusive, is_default, is_active, effective_from, effective_to
         FROM tax_rates ORDER BY is_default DESC, name ASC",
    )?;
    dto.tax_rates = t_stmt
        .query_map([], |r| {
            Ok(TaxRateDetailDto {
                id: r.get(0)?,
                name: r.get(1)?,
                rate_bps: r.get(2)?,
                is_inclusive: r.get::<_, i64>(3)? == 1,
                is_default: r.get::<_, i64>(4)? == 1,
                is_active: r.get::<_, i64>(5)? == 1,
                effective_from: r.get(6)?,
                effective_to: r.get(7)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;

    let mut h_stmt = conn.prepare(
        "SELECT th.id, th.tax_rate_id, th.name, th.rate_bps, th.is_inclusive, th.is_active,
                th.effective_from, th.effective_to, u.username, th.changed_at
         FROM tax_rate_history th
         JOIN users u ON u.id = th.changed_by
         ORDER BY th.changed_at DESC LIMIT 100",
    )?;
    dto.tax_history = h_stmt
        .query_map([], |r| {
            Ok(TaxRateHistoryDto {
                id: r.get(0)?,
                tax_rate_id: r.get(1)?,
                name: r.get(2)?,
                rate_bps: r.get(3)?,
                is_inclusive: r.get::<_, i64>(4)? == 1,
                is_active: r.get::<_, i64>(5)? == 1,
                effective_from: r.get(6)?,
                effective_to: r.get(7)?,
                changed_by_username: r.get(8)?,
                changed_at: r.get(9)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;

    Ok(dto)
}

pub fn get_all_settings(ctx: &AppContext) -> CoreResult<FullSettingsDto> {
    ctx.session
        .require_any_permission(&["settings.view", "settings.manage"])?;
    let conn = ctx.db.lock_conn()?;
    load_full_settings(&conn)
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdatePharmacyProfileInput {
    pub pharmacy_name: String,
    pub owner_name: Option<String>,
    pub legal_name: Option<String>,
    pub license_no: Option<String>,
    pub ntn_no: Option<String>,
    pub phone: Option<String>,
    pub email: Option<String>,
    pub address: Option<String>,
    pub receipt_footer: Option<String>,
    pub return_policy_text: Option<String>,
}

pub fn update_pharmacy_profile(
    ctx: &AppContext,
    input: UpdatePharmacyProfileInput,
) -> CoreResult<FullSettingsDto> {
    let user = ctx
        .session
        .require_any_permission(&["settings.pharmacy.manage", "settings.manage"])?;
    let name = input.pharmacy_name.trim().to_string();
    if name.len() < 2 {
        return Err(CoreError::Validation(
            "Pharmacy name must be at least 2 characters.".to_string(),
        ));
    }
    let now = Utc::now().to_rfc3339();
    ctx.db.with_tx(|tx| {
        let prev = load_full_settings(tx)?;
        tx.execute(
            "UPDATE pharmacies
             SET name = ?1, owner_name = ?2, legal_name = ?3, license_no = ?4, ntn_no = ?5,
                 phone = ?6, email = ?7, address = ?8, updated_at = ?9
             WHERE id = ?10",
            rusqlite::params![
                name,
                clean_opt(input.owner_name.as_deref()),
                clean_opt(input.legal_name.as_deref()),
                clean_opt(input.license_no.as_deref()),
                clean_opt(input.ntn_no.as_deref()),
                clean_opt(input.phone.as_deref()),
                clean_opt(input.email.as_deref()),
                clean_opt(input.address.as_deref()),
                now,
                prev.pharmacy_id,
            ],
        )?;
        tx.execute(
            "UPDATE pharmacy_settings
             SET receipt_footer = COALESCE(?1, receipt_footer),
                 return_policy_text = ?2,
                 updated_at = ?3
             WHERE pharmacy_id = ?4",
            rusqlite::params![
                clean_opt(input.receipt_footer.as_deref()),
                clean_opt(input.return_policy_text.as_deref()),
                now,
                prev.pharmacy_id,
            ],
        )?;
        record_audit(
            tx,
            Some(&user.user_id),
            &user.username,
            "SETTINGS_PHARMACY_UPDATED",
            "settings",
            Some("pharmacy"),
            Some(&prev.pharmacy_id),
            "Updated pharmacy profile",
            Some(&json!({ "oldName": prev.pharmacy_name, "newName": name })),
        )?;
        load_full_settings(tx)
    })
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateLocalizationInput {
    pub currency_code: String,
    pub currency_symbol: String,
    pub currency_display_format: String,
    pub date_format: String,
    pub time_format: String,
    pub timezone: String,
}

pub fn update_localization_settings(
    ctx: &AppContext,
    input: UpdateLocalizationInput,
) -> CoreResult<FullSettingsDto> {
    let user = ctx
        .session
        .require_any_permission(&["settings.pharmacy.manage", "settings.manage"])?;
    let code = input.currency_code.trim().to_uppercase();
    let sym = input.currency_symbol.trim().to_string();
    if code.is_empty() || sym.is_empty() {
        return Err(CoreError::Validation(
            "Currency code and symbol are required.".to_string(),
        ));
    }
    let disp = input.currency_display_format.trim().to_uppercase();
    if !matches!(disp.as_str(), "SYMBOL_BEFORE" | "SYMBOL_AFTER" | "CODE_BEFORE") {
        return Err(CoreError::Validation(
            "currencyDisplayFormat must be SYMBOL_BEFORE, SYMBOL_AFTER, or CODE_BEFORE."
                .to_string(),
        ));
    }
    let now = Utc::now().to_rfc3339();
    ctx.db.with_tx(|tx| {
        let prev = load_full_settings(tx)?;
        tx.execute(
            "UPDATE pharmacy_settings
             SET currency_code = ?1, currency_symbol = ?2, currency_display_format = ?3,
                 date_format = ?4, time_format = ?5, timezone = ?6, updated_at = ?7
             WHERE pharmacy_id = ?8",
            rusqlite::params![
                code,
                sym,
                disp,
                input.date_format.trim(),
                input.time_format.trim(),
                input.timezone.trim(),
                now,
                prev.pharmacy_id,
            ],
        )?;
        record_audit(
            tx,
            Some(&user.user_id),
            &user.username,
            "SETTINGS_LOCALIZATION_UPDATED",
            "settings",
            Some("pharmacy_settings"),
            Some(&prev.pharmacy_id),
            "Updated currency and localization settings",
            Some(&json!({ "oldCurrency": prev.currency_code, "newCurrency": code, "timezone": input.timezone })),
        )?;
        load_full_settings(tx)
    })
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpsertTaxRateInput {
    pub id: Option<String>,
    pub name: String,
    pub rate_bps: i64,
    pub is_inclusive: bool,
    pub is_default: bool,
    pub is_active: bool,
    pub effective_from: Option<String>,
    pub effective_to: Option<String>,
}

pub fn upsert_tax_rate(
    ctx: &AppContext,
    input: UpsertTaxRateInput,
) -> CoreResult<FullSettingsDto> {
    let user = ctx
        .session
        .require_any_permission(&["settings.tax.manage", "settings.manage"])?;
    let name = input.name.trim().to_string();
    if name.len() < 2 {
        return Err(CoreError::Validation(
            "Tax rate name is required.".to_string(),
        ));
    }
    if input.rate_bps < 0 || input.rate_bps > 10_000 {
        return Err(CoreError::Validation(
            "Tax rate must be between 0 and 10000 basis points (0% - 100%).".to_string(),
        ));
    }
    let eff_from = clean_opt(input.effective_from.as_deref());
    let eff_to = clean_opt(input.effective_to.as_deref());
    if let (Some(a), Some(b)) = (&eff_from, &eff_to) {
        if b < a {
            return Err(CoreError::Validation(
                "effectiveTo cannot be earlier than effectiveFrom.".to_string(),
            ));
        }
    }

    let is_create = input.id.is_none();
    let tax_id = input.id.unwrap_or_else(|| Uuid::new_v4().to_string());
    let now = Utc::now().to_rfc3339();

    ctx.db.with_tx(|tx| {
        if input.is_default {
            tx.execute("UPDATE tax_rates SET is_default = 0", [])?;
        }
        if is_create {
            tx.execute(
                "INSERT INTO tax_rates (
                    id, name, rate_bps, is_inclusive, is_default, is_active, effective_from, effective_to, updated_at
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                rusqlite::params![
                    tax_id,
                    name,
                    input.rate_bps,
                    if input.is_inclusive { 1 } else { 0 },
                    if input.is_default { 1 } else { 0 },
                    if input.is_active { 1 } else { 0 },
                    eff_from,
                    eff_to,
                    now,
                ],
            )?;
        } else {
            let changed = tx.execute(
                "UPDATE tax_rates
                 SET name = ?1, rate_bps = ?2, is_inclusive = ?3, is_default = ?4, is_active = ?5,
                     effective_from = ?6, effective_to = ?7, updated_at = ?8
                 WHERE id = ?9",
                rusqlite::params![
                    name,
                    input.rate_bps,
                    if input.is_inclusive { 1 } else { 0 },
                    if input.is_default { 1 } else { 0 },
                    if input.is_active { 1 } else { 0 },
                    eff_from,
                    eff_to,
                    now,
                    tax_id,
                ],
            )?;
            if changed == 0 {
                return Err(CoreError::NotFound("Tax rate not found".to_string()));
            }
        }

        // Record immutable tax configuration history (historical invoices preserve their own snapshot)
        tx.execute(
            "INSERT INTO tax_rate_history (
                id, tax_rate_id, name, rate_bps, is_inclusive, is_active, effective_from, effective_to, changed_by, changed_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            rusqlite::params![
                Uuid::new_v4().to_string(),
                tax_id,
                name,
                input.rate_bps,
                if input.is_inclusive { 1 } else { 0 },
                if input.is_active { 1 } else { 0 },
                eff_from,
                eff_to,
                user.user_id,
                now,
            ],
        )?;

        record_audit(
            tx,
            Some(&user.user_id),
            &user.username,
            "SETTINGS_TAX_UPDATED",
            "settings",
            Some("tax_rate"),
            Some(&tax_id),
            &format!("Saved tax rate {name} ({} bps)", input.rate_bps),
            Some(&json!({ "rateBps": input.rate_bps, "isInclusive": input.is_inclusive, "isActive": input.is_active })),
        )?;

        load_full_settings(tx)
    })
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateInventorySettingsInput {
    pub low_stock_threshold: i64,
    pub expiry_warning_days: i64,
    pub allow_negative_stock: bool,
    pub allow_restock_on_return: bool,
}

pub fn update_inventory_settings(
    ctx: &AppContext,
    input: UpdateInventorySettingsInput,
) -> CoreResult<FullSettingsDto> {
    let user = ctx
        .session
        .require_any_permission(&["settings.inventory.manage", "settings.manage"])?;
    if input.low_stock_threshold < 0 || input.expiry_warning_days < 1 {
        return Err(CoreError::Validation(
            "Invalid inventory threshold or expiry warning days.".to_string(),
        ));
    }
    let now = Utc::now().to_rfc3339();
    ctx.db.with_tx(|tx| {
        let prev = load_full_settings(tx)?;
        tx.execute(
            "UPDATE pharmacy_settings
             SET low_stock_threshold = ?1, expiry_warning_days = ?2,
                 allow_negative_stock = ?3, allow_restock_on_return = ?4, updated_at = ?5
             WHERE pharmacy_id = ?6",
            rusqlite::params![
                input.low_stock_threshold,
                input.expiry_warning_days,
                if input.allow_negative_stock { 1 } else { 0 },
                if input.allow_restock_on_return { 1 } else { 0 },
                now,
                prev.pharmacy_id,
            ],
        )?;
        record_audit(
            tx,
            Some(&user.user_id),
            &user.username,
            "SETTINGS_INVENTORY_UPDATED",
            "settings",
            Some("pharmacy_settings"),
            Some(&prev.pharmacy_id),
            "Updated inventory settings",
            Some(&json!({
                "lowStockThreshold": input.low_stock_threshold,
                "expiryWarningDays": input.expiry_warning_days,
                "allowNegativeStock": input.allow_negative_stock
            })),
        )?;
        load_full_settings(tx)
    })
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdatePosSettingsInput {
    pub default_payment_method: String,
    pub max_discount_bps: i64,
    pub require_cash_session: bool,
    pub invoice_prefix: String,
}

pub fn update_pos_settings(
    ctx: &AppContext,
    input: UpdatePosSettingsInput,
) -> CoreResult<FullSettingsDto> {
    let user = ctx
        .session
        .require_any_permission(&["settings.pos.manage", "settings.manage"])?;
    let method = input.default_payment_method.trim().to_uppercase();
    if !matches!(method.as_str(), "CASH" | "CARD" | "BANK" | "OTHER") {
        return Err(CoreError::Validation(
            "defaultPaymentMethod must be CASH, CARD, BANK, or OTHER.".to_string(),
        ));
    }
    if input.max_discount_bps < 0 || input.max_discount_bps > 10_000 {
        return Err(CoreError::Validation(
            "maxDiscountBps must be between 0 and 10000.".to_string(),
        ));
    }
    let prefix = input.invoice_prefix.trim().to_uppercase();
    if prefix.is_empty() || prefix.len() > 8 {
        return Err(CoreError::Validation(
            "invoicePrefix must be 1 to 8 characters.".to_string(),
        ));
    }
    let now = Utc::now().to_rfc3339();
    ctx.db.with_tx(|tx| {
        let prev = load_full_settings(tx)?;
        tx.execute(
            "UPDATE pharmacy_settings
             SET default_payment_method = ?1, max_discount_bps = ?2,
                 require_cash_session = ?3, invoice_prefix = ?4, updated_at = ?5
             WHERE pharmacy_id = ?6",
            rusqlite::params![
                method,
                input.max_discount_bps,
                if input.require_cash_session { 1 } else { 0 },
                prefix,
                now,
                prev.pharmacy_id,
            ],
        )?;
        record_audit(
            tx,
            Some(&user.user_id),
            &user.username,
            "SETTINGS_POS_UPDATED",
            "settings",
            Some("pharmacy_settings"),
            Some(&prev.pharmacy_id),
            "Updated POS settings",
            Some(&json!({ "maxDiscountBps": input.max_discount_bps, "requireCashSession": input.require_cash_session })),
        )?;
        load_full_settings(tx)
    })
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdatePrinterSettingsInput {
    pub receipt_format: String,
    pub printer_name: Option<String>,
    pub receipt_copies: i64,
    pub auto_print_receipt: bool,
    pub show_batch_expiry_on_receipt: bool,
}

pub fn update_printer_settings(
    ctx: &AppContext,
    input: UpdatePrinterSettingsInput,
) -> CoreResult<FullSettingsDto> {
    let user = ctx
        .session
        .require_any_permission(&["settings.printer.manage", "settings.manage"])?;
    let fmt = input.receipt_format.trim();
    if !matches!(fmt, "58mm" | "80mm" | "A4") {
        return Err(CoreError::Validation(
            "receiptFormat must be 58mm, 80mm, or A4.".to_string(),
        ));
    }
    if !(1..=5).contains(&input.receipt_copies) {
        return Err(CoreError::Validation(
            "receiptCopies must be between 1 and 5.".to_string(),
        ));
    }
    let now = Utc::now().to_rfc3339();
    ctx.db.with_tx(|tx| {
        let prev = load_full_settings(tx)?;
        tx.execute(
            "UPDATE pharmacy_settings
             SET receipt_format = ?1, printer_name = ?2, receipt_copies = ?3,
                 auto_print_receipt = ?4, show_batch_expiry_on_receipt = ?5, updated_at = ?6
             WHERE pharmacy_id = ?7",
            rusqlite::params![
                fmt,
                clean_opt(input.printer_name.as_deref()),
                input.receipt_copies,
                if input.auto_print_receipt { 1 } else { 0 },
                if input.show_batch_expiry_on_receipt { 1 } else { 0 },
                now,
                prev.pharmacy_id,
            ],
        )?;
        record_audit(
            tx,
            Some(&user.user_id),
            &user.username,
            "SETTINGS_PRINTER_UPDATED",
            "settings",
            Some("pharmacy_settings"),
            Some(&prev.pharmacy_id),
            "Updated printer and receipt settings",
            Some(&json!({ "receiptFormat": fmt, "copies": input.receipt_copies })),
        )?;
        load_full_settings(tx)
    })
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateSecurityBackupInput {
    pub inactivity_lock_minutes: i64,
    pub failed_login_max_attempts: i64,
    pub failed_login_lockout_minutes: i64,
    pub backup_directory: Option<String>,
    pub backup_retention_count: i64,
    pub backup_auto_on_close: bool,
}

pub fn update_security_and_backup_settings(
    ctx: &AppContext,
    input: UpdateSecurityBackupInput,
) -> CoreResult<FullSettingsDto> {
    let user = ctx
        .session
        .require_any_permission(&["settings.security.manage", "settings.manage"])?;
    if input.inactivity_lock_minutes < 1
        || input.failed_login_max_attempts < 3
        || input.failed_login_lockout_minutes < 1
        || input.backup_retention_count < 1
    {
        return Err(CoreError::Validation(
            "Security lock, login lockout, and backup retention settings must meet minimum safe bounds."
                .to_string(),
        ));
    }
    let now = Utc::now().to_rfc3339();
    ctx.db.with_tx(|tx| {
        let prev = load_full_settings(tx)?;
        tx.execute(
            "UPDATE pharmacy_settings
             SET inactivity_lock_minutes = ?1, failed_login_max_attempts = ?2,
                 failed_login_lockout_minutes = ?3, backup_directory = ?4,
                 backup_retention_count = ?5, backup_auto_on_close = ?6, updated_at = ?7
             WHERE pharmacy_id = ?8",
            rusqlite::params![
                input.inactivity_lock_minutes,
                input.failed_login_max_attempts,
                input.failed_login_lockout_minutes,
                clean_opt(input.backup_directory.as_deref()),
                input.backup_retention_count,
                if input.backup_auto_on_close { 1 } else { 0 },
                now,
                prev.pharmacy_id,
            ],
        )?;
        record_audit(
            tx,
            Some(&user.user_id),
            &user.username,
            "SETTINGS_SECURITY_BACKUP_UPDATED",
            "settings",
            Some("pharmacy_settings"),
            Some(&prev.pharmacy_id),
            "Updated security and backup configuration settings",
            Some(&json!({
                "inactivityLockMinutes": input.inactivity_lock_minutes,
                "failedLoginMaxAttempts": input.failed_login_max_attempts,
                "backupRetentionCount": input.backup_retention_count
            })),
        )?;
        load_full_settings(tx)
    })
}

pub fn get_record_retention_years(ctx: &AppContext) -> CoreResult<i64> {
    ctx.session
        .require_any_permission(&["settings.view", "settings.manage", "settings.security.manage"])?;
    let conn = ctx.db.lock_conn()?;
    let val: Option<String> = conn
        .query_row(
            "SELECT value_json FROM app_settings WHERE key = 'record_retention_years'",
            [],
            |r| r.get(0),
        )
        .optional()?;
    Ok(val.and_then(|s| s.parse::<i64>().ok()).unwrap_or(0))
}

pub fn save_record_retention_years(ctx: &AppContext, years: i64) -> CoreResult<i64> {
    ctx.session
        .require_any_permission(&["settings.security.manage", "settings.manage"])?;
    let clamped = if years <= 0 { 0 } else { years.clamp(1, 20) };
    let now = Utc::now().to_rfc3339();
    let conn = ctx.db.lock_conn()?;
    conn.execute(
        "INSERT INTO app_settings (key, value_json, updated_at)
         VALUES ('record_retention_years', ?1, ?2)
         ON CONFLICT(key) DO UPDATE SET value_json = excluded.value_json, updated_at = excluded.updated_at",
        rusqlite::params![clamped.to_string(), now],
    )?;
    Ok(clamped)
}
