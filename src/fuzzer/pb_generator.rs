use crate::fuzzer::domain::Literal;
use crate::fuzzer::generation::constraint_errors::ConstraintGenerationError;
use crate::fuzzer::generation::from_solution_generator::FromSolutionGenerator;
use crate::fuzzer::helpers::FuzzRng;
use crate::fuzzer::pb_settings::{GenerationMethodWithSettings, SampleDistribution};
use crate::fuzzer::{
    app_info::MetaData,
    constraints::constraint::Constraint,
    domain::{LiteralIdent, Objective},
    generation::{
        from_solution_generator::FromSolutionData, literal_sampler::LiteralSampler,
        random_constraints_generator::RandomConstraintGenerator,
    },
    grammar::{GenerationSource, PBGrammar, PBKind},
    pb_settings::{CancelCondition, PbSetting},
};
use itertools::Itertools;
use log::info;
use std::time::Instant;
use thiserror::Error;

use rand::{SeedableRng, seq::IndexedRandom};

pub struct PBGenerator {
    seed: u64,
    literal_sampler: LiteralSampler,
    settings: PbSetting,
}

impl PBGenerator {
    fn new(seed: u64, settings: PbSetting) -> Self {
        let literal_sampler = LiteralSampler::new(
            FuzzRng::seed_from_u64(seed),
            settings.get_max_vars(),
            settings.get_max_value_range(),
        );
        Self {
            seed,
            literal_sampler,
            settings,
        }
    }

    pub fn create_grammar(
        seed: u64,
        settings: PbSetting,
        program_info: MetaData,
    ) -> Result<PBGrammar, PbGenerationError> {
        Self::new(seed, settings)
            .random_grammar(program_info)
            .map_err(|e| PbGenerationError {
                seed,
                error_type: e,
            })
    }

    fn random_grammar(
        &mut self,
        program_info: super::app_info::MetaData,
    ) -> Result<PBGrammar, ConstraintGenerationError> {
        let start = Instant::now();
        match self
            .settings
            .get_generator_settings()
            .get_cancel_condition()
        {
            CancelCondition::CountUnsat {
                max_unsat_assignments,
            } => {
                info!(
                    "Generating a maximum of {} unsat assignments",
                    max_unsat_assignments
                );
                let (constraints, current_unsat) =
                    self.generate_until_max_unsat(*max_unsat_assignments)?;
                let distinct_literal_ids: Vec<LiteralIdent> = distinct_literal_ids(&constraints);
                let min_constraint = match self.settings.get_problem_kind() {
                    PBKind::PBS => Option::None,
                    PBKind::PBO => Some(self.generate_min_function(&distinct_literal_ids)),
                };
                Ok(PBGrammar::new(
                    program_info,
                    self.seed,
                    distinct_literal_ids.len() as u32,
                    constraints,
                    min_constraint,
                    start.elapsed(),
                    crate::fuzzer::grammar::GenerationSource::Random {
                        amount_unsat_assignments: Option::Some(current_unsat),
                    },
                ))
            }
            CancelCondition::CountConstraints { max_constraints } => {
                info!("Generating {} constraints", max_constraints);
                match self.settings.get_generator_settings() {
                    GenerationMethodWithSettings::FromSolution(generator_settings) => {
                        let generator = FromSolutionGenerator::new(
                            *generator_settings.get_builder_config(),
                            *max_constraints,
                        );
                        let FromSolutionData {
                            constraints,
                            solution,
                        } = generator.generate_from_solution(&mut self.literal_sampler)?;
                        let distinct_literal_ids: Vec<LiteralIdent> =
                            distinct_literal_ids(&constraints);
                        let min_constraint = match self.settings.get_problem_kind() {
                            PBKind::PBS => Option::None,
                            PBKind::PBO => Some(self.generate_min_function(&distinct_literal_ids)),
                        };
                        let objective = min_constraint.as_ref().map(|obj| {
                            obj.get_literals()
                                .iter()
                                .filter(|l| solution.contains(&l.literal_id))
                                .map(|l| l.coeff as i128)
                                .sum::<i128>()
                                .into()
                        });
                        Ok(PBGrammar::new(
                            program_info,
                            self.seed,
                            distinct_literal_ids.len() as u32,
                            constraints,
                            min_constraint,
                            start.elapsed(),
                            GenerationSource::FromSolution {
                                model: solution,
                                objective,
                            },
                        ))
                    }

                    GenerationMethodWithSettings::Random(generator_settings) => {
                        let builder_config = generator_settings.get_builder_config();
                        let random_generator = RandomConstraintGenerator::new(*builder_config);
                        let constraints: Vec<_> = (0..*max_constraints)
                            .map(|_| {
                                random_generator
                                    .generate_random_constraint(&mut self.literal_sampler)
                            })
                            .collect::<Result<_, _>>()?;
                        assert_eq!(*max_constraints, constraints.len() as u64);

                        let distinct_literal_ids: Vec<LiteralIdent> =
                            distinct_literal_ids(&constraints);
                        let min_constraint = match self.settings.get_problem_kind() {
                            PBKind::PBS => Option::None,
                            PBKind::PBO => Some(self.generate_min_function(&distinct_literal_ids)),
                        };
                        Ok(PBGrammar::new(
                            program_info,
                            self.seed,
                            distinct_literal_ids.len() as u32,
                            constraints,
                            min_constraint,
                            start.elapsed(),
                            GenerationSource::Random {
                                amount_unsat_assignments: Option::None,
                            },
                        ))
                    }
                }
            }
        }
    }

    fn generate_until_max_unsat(
        &mut self,
        max_unsat_assignments: u64,
    ) -> Result<(Vec<Box<dyn Constraint>>, u64), ConstraintGenerationError> {
        let generator_settings = match self.settings.get_generator_settings() {
            GenerationMethodWithSettings::Random(generator_settings) => generator_settings,
            GenerationMethodWithSettings::FromSolution(_) => panic!("Not supported"),
        };
        let random_generator =
            RandomConstraintGenerator::new(*generator_settings.get_builder_config());
        let mut constraints: Vec<Box<dyn Constraint>> = vec![];
        let mut current_unsat = 0;
        while current_unsat <= max_unsat_assignments {
            let c = random_generator
                .generate_random_constraint_with_unsat_count(&mut self.literal_sampler)?;
            let unsat_for_c = c.amount_unsat_assignments();
            current_unsat += unsat_for_c as u64;
            constraints.push(c);
        }
        Ok((constraints, current_unsat))
    }

    fn generate_min_function(&mut self, possible_vars: &[LiteralIdent]) -> Objective {
        let obj_settings = self
            .settings
            .get_generator_settings()
            .get_objective_settings();
        let (start_val, end_val) = obj_settings.coeff_bounds.get_bounds();
        let mean = (start_val as f64 + end_val as f64) / 2.0;
        let std_dev = (end_val as f64 - start_val as f64) / 6.0;
        let mut literals = possible_vars
            .sample(
                &mut self.literal_sampler.rand,
                obj_settings.amount_lits_min_term as usize,
            )
            .sorted()
            .map(|id| {
                let coeff = match obj_settings.coeff_distr {
                    SampleDistribution::Uniform => self
                        .literal_sampler
                        .sample_without_zero_from_range(start_val, end_val),
                    SampleDistribution::Normal => self
                        .literal_sampler
                        .sample_normal_clamped_without_zero(start_val, end_val, mean, std_dev),
                };
                id.to_literal(coeff)
            })
            .collect();
        if let Some(max_value_range) = self.settings.get_max_value_range() {
            literals = clamp_to_range(literals, max_value_range);
        }
        Objective::new(literals)
    }
}

fn clamp_to_range(mut lits: Vec<Literal>, max_value_range: u128) -> Vec<Literal> {
    debug_assert!(
        max_value_range > lits.len() as u128,
        "range {max_value_range} < {} literals",
        lits.len() as u128
    );
    let range: u128 = lits
        .iter()
        .map(|l| i128::from(l.coeff).unsigned_abs())
        .sum();
    if max_value_range >= range {
        return lits;
    }
    let n = lits.len() as u128;
    let spare_in = range - n;
    let spare_out = max_value_range - n;

    for l in lits.iter_mut() {
        let c = i128::from(l.coeff);
        debug_assert!(c != 0, "input coefficients must be non-zero");
        let mag = 1 + (c.unsigned_abs() - 1) * spare_out / spare_in;
        let scaled = if c < 0 { -(mag as i128) } else { mag as i128 };
        l.coeff = scaled.try_into().expect("|scaled| <= |c|, so it fits");
    }
    lits
}

fn distinct_literal_ids(constraints: &[Box<dyn Constraint>]) -> Vec<LiteralIdent> {
    constraints
        .iter()
        .flat_map(|c| c.literals())
        .map(|a| a.literal_id)
        .unique()
        .collect()
}

#[derive(Debug, Error)]
#[error("Error while generating pb problem with seed {seed}: {error_type}")]
pub struct PbGenerationError {
    seed: u64,
    #[source]
    error_type: ConstraintGenerationError,
}
