use crate::fuzzer::generation::builders::degree_range::clamp_coeffs;
use crate::fuzzer::generation::constraint_errors::ConstraintGenerationError;
use crate::fuzzer::pb_settings::ThreeLiteralConfig;
use crate::fuzzer::{
    constraints::three_literals::ThreeLiteralConstraint,
    domain::Comparison,
    generation::{
        builders::degree_range::compute_degree_range,
        generator_settings::{CoeffRange, DegreeRatio},
        literal_sampler::LiteralSampler,
    },
};

#[derive(Clone, Copy)]
pub struct ThreeLiteralSettings {
    coeff_range: CoeffRange,
    degree_ratio: DegreeRatio,
}

impl From<ThreeLiteralConfig> for ThreeLiteralSettings {
    fn from(value: ThreeLiteralConfig) -> Self {
        Self {
            coeff_range: value.coeff_bounds.into(),
            degree_ratio: value.degree_bounds.into(),
        }
    }
}

pub fn generate_three_literal(
    settings: ThreeLiteralSettings,
    literal_sampler: &mut LiteralSampler,
) -> Result<ThreeLiteralConstraint, ConstraintGenerationError> {
    let (start_val, end_val) = settings.coeff_range.get_bounds();
    let ids = literal_sampler.get_three_ids_sorted()?;
    let mut coeffs =
        ids.map(|_| literal_sampler.sample_without_zero_from_range(start_val, end_val));
    if let Some(max_range) = literal_sampler.max_range_value {
        clamp_coeffs(&mut coeffs, max_range)?;
    }
    let (start_range, end_range) = compute_degree_range(&coeffs, settings.degree_ratio);
    let literals = std::array::from_fn(|i| ids[i].to_literal(coeffs[i]));
    let comparison = Comparison::GrEqual;
    Ok(ThreeLiteralConstraint::new(
        literals,
        comparison,
        literal_sampler.sample_degree_from_range_inclusive(start_range, end_range),
    ))
}
