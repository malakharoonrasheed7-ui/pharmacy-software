use chrono::NaiveDate;
use serde::{Deserialize, Serialize};

use crate::error::{CoreError, CoreResult};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ExpiryState {
    Sellable,
    NearExpiry,
    Expired,
    Quarantined,
    WrittenOff,
    Depleted,
}

#[derive(Debug, Clone)]
pub struct BatchCandidate {
    pub batch_id: String,
    pub batch_number: String,
    pub expiry_date: String,
    pub created_at: String,
    pub status: String,
    pub available_qty: i64,
    pub purchase_cost_minor: i64,
    pub selling_price_minor: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FefoSuggestion {
    pub batch_id: String,
    pub batch_number: String,
    pub expiry_date: String,
    pub available_qty: i64,
    pub suggested_qty: i64,
    pub purchase_cost_minor: i64,
    pub selling_price_minor: i64,
}

/// Parses a `YYYY-MM-DD` date string strictly.
pub fn parse_iso_date(date_str: &str, field_name: &str) -> CoreResult<NaiveDate> {
    NaiveDate::parse_from_str(date_str.trim(), "%Y-%m-%d").map_err(|_| {
        CoreError::Validation(format!(
            "{field_name} must be a valid YYYY-MM-DD date (got '{date_str}')"
        ))
    })
}

/// Classifies a batch's operational expiry state relative to `business_today` and `warning_days`.
pub fn classify_expiry_state(
    status: &str,
    expiry_date: &str,
    quantity_on_hand: i64,
    business_today: NaiveDate,
    warning_days: i64,
) -> ExpiryState {
    match status {
        "QUARANTINED" => return ExpiryState::Quarantined,
        "WRITTEN_OFF" => return ExpiryState::WrittenOff,
        _ => {}
    }

    if let Ok(exp) = NaiveDate::parse_from_str(expiry_date, "%Y-%m-%d") {
        if exp < business_today || status == "EXPIRED" {
            return ExpiryState::Expired;
        }
        if quantity_on_hand <= 0 || status == "DEPLETED" {
            return ExpiryState::Depleted;
        }
        let days_left = (exp - business_today).num_days();
        if days_left <= warning_days {
            return ExpiryState::NearExpiry;
        }
        return ExpiryState::Sellable;
    }

    ExpiryState::Expired
}

/// Selects and deterministically sorts sellable batches using FEFO (First Expiry, First Out).
/// Excludes expired (`expiry_date < business_today`), quarantined, written-off, depleted, and <= 0 qty batches.
pub fn select_fefo_batches(
    batches: &[BatchCandidate],
    business_today: NaiveDate,
) -> Vec<BatchCandidate> {
    let mut eligible: Vec<BatchCandidate> = batches
        .iter()
        .filter(|b| {
            if b.status != "ACTIVE" || b.available_qty <= 0 {
                return false;
            }
            match NaiveDate::parse_from_str(&b.expiry_date, "%Y-%m-%d") {
                Ok(exp) => exp >= business_today,
                Err(_) => false,
            }
        })
        .cloned()
        .collect();

    eligible.sort_by(|a, b| {
        a.expiry_date
            .cmp(&b.expiry_date)
            .then_with(|| a.created_at.cmp(&b.created_at))
            .then_with(|| a.batch_number.cmp(&b.batch_number))
            .then_with(|| a.batch_id.cmp(&b.batch_id))
    });
    eligible
}

/// Computes FEFO allocation suggestions for `requested_qty` across eligible batches.
pub fn suggest_fefo_allocation(
    batches: &[BatchCandidate],
    business_today: NaiveDate,
    requested_qty: i64,
) -> CoreResult<Vec<FefoSuggestion>> {
    if requested_qty <= 0 {
        return Err(CoreError::Validation(
            "Requested quantity must be positive".to_string(),
        ));
    }

    let ordered = select_fefo_batches(batches, business_today);
    let mut remaining = requested_qty;
    let mut out = Vec::new();

    for b in ordered {
        if remaining <= 0 {
            break;
        }
        let take = remaining.min(b.available_qty);
        out.push(FefoSuggestion {
            batch_id: b.batch_id,
            batch_number: b.batch_number,
            expiry_date: b.expiry_date,
            available_qty: b.available_qty,
            suggested_qty: take,
            purchase_cost_minor: b.purchase_cost_minor,
            selling_price_minor: b.selling_price_minor,
        });
        remaining -= take;
    }

    Ok(out)
}

/// Computes integer minor-unit cost valuation (`qty * purchase_cost_minor`) with overflow protection.
pub fn batch_cost_value_minor(qty: i64, purchase_cost_minor: i64) -> CoreResult<i64> {
    let safe_qty = qty.max(0);
    safe_qty
        .checked_mul(purchase_cost_minor)
        .ok_or_else(|| CoreError::Validation("Inventory valuation overflow".to_string()))
}

/// Minimal RFC-4180 CSV parser supporting quoted fields, embedded commas, and escaped `""`.
pub fn parse_csv(input: &str) -> CoreResult<Vec<Vec<String>>> {
    let mut rows: Vec<Vec<String>> = Vec::new();
    let mut current_row: Vec<String> = Vec::new();
    let mut current_field = String::new();
    let mut in_quotes = false;
    let mut chars = input.chars().peekable();

    // Strip optional UTF-8 BOM
    if chars.peek() == Some(&'\u{FEFF}') {
        chars.next();
    }

    while let Some(c) = chars.next() {
        if in_quotes {
            if c == '"' {
                if chars.peek() == Some(&'"') {
                    current_field.push('"');
                    chars.next();
                } else {
                    in_quotes = false;
                }
            } else {
                current_field.push(c);
            }
        } else {
            match c {
                '"' => {
                    if current_field.is_empty() {
                        in_quotes = true;
                    } else {
                        current_field.push('"');
                    }
                }
                ',' => {
                    current_row.push(current_field.trim().to_string());
                    current_field.clear();
                }
                '\r' => {
                    if chars.peek() == Some(&'\n') {
                        chars.next();
                    }
                    current_row.push(current_field.trim().to_string());
                    current_field.clear();
                    if current_row.iter().any(|cell| !cell.is_empty()) {
                        rows.push(std::mem::take(&mut current_row));
                    } else {
                        current_row.clear();
                    }
                }
                '\n' => {
                    current_row.push(current_field.trim().to_string());
                    current_field.clear();
                    if current_row.iter().any(|cell| !cell.is_empty()) {
                        rows.push(std::mem::take(&mut current_row));
                    } else {
                        current_row.clear();
                    }
                }
                _ => current_field.push(c),
            }
        }
    }

    if in_quotes {
        return Err(CoreError::Validation(
            "Malformed CSV: unclosed quote".to_string(),
        ));
    }

    if !current_field.is_empty() || !current_row.is_empty() {
        current_row.push(current_field.trim().to_string());
        if current_row.iter().any(|cell| !cell.is_empty()) {
            rows.push(current_row);
        }
    }

    Ok(rows)
}

pub fn format_csv_field(value: &str) -> String {
    if value.contains(',') || value.contains('"') || value.contains('\n') || value.contains('\r') {
        format!("\"{}\"", value.replace('"', "\"\""))
    } else {
        value.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cand(id: &str, batch: &str, exp: &str, created: &str, status: &str, qty: i64) -> BatchCandidate {
        BatchCandidate {
            batch_id: id.to_string(),
            batch_number: batch.to_string(),
            expiry_date: exp.to_string(),
            created_at: created.to_string(),
            status: status.to_string(),
            available_qty: qty,
            purchase_cost_minor: 1_000,
            selling_price_minor: 1_500,
        }
    }

    #[test]
    fn fefo_excludes_expired_quarantined_depleted_and_sorts_deterministically() {
        let today = NaiveDate::from_ymd_opt(2026, 11, 29).unwrap();
        let batches = vec![
            cand("b-exp", "EXP01", "2026-11-28", "2026-01-01", "ACTIVE", 50),
            cand("b-quar", "Q01", "2027-01-10", "2026-01-01", "QUARANTINED", 40),
            cand("b-zero", "Z01", "2027-01-05", "2026-01-01", "ACTIVE", 0),
            cand("b-late", "L01", "2027-06-01", "2026-01-01", "ACTIVE", 30),
            cand("b-tie-2", "B02", "2027-02-01", "2026-01-02", "ACTIVE", 15),
            cand("b-tie-1", "B01", "2027-02-01", "2026-01-01", "ACTIVE", 10),
        ];

        let ordered = select_fefo_batches(&batches, today);
        let ids: Vec<&str> = ordered.iter().map(|b| b.batch_id.as_str()).collect();
        assert_eq!(ids, vec!["b-tie-1", "b-tie-2", "b-late"]);

        let alloc = suggest_fefo_allocation(&batches, today, 20).unwrap();
        assert_eq!(alloc.len(), 2);
        assert_eq!(alloc[0].batch_id, "b-tie-1");
        assert_eq!(alloc[0].suggested_qty, 10);
        assert_eq!(alloc[1].batch_id, "b-tie-2");
        assert_eq!(alloc[1].suggested_qty, 10);
    }

    #[test]
    fn csv_parser_handles_quotes_and_commas() {
        let csv = "name,strength,description\r\n\"Panadol, Extra\",500mg,\"Contains \"\"caffeine\"\"\"\r\nAugmentin,625mg,Antibiotic";
        let rows = parse_csv(csv).unwrap();
        assert_eq!(rows.len(), 3);
        assert_eq!(rows[1], vec!["Panadol, Extra", "500mg", "Contains \"caffeine\""]);
        assert_eq!(rows[2], vec!["Augmentin", "625mg", "Antibiotic"]);
    }
}
