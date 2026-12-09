use thiserror::Error;

use crate::fuzzer::{constraints::constraint::ConstraintKind, domain::Comparison};

#[derive(Debug, Error)]
#[error(
    "Constraint violated: evaluated {evaluated}, expected {comp} {expected}\nConstraint: {constr_str}"
)]
pub struct ConstraintViolation {
    pub evaluated: i128,
    pub expected: i128,
    pub comp: Comparison,
    pub constr_str: String,
}

#[derive(Debug, Error)]
#[error("Can not construct constraint of kind '{1}' out of line: {0}")]
pub struct InvalidConstraintConstruction(pub String, pub ConstraintKind);

impl InvalidConstraintConstruction {
    pub fn create_empty_literal(kind: ConstraintKind) -> Self {
        InvalidConstraintConstruction("Constraint has no literals".into(), kind)
    }
}
