use chrono::{DateTime, Duration, Utc};
use rusqlite::OptionalExtension;
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::audit::{record_audit, sha256_bytes};
use crate::error::{CoreError, CoreResult};
use crate::AppContext;

const LICENSE_SIGNING_SECRET: &str = "PHARMADESK-OFFLINE-COMMERCIAL-KEY-V1-2026";
const TRIAL_DAYS: i64 = 14;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LicensePayload {
    pub licensed_to: String,
    pub pharmacy_name: String,
    pub max_branches: i64,
    pub issued_at: String,
    pub expires_at: Option<String>, // None = perpetual license
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LicenseStatusDto {
    pub status: String, // TRIAL | LICENSED | EXPIRED
    pub licensed_to: Option<String>,
    pub pharmacy_name: Option<String>,
    pub max_branches: i64,
    pub expires_at: Option<String>,
    pub days_remaining: Option<i64>,
    pub key_preview: Option<String>,
    pub is_commercial_active: bool,
}

fn bytes_to_hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        out.push_str(&format!("{b:02x}"));
    }
    out
}

fn hex_to_bytes(hex: &str) -> CoreResult<Vec<u8>> {
    let s = hex.trim();
    if s.len() % 2 != 0 {
        return Err(CoreError::Validation("Invalid license encoding.".to_string()));
    }
    let mut out = Vec::with_capacity(s.len() / 2);
    for i in (0..s.len()).step_by(2) {
        let byte = u8::from_str_radix(&s[i..i + 2], 16)
            .map_err(|_| CoreError::Validation("Corrupted license payload.".to_string()))?;
        out.push(byte);
    }
    Ok(out)
}

fn sign_payload_hex(payload_hex: &str) -> String {
    let mut material = Vec::with_capacity(LICENSE_SIGNING_SECRET.len() + 1 + payload_hex.len());
    material.extend_from_slice(LICENSE_SIGNING_SECRET.as_bytes());
    material.push(b':');
    material.extend_from_slice(payload_hex.as_bytes());
    let digest_hex = sha256_bytes(&material);
    digest_hex[..32].to_string()
}

/// Generates a signed offline commercial license key (`PD1.<payload_hex>.<sig_hex>`).
pub fn generate_license_key(
    licensed_to: &str,
    pharmacy_name: &str,
    max_branches: i64,
    expires_at: Option<&str>,
) -> CoreResult<String> {
    let payload = LicensePayload {
        licensed_to: licensed_to.trim().to_string(),
        pharmacy_name: pharmacy_name.trim().to_string(),
        max_branches: max_branches.max(1),
        issued_at: Utc::now().to_rfc3339(),
        expires_at: expires_at.map(|s| s.trim().to_string()),
    };
    let json_bytes = serde_json::to_vec(&payload)
        .map_err(|e| CoreError::Internal(format!("Failed to serialize license: {e}")))?;
    let payload_hex = bytes_to_hex(&json_bytes);
    let sig = sign_payload_hex(&payload_hex);
    Ok(format!("PD1.{payload_hex}.{sig}"))
}

pub fn verify_license_key(key: &str) -> CoreResult<LicensePayload> {
    let trimmed = key.trim();
    let parts: Vec<&str> = trimmed.split('.').collect();
    if parts.len() != 3 || parts[0] != "PD1" {
        return Err(CoreError::Validation(
            "Invalid license key format. Expected PD1.<payload>.<signature>.".to_string(),
        ));
    }
    let payload_hex = parts[1].to_ascii_lowercase();
    let sig = parts[2].to_ascii_lowercase();
    let expected = sign_payload_hex(&payload_hex);
    if sig != expected {
        return Err(CoreError::Validation(
            "License key signature verification failed.".to_string(),
        ));
    }
    let decoded = hex_to_bytes(&payload_hex)?;
    let payload: LicensePayload = serde_json::from_slice(&decoded)
        .map_err(|_| CoreError::Validation("Invalid license payload JSON.".to_string()))?;
    Ok(payload)
}

pub fn get_license_status(ctx: &AppContext) -> CoreResult<LicenseStatusDto> {
    let conn = ctx.db.lock_conn()?;
    let stored_key: Option<String> = conn
        .query_row(
            "SELECT value_json FROM app_settings WHERE key = 'commercial_license_key'",
            [],
            |r| r.get::<_, String>(0),
        )
        .optional()?
        .and_then(|raw| serde_json::from_str::<String>(&raw).ok());

    if let Some(key) = stored_key {
        if let Ok(payload) = verify_license_key(&key) {
            let (status, days_remaining, is_active) = if let Some(ref exp) = payload.expires_at {
                if let Ok(exp_dt) = DateTime::parse_from_rfc3339(exp) {
                    let diff = (exp_dt.with_timezone(&Utc) - Utc::now()).num_days();
                    if diff < 0 {
                        ("EXPIRED".to_string(), Some(0), false)
                    } else {
                        ("LICENSED".to_string(), Some(diff), true)
                    }
                } else {
                    ("LICENSED".to_string(), None, true)
                }
            } else {
                ("LICENSED".to_string(), None, true)
            };

            let preview = if key.len() > 14 {
                format!("{}…{}", &key[..8], &key[key.len() - 6..])
            } else {
                key
            };

            return Ok(LicenseStatusDto {
                status,
                licensed_to: Some(payload.licensed_to),
                pharmacy_name: Some(payload.pharmacy_name),
                max_branches: payload.max_branches,
                expires_at: payload.expires_at,
                days_remaining,
                key_preview: Some(preview),
                is_commercial_active: is_active,
            });
        }
    }

    // Default 14-day offline trial computed from pharmacy setup date
    let created_at: Option<String> = conn
        .query_row("SELECT created_at FROM pharmacies LIMIT 1", [], |r| r.get(0))
        .optional()?;
    let days_left = created_at
        .and_then(|s| DateTime::parse_from_rfc3339(&s).ok())
        .map(|dt| {
            let end = dt.with_timezone(&Utc) + Duration::days(TRIAL_DAYS);
            (end - Utc::now()).num_days().max(0)
        })
        .unwrap_or(TRIAL_DAYS);

    Ok(LicenseStatusDto {
        status: if days_left > 0 {
            "TRIAL".to_string()
        } else {
            "EXPIRED".to_string()
        },
        licensed_to: None,
        pharmacy_name: None,
        max_branches: 1,
        expires_at: None,
        days_remaining: Some(days_left),
        key_preview: None,
        is_commercial_active: false,
    })
}

pub fn activate_license_key(ctx: &AppContext, license_key: &str) -> CoreResult<LicenseStatusDto> {
    let user = ctx
        .session
        .require_any_permission(&["settings.manage", "settings.pharmacy.manage"])?;
    let payload = verify_license_key(license_key)?;

    if let Some(ref exp) = payload.expires_at {
        if let Ok(exp_dt) = DateTime::parse_from_rfc3339(exp) {
            if exp_dt.with_timezone(&Utc) < Utc::now() {
                return Err(CoreError::Validation(
                    "This license key has already expired.".to_string(),
                ));
            }
        }
    }

    let now = Utc::now().to_rfc3339();
    let val_json = serde_json::to_string(license_key.trim())
        .map_err(|e| CoreError::Internal(format!("Serialize license key: {e}")))?;

    ctx.db.with_tx(|tx| {
        tx.execute(
            "INSERT INTO app_settings (key, value_json, updated_at)
             VALUES ('commercial_license_key', ?1, ?2)
             ON CONFLICT(key) DO UPDATE SET value_json = excluded.value_json, updated_at = excluded.updated_at",
            rusqlite::params![val_json, now],
        )?;
        record_audit(
            tx,
            Some(&user.user_id),
            &user.username,
            "LICENSE_ACTIVATED",
            "settings",
            Some("license"),
            None,
            &format!(
                "Activated offline commercial license for {} ({})",
                payload.pharmacy_name, payload.licensed_to
            ),
            Some(&json!({
                "licensedTo": payload.licensed_to,
                "pharmacyName": payload.pharmacy_name,
                "maxBranches": payload.max_branches,
                "expiresAt": payload.expires_at
            })),
        )?;
        Ok(())
    })?;

    get_license_status(ctx)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::auth::{initialize_pharmacy_and_admin, InitializeSetupInput};
    use tempfile::TempDir;

    #[test]
    fn generates_verifies_and_activates_offline_commercial_license() {
        let dir = TempDir::new().unwrap();
        let ctx = AppContext::open(dir.path().to_path_buf()).unwrap();
        initialize_pharmacy_and_admin(
            &ctx,
            InitializeSetupInput {
                pharmacy_name: "Hari Pharmacy".to_string(),
                owner_name: "Haroon".to_string(),
                pharmacy_phone: None,
                pharmacy_address: None,
                license_no: None,
                currency_code: Some("PKR".to_string()),
                currency_symbol: Some("Rs.".to_string()),
                timezone: Some("Asia/Karachi".to_string()),
                admin_full_name: "Haroon".to_string(),
                admin_username: "owner".to_string(),
                admin_password: "StrongPassword!1".to_string(),
            },
        )
        .unwrap();

        let trial = get_license_status(&ctx).unwrap();
        assert_eq!(trial.status, "TRIAL");
        assert!(!trial.is_commercial_active);

        let key = generate_license_key("Haroon Rasheed", "Hari Pharmacy", 3, None).unwrap();
        assert!(key.starts_with("PD1."));

        // Tampered key must be rejected
        let mut tampered = key.clone();
        tampered.pop();
        tampered.push('0');
        if tampered == key {
            tampered.pop();
            tampered.push('1');
        }
        assert!(verify_license_key(&tampered).is_err());

        let active = activate_license_key(&ctx, &key).unwrap();
        assert_eq!(active.status, "LICENSED");
        assert!(active.is_commercial_active);
        assert_eq!(active.max_branches, 3);
        assert_eq!(active.pharmacy_name.as_deref(), Some("Hari Pharmacy"));
    }
}
