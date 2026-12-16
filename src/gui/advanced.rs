#[path = "graph.rs"]
mod graph;
#[path = "precise.rs"]
mod precise;
#[path = "programmer.rs"]
mod programmer;
#[path = "scientific.rs"]
mod scientific;

pub(super) use graph::Graph;
pub(super) use programmer::Programmer;
pub(super) use scientific::Scientific;

use meval::Context;
use std::f64::consts::PI;

#[derive(Clone, Copy, PartialEq, Eq, Default)]
enum Angle {
    #[default]
    Degrees,
    Radians,
    Gradians,
}

impl Angle {
    fn next(self) -> Self {
        match self {
            Self::Degrees => Self::Radians,
            Self::Radians => Self::Gradians,
            Self::Gradians => Self::Degrees,
        }
    }

    fn title(self) -> &'static str {
        match self {
            Self::Degrees => "DEG",
            Self::Radians => "RAD",
            Self::Gradians => "GRAD",
        }
    }

    fn ratio(self) -> f64 {
        match self {
            Self::Degrees => PI / 180.0,
            Self::Radians => 1.0,
            Self::Gradians => PI / 200.0,
        }
    }
}

fn functions(angle: Angle) -> Context<'static> {
    let mut context = Context::new();
    let ratio = angle.ratio();
    // Avoid residuals at exact multiples of a quarter turn.
    let quarter = match angle {
        Angle::Degrees => 90.,
        Angle::Gradians => 100.,
        Angle::Radians => PI / 2.,
    };
    let sin = move |x: f64| {
        if x % (2. * quarter) == 0. {
            0.
        } else {
            (x * ratio).sin()
        }
    };
    let cos = move |x: f64| {
        if x.abs() % (2. * quarter) == quarter {
            0.
        } else {
            (x * ratio).cos()
        }
    };
    context.func("sin", sin);
    context.func("cos", cos);
    context.func("tan", move |x| {
        if cos(x) == 0. {
            f64::NAN
        } else {
            sin(x) / cos(x)
        }
    });
    context.func("asin", move |x| x.asin() / ratio);
    context.func("acos", move |x| x.acos() / ratio);
    context.func("atan", move |x| x.atan() / ratio);
    context.func("sinh", f64::sinh);
    context.func("cosh", f64::cosh);
    context.func("tanh", f64::tanh);
    context.func("asinh", f64::asinh);
    context.func("acosh", f64::acosh);
    context.func("atanh", f64::atanh);
    context.func("sec", move |x| cos(x).recip());
    context.func("csc", move |x| sin(x).recip());
    context.func("cot", move |x| cos(x) / sin(x));
    context.func("asec", move |x| x.recip().acos() / ratio);
    context.func("acsc", move |x| x.recip().asin() / ratio);
    context.func("acot", move |x| 1.0_f64.atan2(x) / ratio);
    context.func("sech", |x| x.cosh().recip());
    context.func("csch", |x| x.sinh().recip());
    context.func("coth", |x| x.tanh().recip());
    context.func("asech", |x| x.recip().acosh());
    context.func("acsch", |x| x.recip().asinh());
    context.func("acoth", |x| x.recip().atanh());
    context.func("log", f64::log10);
    context.func("log2", f64::log2);
    context.func("floor", f64::floor);
    context.func("ceil", f64::ceil);
    context.func("trunc", f64::trunc);
    context.func("frac", f64::fract);
    context.func("dms", |x| {
        let a = x.abs();
        let m = a.fract() * 60.;
        (a.floor() + m.floor() / 100. + m.fract() * 60. / 10000.).copysign(x)
    });
    context.func("degrees", |x| {
        let a = x.abs();
        let m = (a.fract() * 100. * 1e10).round() / 1e10;
        (a.floor() + m.floor() / 60. + m.fract() * 100. / 3600.).copysign(x)
    });
    context.func("fact", |x| {
        if (0.0..=170.0).contains(&x) && x.fract() == 0.0 {
            (1..=x as u32).map(f64::from).product()
        } else {
            f64::NAN
        }
    });
    context.func("cbrt", f64::cbrt);
    context.func2("root", |x, n| {
        if x < 0.0 && n.fract() == 0.0 && n % 2.0 != 0.0 {
            -(-x).powf(1.0 / n)
        } else {
            x.powf(1.0 / n)
        }
    });
    context.func2("logbase", f64::log);
    context
}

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

fn evaluate(expression: &str, angle: Angle) -> Result<f64, &'static str> {
    let expression = normalize(expression.trim());
    let result =
        meval::eval_str_with_context(expression, functions(angle)).map_err(|_| "Invalid input")?;
    if result.is_nan() {
        Err("Invalid input")
    } else if !result.is_finite() {
        Err("Overflow")
    } else {
        Ok(result)
    }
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
