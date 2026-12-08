use crate::fuzzer::generation::{
    constraint_errors::ConstraintGenerationError, generator_settings::DegreeRatio,
};

/// Finds the lower and upper bound values in a list of coefficients
///
/// Given n coeffs and a fractional lower and upper bound, determine the minimum
/// and maximum value of a range
pub(super) fn compute_degree_range(coeffs: &[i64], degree_ratio: DegreeRatio) -> (i128, i128) {
    assert!(!coeffs.is_empty());
    let sum_negative: i128 = coeffs
        .iter()
        .filter(|&&c| c < 0)
        .map(|c| i128::from(*c))
        .sum();
    let sum_positive: i128 = coeffs
        .iter()
        .filter(|&&c| c > 0)
        .map(|c| i128::from(*c))
        .sum();
    let distance = (sum_positive - sum_negative).abs() as f64;
    let (lower_bound_degree, upper_bound_degree) = degree_ratio.get_bounds();
    let range_start = sum_negative + (lower_bound_degree * distance).floor() as i128;
    let range_end = sum_negative + (upper_bound_degree * distance).ceil() as i128;

    assert!(
        range_start <= range_end,
        "Range start should be smaller than / equal to range end"
    );
    (range_start, range_end)
}

/// Scales `coeffs` in place so that sum(|c|), which is the value range, is <= `max_range`.
/// Keeps signs and the length, and never produces a zero.
pub fn clamp_coeffs(coeffs: &mut [i64], max_range: u128) -> Result<(), ConstraintGenerationError> {
    let n = coeffs.len() as u128;
    if max_range < n {
        return Err(ConstraintGenerationError::InvalidRange(max_range));
    }
    let range: u128 = coeffs.iter().map(|c| u128::from(c.unsigned_abs())).sum();
    if range <= max_range {
        return Ok(());
    }
    let spare_in = range - n; // > 0 because range > max_range >= n
    let spare_out = max_range - n;
    for c in coeffs.iter_mut() {
        debug_assert!(*c != 0);
        let mag = 1 + (u128::from(c.unsigned_abs()) - 1) * spare_out / spare_in;
        // mag <= |c|, so it fits in i64
        *c = if *c < 0 { -(mag as i64) } else { mag as i64 };
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_range_bounds() {
        let degree_ratio = DegreeRatio::new(0.25, 0.5);
        let coeffs = vec![-4, -2, 6, 8];
        let (start, end) = compute_degree_range(&coeffs, degree_ratio);
        assert!(!(start..=end).contains(&-2));
        assert!((start..=end).contains(&-1));

        assert!((start..=end).contains(&4));
        assert!(!(start..=end).contains(&5));
    }
}
