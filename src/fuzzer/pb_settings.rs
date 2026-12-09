use crate::fuzzer::fuzzer_args::GenerationMethodCli;
use crate::fuzzer::helpers::OFFSET;
use std::io;
use std::path::Path;

use std::fmt::Display;

use serde::Deserialize;
use serde::Serialize;
use thiserror::Error;

use crate::fuzzer::grammar::PBKind;

#[derive(Deserialize, Serialize, Copy, Clone)]
pub struct PbConfigFile {
    grammar_kind: PBKind,
    max_value_range: Option<u128>,
    random: GeneratorSettings<RandomBuildersConfig>,
    from_solution: GeneratorSettings<FromSolutionBuildersConfig>,
}

#[derive(Debug, Deserialize, Serialize, Copy, Clone)]
struct RawCoeffBounds {
    coeff_lower: i64,
    coeff_upper: i64,
}

#[derive(Deserialize, Serialize, Copy, Clone)]
#[serde(try_from = "RawCoeffBounds")]
pub struct CoeffBounds {
    coeff_lower: i64,
    coeff_upper: i64,
}

impl CoeffBounds {
    pub fn get_bounds(&self) -> (i64, i64) {
        (self.coeff_lower, self.coeff_upper)
    }
    pub fn get_lower(&self) -> i64 {
        self.coeff_lower
    }

    pub fn get_upper(&self) -> i64 {
        self.coeff_upper
    }
}

#[derive(Debug, Deserialize, Serialize, Copy, Clone)]
struct RawDegreeBounds {
    degree_lower: f64,
    degree_upper: f64,
}

#[derive(Debug, Deserialize, Serialize, Copy, Clone)]
#[serde(try_from = "RawDegreeBounds")]
pub struct DegreeBounds {
    degree_lower: f64,
    degree_upper: f64,
}

impl DegreeBounds {
    pub fn get_lower(&self) -> f64 {
        self.degree_lower
    }

    pub fn get_upper(&self) -> f64 {
        self.degree_upper
    }
}

impl Display for DegreeBounds {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let Self {
            degree_lower,
            degree_upper,
        } = self;
        write!(
            f,
            "{:<OFFSET$}: {degree_lower}..={degree_upper}",
            "Degree range"
        )
    }
}

#[derive(Debug, Error)]
enum InvalidDegreeRange {
    #[error("Float value must be betwenn 0 and 1, but was: {0}")]
    InvalidFloat(f64),
    #[error("Invalid degree range: {} <= {}", .0.degree_upper, .0.degree_lower)]
    InvalidRange(RawDegreeBounds),
}

impl TryFrom<RawDegreeBounds> for DegreeBounds {
    type Error = InvalidDegreeRange;

    fn try_from(value: RawDegreeBounds) -> Result<Self, Self::Error> {
        let valid_range = 0.0..=1.0;
        let (lower, upper) = (value.degree_lower, value.degree_upper);
        if !valid_range.contains(&lower) {
            return Err(InvalidDegreeRange::InvalidFloat(lower));
        }
        if !valid_range.contains(&upper) {
            return Err(InvalidDegreeRange::InvalidFloat(upper));
        }
        if upper <= lower {
            return Err(InvalidDegreeRange::InvalidRange(value));
        }
        Ok(DegreeBounds {
            degree_lower: lower,
            degree_upper: upper,
        })
    }
}

impl Display for CoeffBounds {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let Self {
            coeff_lower,
            coeff_upper,
        } = self;
        write!(
            f,
            "{:<OFFSET$}: {coeff_lower}..={coeff_upper}",
            "Coefficient bounds"
        )
    }
}

#[derive(Debug, Error)]
#[error("Invalid coefficient range: upper {} <= lower {}", .0.coeff_lower, .0.coeff_upper)]
struct InvalidCoeffRange(RawCoeffBounds);

impl TryFrom<RawCoeffBounds> for CoeffBounds {
    type Error = InvalidCoeffRange;

    fn try_from(value: RawCoeffBounds) -> Result<Self, Self::Error> {
        if value.coeff_upper <= value.coeff_lower {
            Err(InvalidCoeffRange(value))
        } else {
            Ok(CoeffBounds {
                coeff_lower: value.coeff_lower,
                coeff_upper: value.coeff_upper,
            })
        }
    }
}

#[derive(Deserialize, Serialize, Copy, Clone, Default)]
pub enum SampleDistribution {
    #[default]
    Uniform,
    Normal,
}

impl Display for SampleDistribution {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{}",
            match self {
                Self::Uniform => "Uniform",
                Self::Normal => "Normal",
            }
        )
    }
}

#[derive(Deserialize, Serialize, Copy, Clone)]
pub struct ObjectiveSettings {
    pub amount_lits_min_term: u32,
    #[serde(flatten)]
    pub coeff_bounds: CoeffBounds,
    pub coeff_distr: SampleDistribution,
}

impl Display for ObjectiveSettings {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let Self {
            amount_lits_min_term,
            coeff_bounds,
            coeff_distr,
        } = self;
        writeln!(
            f,
            "{:<OFFSET$}: {amount_lits_min_term}",
            "Length of constraint"
        )?;
        writeln!(f, "{}", coeff_bounds)?;
        write!(f, "{:<OFFSET$}: {coeff_distr}", "Coefficient distribution")
    }
}

/// This struct holds all possible configuration parameters for the generation of a random grammar
#[derive(Copy, Clone, Serialize, Deserialize)]
pub struct GeneratorSettings<B: Display> {
    /// maximal amount of different variables used in the grammar
    pub max_vars: u32,
    objective_settings: ObjectiveSettings,
    /// different methods to determine when to stop generation of constraints
    cancel_condition: CancelCondition,
    builders_config: B,
}

#[derive(Deserialize, Serialize, Copy, Clone)]
pub struct BuilderEntry<C: Display> {
    pub weight: u32,
    #[serde(flatten)]
    pub settings: C,
}

impl<C: Display> Display for BuilderEntry<C> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let Self { weight, settings } = self;
        writeln!(f, "{:<OFFSET$}: {weight}", "Weight")?;
        write!(f, "{settings}")
    }
}

#[derive(Deserialize, Serialize, Copy, Clone)]
pub struct RandomBuildersConfig {
    pub three_literal: BuilderEntry<ThreeLiteralConfig>,
    pub cardinality: BuilderEntry<CardinalityConfig>,
    pub generic: BuilderEntry<GenericConfig>,
    pub exactly_one: BuilderEntry<ExactlyOneConfig>,
    pub doubling_pairs: BuilderEntry<DoublingPairsConfig>,
}

impl Display for RandomBuildersConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let Self {
            three_literal,
            cardinality,
            generic,
            exactly_one,
            doubling_pairs,
        } = self;
        writeln!(f, "Three literal constraint:")?;
        writeln!(f, "{three_literal}")?;
        writeln!(f)?;
        writeln!(f, "Cardinality constraint:")?;
        writeln!(f, "{cardinality}")?;
        writeln!(f)?;
        writeln!(f, "Arbitrary length constraint:")?;
        writeln!(f, "{generic}")?;
        writeln!(f)?;
        writeln!(f, "Exactly one constraint:")?;
        writeln!(f, "{exactly_one}")?;
        writeln!(f)?;
        writeln!(f, "Doubling pairs constraint:")?;
        write!(f, "{doubling_pairs}")
    }
}

#[derive(Clone, Copy, Serialize, Deserialize)]
pub struct FromSolutionBuildersConfig {
    pub generic: BuilderEntry<GenericConfig>,
    pub doubling_pairs: BuilderEntry<DoublingPairsConfig>,
}

impl Display for FromSolutionBuildersConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let Self {
            generic,
            doubling_pairs,
        } = self;
        writeln!(f, "Generic constraint:")?;
        writeln!(f, "{generic}")?;
        writeln!(f)?;
        writeln!(f, "Doubling pairs constraint:")?;
        write!(f, "{doubling_pairs}")
    }
}

#[derive(Deserialize, Serialize, Copy, Clone)]
pub struct ThreeLiteralConfig {
    #[serde(flatten)]
    pub coeff_bounds: CoeffBounds,
    #[serde(flatten)]
    pub degree_bounds: DegreeBounds,
}

impl Display for ThreeLiteralConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let Self {
            coeff_bounds,
            degree_bounds,
        } = self;
        writeln!(f, "{coeff_bounds}")?;
        write!(f, "{degree_bounds}")
    }
}

#[derive(Deserialize, Serialize, Copy, Clone)]
pub struct GenericConfig {
    pub amount_lits: u32,
    #[serde(flatten)]
    pub coeff_bounds: CoeffBounds,
    #[serde(flatten)]
    pub degree_bounds: DegreeBounds,
}

impl Display for GenericConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let Self {
            amount_lits,
            coeff_bounds,
            degree_bounds,
        } = self;
        writeln!(f, "{:<OFFSET$}: {amount_lits}", "Literals per constraint")?;
        writeln!(f, "{coeff_bounds}")?;
        write!(f, "{degree_bounds}")
    }
}

#[derive(Deserialize, Serialize, Copy, Clone)]
pub struct CardinalityConfig {
    pub amount_lits: u32,
    #[serde(flatten)]
    pub degree_bounds: DegreeBounds,
}

impl Display for CardinalityConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let Self {
            amount_lits,
            degree_bounds,
        } = self;
        writeln!(f, "{:<OFFSET$}: {amount_lits}", "Literals per constraint")?;
        write!(f, "{degree_bounds}")
    }
}

#[derive(Deserialize, Serialize, Copy, Clone)]
pub struct ExactlyOneConfig {
    pub amount_lits: u32,
}

impl Display for ExactlyOneConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let Self { amount_lits } = self;
        write!(f, "{:<OFFSET$}: {amount_lits}", "Literals per constraint")
    }
}

#[derive(Deserialize, Serialize, Copy, Clone)]
pub struct DoublingPairsConfig {
    pub amount_pairs: u32,
}

impl Display for DoublingPairsConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let Self { amount_pairs } = self;
        let amount_lits = amount_pairs * 2;
        write!(f, "{:<OFFSET$}: {amount_lits}", "Literals per constraint")
    }
}

impl PbConfigFile {
    pub fn load_from_file(file: &Path) -> io::Result<Self> {
        let data = std::fs::read_to_string(file)?;
        toml::from_str(&data).map_err(io::Error::other)
    }

    pub fn generate_settings(self, generation_method: GenerationMethod) -> PbSetting {
        let PbConfigFile {
            grammar_kind,
            random,
            from_solution,
            max_value_range,
        } = self;
        let generation_method = match generation_method {
            GenerationMethod::Random => GenerationMethodWithSettings::Random(random),
            GenerationMethod::FromSolution => {
                GenerationMethodWithSettings::FromSolution(from_solution)
            }
        };
        PbSetting {
            grammar_kind,
            max_value_range,
            generation_method,
        }
    }
}

impl Display for PbConfigFile {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let PbConfigFile {
            grammar_kind,
            max_value_range,
            random,
            from_solution,
        } = self;
        writeln!(f, "{:<OFFSET$}: {}", "Mode", grammar_kind)?;
        writeln!(f)?;
        writeln!(
            f,
            "{:<OFFSET$}: {}",
            "Maximum value for coeff range",
            max_value_range
                .map(|v| v.to_string())
                .unwrap_or("NO LIMIT".to_string())
        )?;
        writeln!(f)?;
        writeln!(f, "Settings used for random constraint generation:")?;
        writeln!(f, "{}", random)?;
        writeln!(f)?;
        writeln!(
            f,
            "Settings used for constraint generation from existing solution:"
        )?;
        write!(f, "{}", from_solution)
    }
}

#[derive(Clone, Copy)]
pub enum GenerationMethodWithSettings {
    Random(GeneratorSettings<RandomBuildersConfig>),
    FromSolution(GeneratorSettings<FromSolutionBuildersConfig>),
}

impl GenerationMethodWithSettings {
    pub fn get_max_vars(&self) -> u32 {
        match self {
            GenerationMethodWithSettings::Random(generator_settings) => generator_settings.max_vars,
            GenerationMethodWithSettings::FromSolution(generator_settings) => {
                generator_settings.max_vars
            }
        }
    }

    pub fn get_objective_settings(&self) -> ObjectiveSettings {
        match self {
            GenerationMethodWithSettings::Random(gs) => gs.objective_settings,
            GenerationMethodWithSettings::FromSolution(gs) => gs.objective_settings,
        }
    }

    pub fn get_literals_min_objective(&self) -> u32 {
        match self {
            GenerationMethodWithSettings::Random(generator_settings) => {
                generator_settings.objective_settings.amount_lits_min_term
            }
            GenerationMethodWithSettings::FromSolution(generator_settings) => {
                generator_settings.objective_settings.amount_lits_min_term
            }
        }
    }

    pub fn get_cancel_condition(&self) -> &CancelCondition {
        match self {
            GenerationMethodWithSettings::Random(generator_settings) => {
                &generator_settings.cancel_condition
            }
            GenerationMethodWithSettings::FromSolution(generator_settings) => {
                &generator_settings.cancel_condition
            }
        }
    }
}

#[derive(Copy, Clone)]
pub struct PbSetting {
    /// which type of grammar we want to generate: PBS | PBO
    grammar_kind: PBKind,
    max_value_range: Option<u128>,
    generation_method: GenerationMethodWithSettings,
}

impl PbSetting {
    pub fn get_max_vars(&self) -> u32 {
        self.generation_method.get_max_vars()
    }

    pub fn get_max_value_range(&self) -> Option<u128> {
        self.max_value_range
    }

    pub fn get_generator_settings(&self) -> GenerationMethodWithSettings {
        self.generation_method
    }

    pub fn get_problem_kind(&self) -> &PBKind {
        &self.grammar_kind
    }

    pub fn get_generation_method(&self) -> &GenerationMethod {
        match self.generation_method {
            GenerationMethodWithSettings::Random(_) => &GenerationMethod::Random,
            GenerationMethodWithSettings::FromSolution(_) => &GenerationMethod::FromSolution,
        }
    }
}

#[derive(Debug, Copy, Clone, Serialize, Deserialize)]
pub enum CancelCondition {
    CountUnsat { max_unsat_assignments: u64 },
    CountConstraints { max_constraints: u64 },
}

impl Display for CancelCondition {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CancelCondition::CountUnsat {
                max_unsat_assignments,
            } => write!(
                f,
                "{:<OFFSET$}: {}",
                "Max unsat assignments", max_unsat_assignments
            ),
            CancelCondition::CountConstraints { max_constraints } => {
                write!(f, "{:<OFFSET$}: {}", "Max constraints", max_constraints)
            }
        }
    }
}

#[derive(Debug, Copy, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum GenerationMethod {
    Random,
    FromSolution,
}

impl From<GenerationMethodCli> for GenerationMethod {
    fn from(value: GenerationMethodCli) -> Self {
        match value {
            GenerationMethodCli::Random => GenerationMethod::Random,
            GenerationMethodCli::FromSolution => GenerationMethod::FromSolution,
        }
    }
}

impl Display for GenerationMethod {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            GenerationMethod::Random => write!(f, "Random"),
            GenerationMethod::FromSolution => write!(f, "From solution"),
        }
    }
}

impl<B: Display + Clone + Copy> GeneratorSettings<B> {
    pub fn get_cancel_condition(&self) -> &CancelCondition {
        &self.cancel_condition
    }

    pub fn get_builder_config(&self) -> &B {
        &self.builders_config
    }
}

impl<B: Display> Display for GeneratorSettings<B> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let GeneratorSettings {
            max_vars,
            objective_settings,
            cancel_condition,
            builders_config,
        } = self;
        writeln!(f, "{:<OFFSET$}: {}", "Max used vars", max_vars)?;
        writeln!(f, "{}", objective_settings)?;
        writeln!(f, "{}", cancel_condition)?;
        writeln!(f)?;
        write!(f, "{builders_config}")
    }
}
