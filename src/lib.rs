//! Calculation engines shared by the desktop calculator and the command-line
//! evaluator. Nothing here depends on the user interface.

pub mod currency;
pub mod dates;
pub mod expr;
pub mod format;
pub mod plot;
pub mod precise;
pub mod programmer;
pub mod standard;
pub mod units;

/// The licenses of the libraries built into the programs, in sections that
/// [`LICENSE_RULE`] separates. `packaging/third-party-licenses.py` writes it.
pub const THIRD_PARTY_LICENSES: &str = include_str!("../licenses/THIRD-PARTY.txt");
pub const LICENSE_RULE: &str =
    "\n========================================================================\n";

/// Why a keypad calculation has no value, in the words Windows Calculator
/// shows. The desktop app translates [`CalcError::english`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CalcError {
    DivideByZero,
    Undefined,
    InvalidInput,
    Overflow,
}

impl CalcError {
    pub fn english(self) -> &'static str {
        match self {
            Self::DivideByZero => "Cannot divide by zero",
            Self::Undefined => "Result is undefined",
            Self::InvalidInput => "Invalid input",
            Self::Overflow => "Overflow",
        }
    }
}

impl From<precise::EvalError> for CalcError {
    fn from(error: precise::EvalError) -> Self {
        match error {
            precise::EvalError::DivisionByZero => Self::DivideByZero,
            precise::EvalError::OutOfRange => Self::Overflow,
            precise::EvalError::Undefined
            | precise::EvalError::UnknownVariable(_)
            | precise::EvalError::UnknownFunction(..)
            | precise::EvalError::WrongArgumentCount { .. }
            | precise::EvalError::InvalidExpression => Self::InvalidInput,
        }
    }
}

/// The unit for trigonometric arguments and results.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Angle {
    #[default]
    Degrees,
    Radians,
    Gradians,
}

impl Angle {
    /// The unit that the angle button switches to next.
    pub fn next(self) -> Self {
        match self {
            Self::Degrees => Self::Radians,
            Self::Radians => Self::Gradians,
            Self::Gradians => Self::Degrees,
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Self::Degrees => "DEG",
            Self::Radians => "RAD",
            Self::Gradians => "GRAD",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn third_party_licenses_split_into_sections() {
        let sections: Vec<&str> = THIRD_PARTY_LICENSES.split(LICENSE_RULE).collect();
        assert!(sections.len() > 10);
        assert!(sections[0].contains("\nbigdecimal: "));
    }
}
