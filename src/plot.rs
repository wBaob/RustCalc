//! Fast evaluation for graphs.
//!
//! A graph needs thousands of values for every frame that pans or zooms, and
//! only to within a fraction of a pixel. [`Program`] computes them in `f64`
//! and carries a bound on the rounding error through every operation. When
//! the bound is too wide for a plot, or can't tell the sign of the value, it
//! gives up, and the caller asks the exact decimal engine instead.

use crate::Angle;
use crate::expr::{Expr, Op, Token};
use crate::precise::function_name;
use bigdecimal::ToPrimitive;

/// The error bound a value may have, relative to its size or to 1.
const TOLERANCE: f64 = 1e-10;
const EPSILON: f64 = f64::EPSILON;

#[derive(Clone, Copy, Debug)]
enum Function {
    Abs,
    Acos,
    Asin,
    Atan,
    Cbrt,
    Ceil,
    Cos,
    Cosh,
    Cot,
    Csc,
    Exp,
    Floor,
    Frac,
    Ln,
    Log,
    Log2,
    Round,
    Sec,
    Sin,
    Sinh,
    Sqrt,
    Tan,
    Tanh,
    Trunc,
}

#[derive(Clone, Copy, Debug)]
enum Step {
    Constant(f64, f64),
    X,
    Y,
    Negate,
    Binary(Op),
    Unary(Function),
    Minimum,
    Maximum,
}

/// An expression in `x` and `y`, ready for quick evaluation.
#[derive(Debug)]
pub struct Program {
    steps: Vec<Step>,
}

/// A value and a bound on its absolute error.
#[derive(Clone, Copy)]
struct Bounded(f64, f64);

impl Program {
    /// The program for `expr`, or `None` if it uses anything that only the
    /// decimal engine computes, such as factorials.
    pub fn new(expr: &Expr) -> Option<Self> {
        let mut steps = Vec::with_capacity(expr.tokens().len());
        for token in expr.tokens() {
            steps.push(match token {
                Token::Number(n) => {
                    let value = n.to_f64().filter(|v| v.is_finite())?;
                    // Small whole numbers are exact in binary.
                    let exact = value.fract() == 0.0 && value.abs() < 9e15 && n.is_integer();
                    Step::Constant(value, if exact { 0.0 } else { value.abs() * EPSILON })
                }
                Token::Var(name) => match name.as_str() {
                    "x" => Step::X,
                    "y" => Step::Y,
                    "pi" | "Pi" | "PI" => {
                        Step::Constant(std::f64::consts::PI, std::f64::consts::PI * EPSILON)
                    }
                    "e" => Step::Constant(std::f64::consts::E, std::f64::consts::E * EPSILON),
                    _ => return None,
                },
                Token::Negate => Step::Negate,
                Token::Binary(op) => Step::Binary(*op),
                Token::Func(name, arguments) => match (function_name(name)?, *arguments) {
                    ("min", 2) => Step::Minimum,
                    ("max", 2) => Step::Maximum,
                    ("pow", 2) => Step::Binary(Op::Pow),
                    (name, 1) => Step::Unary(match name {
                        "abs" => Function::Abs,
                        "acos" => Function::Acos,
                        "asin" => Function::Asin,
                        "atan" => Function::Atan,
                        "cbrt" => Function::Cbrt,
                        "ceil" => Function::Ceil,
                        "cos" => Function::Cos,
                        "cosh" => Function::Cosh,
                        "cot" => Function::Cot,
                        "csc" => Function::Csc,
                        "exp" => Function::Exp,
                        "floor" => Function::Floor,
                        "frac" => Function::Frac,
                        "ln" => Function::Ln,
                        "log" => Function::Log,
                        "log2" => Function::Log2,
                        "round" => Function::Round,
                        "sec" => Function::Sec,
                        "sin" => Function::Sin,
                        "sinh" => Function::Sinh,
                        "sqrt" => Function::Sqrt,
                        "tan" => Function::Tan,
                        "tanh" => Function::Tanh,
                        "trunc" => Function::Trunc,
                        _ => return None,
                    }),
                    _ => return None,
                },
            });
        }
        Some(Self { steps })
    }

    /// The value at `(x, y)` within a relative error of 1e-10, NaN when it
    /// certainly has none, or `None` when binary arithmetic can't promise
    /// either. `stack` is scratch space that callers reuse between points.
    pub fn evaluate(
        &self,
        angle: Angle,
        x: Option<f64>,
        y: Option<f64>,
        stack: &mut Vec<(f64, f64)>,
    ) -> Option<f64> {
        stack.clear();
        // Coordinates reach the decimal engine as their shortest decimals,
        // which differ from them by less than this.
        let input = |v: Option<f64>| v.map(|v| Bounded(v, v.abs() * EPSILON));
        for step in &self.steps {
            let mut pop = || stack.pop().map(|(v, e)| Bounded(v, e));
            let Bounded(value, error) = match *step {
                Step::Constant(v, e) => Bounded(v, e),
                Step::X => input(x)?,
                Step::Y => input(y)?,
                Step::Negate => {
                    let a = pop()?;
                    Bounded(-a.0, a.1)
                }
                Step::Binary(op) => {
                    let b = pop()?;
                    let a = pop()?;
                    binary(op, a, b)?
                }
                Step::Unary(f) => {
                    let a = pop()?;
                    // Outside the domain for certain, as ln(-1) is.
                    let root_or_log = matches!(
                        f,
                        Function::Sqrt | Function::Ln | Function::Log | Function::Log2
                    );
                    if root_or_log && a.0 + a.1 < 0.0 {
                        return Some(f64::NAN);
                    }
                    unary(f, a, angle)?
                }
                Step::Minimum => {
                    let (b, a) = (pop()?, pop()?);
                    Bounded(a.0.min(b.0), a.1.max(b.1))
                }
                Step::Maximum => {
                    let (b, a) = (pop()?, pop()?);
                    Bounded(a.0.max(b.0), a.1.max(b.1))
                }
            };
            if !value.is_finite() || !error.is_finite() {
                return None;
            }
            stack.push((value, error));
        }
        let (value, error) = stack.pop()?;
        // The sign decides shading and crossings, so it must be certain.
        let certain = error == 0.0 || value.abs() > error;
        (certain && error <= TOLERANCE * value.abs().max(1.0)).then_some(value)
    }
}

fn binary(op: Op, Bounded(a, ea): Bounded, Bounded(b, eb): Bounded) -> Option<Bounded> {
    let rounded = |v: f64| v.abs() * EPSILON;
    Some(match op {
        Op::Add => Bounded(a + b, ea + eb + rounded(a + b)),
        Op::Sub => Bounded(a - b, ea + eb + rounded(a - b)),
        Op::Mul => Bounded(
            a * b,
            a.abs() * eb + b.abs() * ea + ea * eb + rounded(a * b),
        ),
        Op::Div => {
            // A divisor that may be 0 is the decimal engine's to judge.
            if b.abs() <= 2.0 * eb {
                return None;
            }
            let v = a / b;
            Bounded(v, (ea + v.abs() * eb) / (b.abs() - eb) + rounded(v))
        }
        Op::Rem => {
            if b.abs() <= 2.0 * eb {
                return None;
            }
            // The remainder jumps where the quotient passes a whole number.
            let q = a / b;
            let slack = (ea + q.abs() * eb) / (b.abs() - eb) + rounded(q) * 4.0;
            if slack > 0.0 && (q - q.round()).abs() <= slack {
                return None;
            }
            let v = a % b;
            Bounded(v, ea + q.abs().trunc() * eb + rounded(v))
        }
        Op::Pow => {
            if eb == 0.0 && b.fract() == 0.0 && b.abs() <= 1024.0 {
                // A whole power, of any base.
                let n = b as i32;
                if n <= 0 && a.abs() <= 2.0 * ea {
                    return None;
                }
                let v = a.powi(n);
                let spread = if ea == 0.0 {
                    0.0
                } else if n > 0 {
                    (a.abs() + ea).powi(n) - a.abs().powi(n)
                } else {
                    (a.abs() - ea).powi(n) - a.abs().powi(n)
                };
                Bounded(v, spread + rounded(v) * f64::from(n.unsigned_abs().max(1)))
            } else {
                // Other powers of negative numbers have no value, or one
                // that depends on the exact exponent.
                if a - ea <= 0.0 {
                    return None;
                }
                let v = a.powf(b);
                let relative = b.abs() * ea / (a - ea) + a.ln().abs() * eb + 4.0 * EPSILON;
                Bounded(v, v.abs() * relative)
            }
        }
    })
}

fn unary(f: Function, Bounded(a, ea): Bounded, angle: Angle) -> Option<Bounded> {
    use Function as F;
    let turn = match angle {
        Angle::Radians => 1.0,
        Angle::Degrees => std::f64::consts::PI / 180.0,
        Angle::Gradians => std::f64::consts::PI / 200.0,
    };
    // Library functions are within a few units in the last place.
    let rounded = |v: f64| v.abs() * 4.0 * EPSILON;
    let near = |v: f64, spread: f64| Some(Bounded(v, spread + rounded(v)));
    // The argument of a sine in radians.
    let radians = a * turn;
    let radians_error = ea * turn + rounded(radians);
    // Jumps of floor and its kin, which the error must not straddle.
    let step = |g: fn(f64) -> f64| (g(a - ea) == g(a + ea)).then(|| Bounded(g(a), 0.0));
    let inverse = |v: f64| {
        let v = v / turn;
        Some(Bounded(v, rounded(v)))
    };
    match f {
        F::Abs => Some(Bounded(a.abs(), ea)),
        F::Floor => step(f64::floor),
        F::Ceil => step(f64::ceil),
        F::Trunc => step(f64::trunc),
        F::Round => step(f64::round),
        F::Frac => {
            let whole = step(f64::trunc)?.0;
            Some(Bounded(a - whole, ea + rounded(a)))
        }
        F::Sqrt | F::Ln | F::Log | F::Log2 if a - ea <= 0.0 => {
            // Only the square root of an exact 0 has a value here.
            (matches!(f, F::Sqrt) && a == 0.0 && ea == 0.0).then_some(Bounded(0.0, 0.0))
        }
        F::Sqrt => near(a.sqrt(), ea / (2.0 * (a - ea).sqrt())),
        F::Ln => near(a.ln(), ea / (a - ea)),
        F::Log => near(a.log10(), ea / (a - ea) / std::f64::consts::LN_10),
        F::Log2 => near(a.log2(), ea / (a - ea) / std::f64::consts::LN_2),
        F::Cbrt => {
            if ea == 0.0 {
                near(a.cbrt(), 0.0)
            } else if a.abs() <= ea {
                None
            } else {
                let slope = (a.abs() - ea).cbrt().powi(2) * 3.0;
                near(a.cbrt(), ea / slope)
            }
        }
        F::Exp => {
            let v = a.exp();
            near(v, v * ea.exp_m1())
        }
        F::Sinh => near(a.sinh(), ea * (a.abs() + ea).cosh()),
        F::Cosh => near(a.cosh(), ea * (a.abs() + ea).cosh()),
        F::Tanh => near(a.tanh(), ea),
        F::Sin => Some(Bounded(radians.sin(), radians_error + 4.0 * EPSILON)),
        F::Cos => Some(Bounded(radians.cos(), radians_error + 4.0 * EPSILON)),
        F::Tan => {
            let v = radians.tan();
            near(v, radians_error * (1.0 + v * v))
        }
        F::Sec | F::Csc | F::Cot => {
            let (sine, cosine) = radians.sin_cos();
            let (top, bottom) = match f {
                F::Sec => (1.0, cosine),
                F::Csc => (1.0, sine),
                _ => (cosine, sine),
            };
            let slack = radians_error + 4.0 * EPSILON;
            if bottom.abs() <= 2.0 * slack {
                return None;
            }
            let v = top / bottom;
            near(v, slack * (1.0 + v.abs()) / (bottom.abs() - slack))
        }
        F::Asin | F::Acos => {
            let reach = a.abs() + ea;
            if reach > 1.0 || (ea > 0.0 && reach >= 1.0) {
                return None;
            }
            let v = if matches!(f, F::Asin) {
                a.asin()
            } else {
                a.acos()
            };
            let spread = if ea == 0.0 {
                0.0
            } else {
                ea / (1.0 - reach * reach).sqrt()
            };
            let Bounded(v, error) = inverse(v)?;
            Some(Bounded(v, error + spread / turn))
        }
        F::Atan => {
            let Bounded(v, error) = inverse(a.atan())?;
            Some(Bounded(v, error + ea / turn))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::precise;
    use bigdecimal::BigDecimal as D;

    const EXPRESSIONS: &[&str] = &[
        "x",
        "x^2-3x+1",
        "x^3",
        "x^-2",
        "1/x",
        "1/(x-1)",
        "sin(x)",
        "x sin(x)",
        "cos(3x)",
        "tan(x)",
        "sec(x)",
        "csc(x)",
        "cot(x)",
        "asin(x/10)",
        "acos(x/10)",
        "atan(x)",
        "sqrt(x)",
        "cbrt(x)",
        "ln(x)",
        "log(x^2)",
        "log2(x+3)",
        "exp(x)",
        "2^x",
        "x^0.5",
        "x^x",
        "(-2)^x",
        "0^x",
        "abs(x)-2",
        "floor(x)",
        "ceil(x/3)",
        "round(x)",
        "trunc(x)",
        "frac(x)",
        "floor(x/3*3)",
        "x % 3",
        "x % 0.1",
        "sinh(x)+cosh(x)-tanh(x)",
        "min(x, 2)+max(x, -2)",
        "pi*x-e",
        "x^2+y^2-4",
        "x*y-1",
        "x-y",
        "sin(x*y)",
        "(x-x)^-1",
        "sqrt(x-x)",
        "ln(x-x)",
        "sin(pi x)",
        "1e16+x-1e16",
    ];

    /// The fast value must be within a plot's tolerance of the decimal one,
    /// with the same sign, and only where the decimal engine has a value.
    #[test]
    fn agrees_with_the_decimal_engine_wherever_it_answers() {
        let points = [
            -100.0,
            -10.0,
            -4.0,
            -3.0,
            -2.5,
            -2.0,
            -1.0,
            -0.5,
            -0.1,
            -1e-9,
            0.0,
            1e-9,
            0.1,
            0.3,
            0.5,
            1.0,
            1.5,
            2.0,
            2.999999999999,
            3.0,
            3.000000000001,
            4.0,
            7.7,
            10.0,
            31.4159,
            90.0,
            180.0,
            1000.0,
            1e8,
            1e17,
        ];
        let mut stack = Vec::new();
        let (mut answered, mut asked) = (0u32, 0u32);
        for text in EXPRESSIONS {
            let expr: Expr = text.parse().unwrap();
            let program = Program::new(&expr).unwrap_or_else(|| panic!("{text}"));
            for angle in [Angle::Radians, Angle::Degrees] {
                for (i, &x) in points.iter().enumerate() {
                    let y = points[(i * 7 + 3) % points.len()];
                    asked += 1;
                    let Some(fast) = program.evaluate(angle, Some(x), Some(y), &mut stack) else {
                        continue;
                    };
                    answered += 1;
                    let decimal = |v: f64| v.to_string().parse::<D>().unwrap();
                    let exact = precise::evaluate(
                        &expr,
                        angle,
                        Some(&decimal(x)),
                        Some(&decimal(y)),
                        &mut Vec::new(),
                    );
                    if fast.is_nan() {
                        assert!(exact.is_err(), "{text} at {x}, {y} {angle:?} has a value");
                        continue;
                    }
                    let exact = exact
                        .unwrap_or_else(|error| {
                            panic!("{text} at {x}, {y} {angle:?}: {error}, fast {fast}")
                        })
                        .to_f64()
                        .unwrap();
                    let allowed = 1e-9 * exact.abs().max(1.0);
                    assert!(
                        (fast - exact).abs() <= allowed,
                        "{text} at {x}, {y} {angle:?}: {fast} against {exact}"
                    );
                    assert!(
                        (fast > 0.0) == (exact > 0.0) && (fast < 0.0) == (exact < 0.0),
                        "sign of {text} at {x}, {y} {angle:?}: {fast} against {exact}"
                    );
                }
            }
        }
        // Most ordinary points take the fast path.
        assert!(answered * 3 > asked * 2, "{answered} of {asked}");
    }

    #[test]
    fn leaves_what_it_cannot_promise_to_the_decimal_engine() {
        let mut stack = Vec::new();
        let at = |text: &str, x: f64, stack: &mut Vec<(f64, f64)>| {
            Program::new(&text.parse().unwrap()).unwrap().evaluate(
                Angle::Radians,
                Some(x),
                None,
                stack,
            )
        };
        // Cancellation, an uncertain sign, a pole and a jump.
        assert_eq!(
            at("9007199254740993+x-9007199254740992", 2.0, &mut stack),
            None
        );
        assert_eq!(at("sin(x)", std::f64::consts::PI, &mut stack), None);
        assert_eq!(at("1/x", 0.0, &mut stack), None);
        assert_eq!(at("floor(x/3*3)", 1.0, &mut stack), None);
        assert_eq!(at("x^2", 3.0, &mut stack), Some(9.0));
        // No value at all, which needs no second opinion.
        assert!(at("ln(x)", -1.0, &mut stack).is_some_and(f64::is_nan));
        assert!(at("2+sqrt(x)", -0.1, &mut stack).is_some_and(f64::is_nan));
        // A rounding error away from 0 is not certain.
        assert_eq!(at("sqrt(x-x)", -0.1, &mut stack), None);
        assert!(Program::new(&"fact(x)".parse().unwrap()).is_none());
        assert!(Program::new(&"rand()".parse().unwrap()).is_none());
        assert!(Program::new(&"z+1".parse().unwrap()).is_none());
    }
}
