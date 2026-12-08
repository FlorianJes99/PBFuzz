use crate::fuzzer::constraints::constraint::Constraint;
use crate::fuzzer::domain::SolutionModel;
use crate::fuzzer::generation::builders::degree_range::clamp_coeffs;
use crate::fuzzer::generation::constraint_errors::ConstraintGenerationError;
use crate::fuzzer::pb_settings::GenericConfig;
use crate::fuzzer::{
    constraints::generic::ArbitraryLengthConstraint,
    domain::Comparison,
    generation::{
        builders::degree_range::compute_degree_range,
        generator_settings::{CoeffRange, DegreeRatio},
        literal_sampler::LiteralSampler,
    },
};

#[derive(Copy, Clone)]
pub struct GenericSettings {
    amount_lits: u32,
    coeff_range: CoeffRange,
    degree_ratio: DegreeRatio,
}

impl From<GenericConfig> for GenericSettings {
    fn from(value: GenericConfig) -> Self {
        Self {
            amount_lits: value.amount_lits,
            coeff_range: value.coeff_bounds.into(),
            degree_ratio: value.degree_bounds.into(),
        }
    }
}

#[derive(Clone, Copy)]
pub struct GenericFromSolutionSettings {
    amount_lits: u32,
    coeff_range: CoeffRange,
}

impl From<GenericConfig> for GenericFromSolutionSettings {
    fn from(value: GenericConfig) -> Self {
        Self {
            amount_lits: value.amount_lits,
            coeff_range: value.coeff_bounds.into(),
        }
    }
}

pub fn generate_generic(
    settings: GenericSettings,
    literal_sampler: &mut LiteralSampler,
) -> Result<ArbitraryLengthConstraint, ConstraintGenerationError> {
    let ids = literal_sampler.get_n_ids_sorted(settings.amount_lits)?;
    let (start_val, end_val) = settings.coeff_range.get_bounds();
    let mut coeffs: Vec<_> = ids
        .iter()
        .map(|_| literal_sampler.sample_without_zero_from_range(start_val, end_val))
        .collect();
    if let Some(max_range) = literal_sampler.max_range_value {
        clamp_coeffs(&mut coeffs, max_range)?;
    }

    let (start_range, end_range) = compute_degree_range(&coeffs, settings.degree_ratio);

    let comparison = Comparison::GrEqual;
    let degree = literal_sampler.sample_degree_from_range_inclusive(start_range, end_range);
    let literals = ids
        .iter()
        .zip(coeffs)
        .map(|(id, c)| id.to_literal(c))
        .collect();
    Ok(ArbitraryLengthConstraint::new(literals, comparison, degree))
}

pub fn create_sat_generic(
    settings: GenericFromSolutionSettings,
    literal_sampler: &mut LiteralSampler,
    model: &SolutionModel,
) -> Result<ArbitraryLengthConstraint, ConstraintGenerationError> {
    let (start_val, end_val) = settings.coeff_range.get_bounds();
    let amount_lits = settings.amount_lits;
    let ids: Vec<_> = literal_sampler.get_n_ids_sorted(amount_lits)?;
    let mut coeffs: Vec<_> = ids
        .iter()
        .map(|_| literal_sampler.sample_without_zero_from_range(start_val, end_val))
        .collect();
    if let Some(max_range) = literal_sampler.max_range_value {
        clamp_coeffs(&mut coeffs, max_range)?;
    }
    let lits: Vec<_> = ids
        .iter()
        .zip(coeffs)
        .map(|(id, c)| id.to_literal(c))
        .collect();
    let comparison = Comparison::GrEqual;
    let (min_lit, sum_lit) = lits
        .iter()
        .filter(|l| model.contains(&l.literal_id))
        .map(|l| l.coeff.into())
        .fold((0, 0), |(min, sum), c| (min.min(c), sum + c));
    let degree = min_lit.min(sum_lit);
    let constraint = ArbitraryLengthConstraint::new(lits, comparison, degree);
    assert!(
        constraint.verify(model).is_ok(),
        "When generating from a sampled solution, every constraint needs to be satisfiable\nModel: {model}\nConstraint: {constraint}"
    );
    Ok(constraint)
}
