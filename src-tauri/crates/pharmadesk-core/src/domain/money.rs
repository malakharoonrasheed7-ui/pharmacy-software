use crate::error::{CoreError, CoreResult};

/// Computes exact integer tax or discount in minor currency units from basis points (10000 bps = 100%).
/// Uses half-up rounding without any floating-point math.
pub fn apply_bps_half_up(amount_minor: i64, rate_bps: i64) -> CoreResult<i64> {
    if rate_bps < 0 {
        return Err(CoreError::Validation(
            "Basis points rate cannot be negative".to_string(),
        ));
    }
    let numerator = (amount_minor as i128)
        .checked_mul(rate_bps as i128)
        .ok_or_else(|| CoreError::Validation("Monetary overflow in bps calculation".to_string()))?;
    let rounded = if numerator >= 0 {
        (numerator + 5_000) / 10_000
    } else {
        (numerator - 5_000) / 10_000
    };
    i64::try_from(rounded)
        .map_err(|_| CoreError::Validation("Monetary result overflow".to_string()))
}

/// Computes `unit_amount_minor * quantity` safely using checked 64-bit integer arithmetic.
pub fn multiply_qty_minor(unit_amount_minor: i64, quantity: i64) -> CoreResult<i64> {
    unit_amount_minor
        .checked_mul(quantity)
        .ok_or_else(|| CoreError::Validation("Line amount overflow".to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_bps_half_up() {
        // 17.00% GST on 100.00 PKR (10000 minor) = 1700 minor
        assert_eq!(apply_bps_half_up(10_000, 1_700).unwrap(), 1_700);
        // 15.50% on 101 minor -> 101 * 1550 / 10000 = 15.655 -> 16
        assert_eq!(apply_bps_half_up(101, 1_550).unwrap(), 16);
        // 50% on 1 minor -> 0.5 -> 1 (half-up)
        assert_eq!(apply_bps_half_up(1, 5_000).unwrap(), 1);
    }

    #[test]
    fn test_multiply_qty_overflow_guard() {
        assert_eq!(multiply_qty_minor(12_500, 4).unwrap(), 50_000);
        assert!(multiply_qty_minor(i64::MAX, 2).is_err());
    }
}
