//! Calculation engines shared by the desktop calculator and the command-line
//! evaluator. Nothing here depends on the user interface.

pub mod expr;
pub mod precise;
pub mod standard;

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
