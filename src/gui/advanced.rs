#[path = "graph.rs"]
mod graph;
#[path = "programmer.rs"]
mod programmer;
#[path = "scientific.rs"]
mod scientific;

pub(super) use graph::Graph;
pub(super) use programmer::Programmer;
pub(super) use scientific::Scientific;

use rustcalc::{precise, Angle};

fn normalize(expression: &str) -> String {
    expression
        .replace(['×', '·'], "*")
        .replace('÷', "/")
        .replace('−', "-")
        .replace('π', "pi")
        .replace('√', "sqrt")
        .replace('²', "^2")
        .replace('³', "^3")
}

#[cfg(test)]
fn evaluate(expression: &str, angle: Angle) -> Result<f64, &'static str> {
    use bigdecimal::ToPrimitive;
    precise::compute(&normalize(expression), angle)
        .and_then(|v| v.to_f64())
        .ok_or("Invalid input")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn evaluates_parentheses_trigonometry_and_factorial() {
        assert_eq!(evaluate("(2 + 3)*4", Angle::Degrees), Ok(20.0));
        assert!((evaluate("sin(90)", Angle::Degrees).unwrap() - 1.0).abs() < 1e-12);
        assert_eq!(evaluate("fact(5) + log(100)", Angle::Radians), Ok(122.0));
        assert_eq!(evaluate("root(-8,3)", Angle::Radians), Ok(-2.0));
    }
}
