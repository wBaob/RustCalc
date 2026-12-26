//! Decimal evaluation for Scientific and Graphing, rounded for display to
//! 32 significant digits.

use crate::expr::{Expr, Op, Syntax, Token};
use crate::Angle;
use bigdecimal::{num_bigint::BigInt, BigDecimal as D, ToPrimitive, Zero};
use std::fmt;
use std::sync::LazyLock;

// Keep guard digits during argument reduction and the Taylor recurrence.
static SCALE: LazyLock<BigInt> = LazyLock::new(|| BigInt::from(10).pow(64));
static PI: LazyLock<BigInt> = LazyLock::new(|| {
    "31415926535897932384626433832795028841971693993751058209749445923"
        .parse()
        .unwrap()
});

fn trig(name: &str, x: D, angle: Angle) -> Option<D> {
    let s = &*SCALE;
    let pi = &*PI;
    let quarter: BigInt = match angle {
        Angle::Degrees => s * 90,
        Angle::Gradians => s * 100,
        Angle::Radians => pi / 2,
    };
    if (!x.is_zero() && x.abs() < D::new(1.into(), 24))
        || (angle == Angle::Radians && x.abs() > D::new(1.into(), -24))
    {
        return extended(name, &x, None, angle);
    }
    let v = x.with_scale(64).into_bigint_and_exponent().0;
    let period: BigInt = &quarter * 4;
    let v = ((&v % &period) + &period) % &period;
    let q = ((&v + &quarter / 2i32) / &quarter).to_i32()?;
    let r = v - &quarter * q;
    let z: BigInt = if angle == Angle::Radians {
        r
    } else {
        r * pi / (&quarter * 2)
    };
    let zz = -(&z * &z / s);
    let series = |odd: bool| {
        let mut term = if odd { z.clone() } else { s.clone() };
        let mut sum = term.clone();
        for i in 1..=48 {
            let k = 2 * i + i32::from(odd);
            term = term * &zz / s / (k * (k - 1));
            if term.is_zero() {
                break;
            }
            sum += &term;
        }
        sum
    };
    let component = |offset: i32| {
        let quadrant = (q + offset) % 4;
        let value = series(quadrant % 2 == 0);
        if quadrant >= 2 {
            -value
        } else {
            value
        }
    };
    let value = match name {
        "sin" => component(0),
        "cos" => component(1),
        "tan" => {
            let c = component(1);
            if c.is_zero() {
                return None;
            }
            component(0) * s / c
        }
        _ => return None,
    };
    Some(D::new(value, 64))
}

use astro_float_num::{BigFloat as F, Consts, Radix, RoundingMode};
thread_local! {static CACHE:std::cell::RefCell<Option<Consts>>=std::cell::RefCell::new(Consts::new().ok());}
static INV_PI: LazyLock<D> = LazyLock::new(|| D::from(1) / D::new(PI.clone(), 64));
static LN2: LazyLock<D> = LazyLock::new(|| {
    "0.69314718055994530941723212145817656807550013436025525412068000949"
        .parse()
        .unwrap()
});
// Compute floor(x*y/B²) without constructing a 256-bit intermediate.
// Callers bound both the high limbs and the sum of the cross products.
fn product<const B: u128>(x: u128, y: u128) -> u128 {
    let (u, v) = (x / B, x % B);
    let (w, t) = (y / B, y % B);
    u * w + (u * t + v * w + v * t / B) / B
}
fn extended(name: &str, a: &D, b: Option<&D>, angle: Angle) -> Option<D> {
    // In the central interval each Taylor term stays below 4. Split
    // the product into base-10^18 limbs to avoid overflowing u128.
    if matches!(name, "sinh" | "cosh")
        && a.abs() <= 2
        && (a.is_zero() || a.abs() >= D::new(1.into(), 1))
    {
        const B: u128 = 1_000_000_000_000_000_000;
        let n = a
            .abs()
            .with_scale(36)
            .into_bigint_and_exponent()
            .0
            .to_u128()?;
        let square = product::<B>(n, n);
        let odd = name == "sinh";
        let mut term = if odd { n } else { B * B };
        let mut sum = term;
        for i in 1..=40 {
            let k = 2 * i + u128::from(odd);
            term = product::<B>(term, square) / (k * (k - 1));
            if term == 0 {
                break;
            }
            sum += term;
        }
        let value = D::new(sum.into(), 36);
        return Some(if odd && a < &D::zero() { -value } else { value });
    }
    // Rational sine values at exact multiples of 30 degrees.
    if matches!(name, "asin" | "acos") {
        let twice = a * 2i32;
        if let Some(n) = twice
            .to_i32()
            .filter(|n| twice == *n && (-2..=2).contains(n))
        {
            let sixths = match n {
                -2 => -3,
                2 => 3,
                _ => n,
            };
            let k = if name == "acos" { 3 - sixths } else { sixths };
            return Some(match angle {
                Angle::Degrees => D::from(k * 30),
                Angle::Gradians => D::from(k * 100) / 3,
                Angle::Radians => D::new(PI.clone(), 64) * k / 6,
            });
        }
    }
    if name == "ln" && a > &D::zero() {
        if let Some(n) = a.to_u64().filter(|n| n.is_power_of_two() && *a == *n) {
            return Some(&*LN2 * n.trailing_zeros());
        }
    }
    // Evaluate the arcsine series where its terms decay geometrically.
    if name == "asin" && a.abs() <= D::new(5.into(), 1) && a.abs() >= D::new(1.into(), 2) {
        const B: u128 = 10u128.pow(19);
        let mut term = a
            .abs()
            .with_scale(38)
            .into_bigint_and_exponent()
            .0
            .to_u128()?;
        let square = product::<B>(term, term);
        let mut sum = term;
        for n in 1..=80u128 {
            let k = 2 * n - 1;
            let den = (k + 1) * (k + 2);
            let value = product::<B>(term, square);
            term = (value / den) * (k * k) + (value % den) * (k * k) / den;
            if term == 0 {
                break;
            }
            sum += term;
        }
        let v = D::new(sum.into(), 38);
        let v = if a < &D::zero() { -v } else { v };
        return Some(match angle {
            Angle::Radians => v,
            Angle::Degrees => v * 180 * &*INV_PI,
            Angle::Gradians => v * 200 * &*INV_PI,
        });
    }
    // ln(x) = 2 atanh((x-1)/(x+1)). Reduce the ratio before summing.
    if name == "ln" && *a >= 1 && *a <= 16 && a - D::from(1) > D::new(1.into(), 8) {
        let mut reduced = a.clone();
        let mut shift = 0i32;
        while reduced > D::new(15.into(), 1) {
            reduced *= D::new(5.into(), 1);
            shift += 1;
        }
        let scale = BigInt::from(10).pow(48);
        let x = reduced.with_scale(48).into_bigint_and_exponent().0;
        let mut power = (&x - &scale) * &scale / (&x + &scale);
        let square = &power * &power / &scale;
        let mut sum = power.clone();
        for n in 1..=42i32 {
            power = power * &square / &scale;
            if power.is_zero() {
                break;
            }
            sum += &power / (2 * n + 1);
        }
        return Some(D::new(sum * 2, 48) + &*LN2 * shift);
    }
    CACHE.with(|cache| {
        let mut borrow = cache.borrow_mut();
        let c = borrow.as_mut()?;
        let p = 256;
        let r = RoundingMode::ToEven;
        let parse = |v: &D, c: &mut Consts| F::parse(&v.to_string(), Radix::Dec, p, r, c);
        let x = parse(a, c);
        let one = F::from_u64(1, p);
        let inv = |y: &F| one.div(y, p, r);
        let y = match name {
            "sin" | "cos" | "tan" => {
                let rad = if angle == Angle::Radians {
                    x
                } else {
                    x.mul(&c.pi(p, r), p, r).div(
                        &F::from_u64(if angle == Angle::Degrees { 180 } else { 200 }, p),
                        p,
                        r,
                    )
                };
                match name {
                    "sin" => rad.sin(p, r, c),
                    "cos" => rad.cos(p, r, c),
                    _ => rad.tan(p, r, c),
                }
            }
            "ln" => x.ln(p, r, c),
            "log" => x.log10(p, r, c),
            "log2" => x.log2(p, r, c),
            "exp" => x.exp(p, r, c),
            "logbase" => x.log(&parse(b?, c), p, r, c),
            "pow" => x.pow(&parse(b?, c), p, r, c),
            "root" => {
                let n = b?;
                if n.is_zero() {
                    return None;
                }
                let e = inv(&parse(n, c));
                if a < &D::zero() && n % D::from(2) == 1 {
                    -parse(&a.abs(), c).pow(&e, p, r, c)
                } else {
                    x.pow(&e, p, r, c)
                }
            }
            "asin" => x.asin(p, r, c),
            "acos" => x.acos(p, r, c),
            "atan" => x.atan(p, r, c),
            "asec" => inv(&x).acos(p, r, c),
            "acsc" => inv(&x).asin(p, r, c),
            "acot" => c
                .pi(p, r)
                .div(&F::from_u64(2, p), p, r)
                .sub(&x.atan(p, r, c), p, r),
            "sinh" => x.sinh(p, r, c),
            "cosh" => x.cosh(p, r, c),
            "tanh" => x.tanh(p, r, c),
            "asinh" => x.asinh(p, r, c),
            "acosh" => x.acosh(p, r, c),
            "atanh" => x.atanh(p, r, c),
            "csch" => inv(&x.sinh(p, r, c)),
            "sech" => inv(&x.cosh(p, r, c)),
            "coth" => inv(&x.tanh(p, r, c)),
            "acsch" => inv(&x).asinh(p, r, c),
            "asech" => inv(&x).acosh(p, r, c),
            "acoth" => inv(&x).atanh(p, r, c),
            _ => return None,
        };
        if y.exponent().is_some_and(|e| e.unsigned_abs() > 33000) {
            return None;
        }
        let mut v = y.format(Radix::Dec, r, c).ok()?.parse::<D>().ok()?;
        if matches!(name, "asin" | "acos" | "atan" | "asec" | "acsc" | "acot")
            && angle != Angle::Radians
        {
            v = v * (if angle == Angle::Degrees { 180 } else { 200 }) / D::new(PI.clone(), 64);
        }
        Some(v)
    })
}

/// Why an expression has no value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EvalError {
    DivisionByZero,
    /// A name that is not a known constant or bound variable.
    UnknownVariable(String),
    /// A function name or argument count that is not supported.
    UnknownFunction(String, usize),
    /// A result with more digits than the evaluator keeps.
    OutOfRange,
    /// A result outside the function's domain, such as `sqrt(-1)`.
    Undefined,
}

impl fmt::Display for EvalError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DivisionByZero => f.write_str("division by zero"),
            Self::UnknownVariable(name) => write!(f, "unknown name '{name}'"),
            Self::UnknownFunction(name, n) => {
                write!(f, "unknown function '{name}' with {n} argument(s)")
            }
            Self::OutOfRange => f.write_str("result out of range"),
            Self::Undefined => f.write_str("result is undefined"),
        }
    }
}

impl std::error::Error for EvalError {}

/// Functions the evaluator knows, with their argument counts.
const FUNCTIONS: &[(&str, usize)] = &[
    ("abs", 1),
    ("acos", 1),
    ("acosh", 1),
    ("acot", 1),
    ("acoth", 1),
    ("acsc", 1),
    ("acsch", 1),
    ("asec", 1),
    ("asech", 1),
    ("asin", 1),
    ("asinh", 1),
    ("atan", 1),
    ("atanh", 1),
    ("cbrt", 1),
    ("ceil", 1),
    ("cos", 1),
    ("cosh", 1),
    ("cot", 1),
    ("coth", 1),
    ("csc", 1),
    ("csch", 1),
    ("degrees", 1),
    ("dms", 1),
    ("exp", 1),
    ("fact", 1),
    ("floor", 1),
    ("frac", 1),
    ("ln", 1),
    ("log", 1),
    ("log2", 1),
    ("logbase", 2),
    ("pow", 2),
    ("root", 2),
    ("sec", 1),
    ("sech", 1),
    ("sin", 1),
    ("sinh", 1),
    ("sqrt", 1),
    ("tan", 1),
    ("tanh", 1),
    ("trunc", 1),
];

/// Evaluates the text that Scientific shows, or `None` if it has no value.
pub fn compute(text: &str, angle: Angle) -> Option<D> {
    if text.len() > 1024 {
        return None;
    }
    // Avoid allocating a token stack for a single integer product or quotient.
    if let Some(i) = text.bytes().position(|b| !b.is_ascii_digit()) {
        let op = text.as_bytes()[i];
        if matches!(op, b'*' | b'/') && i > 0 {
            if let (Ok(a), Ok(b)) = (text[..i].parse::<u64>(), text[i + 1..].parse::<u64>()) {
                if op == b'*' {
                    return Some(D::from(u128::from(a) * u128::from(b)));
                }
                // Reserve at least three guard digits even for 1/99.
                if a <= 340 && (1..=99).contains(&b) {
                    let scaled = u128::from(a) * 10u128.pow(36);
                    return Some(D::new((scaled / u128::from(b)).into(), 36));
                }
            }
        }
    }
    let expr = Expr::parse(text, Syntax::default()).ok()?;
    evaluate(&expr, angle, None, None, &mut Vec::new()).ok()
}

/// Evaluates a parsed expression. Graphs pass `x` and `y` and reuse `stack`
/// across samples to avoid allocating for every point.
pub fn evaluate(
    expr: &Expr,
    angle: Angle,
    x: Option<&D>,
    y: Option<&D>,
    stack: &mut Vec<D>,
) -> Result<D, EvalError> {
    use EvalError::{DivisionByZero, Undefined};
    stack.clear();
    for token in expr.tokens() {
        let value = match token {
            Token::Number(n) => n.clone(),
            Token::Var(name) => match (name.as_str(), x, y) {
                ("x", Some(x), _) | ("y", _, Some(x)) => x.clone(),
                ("pi", ..) => D::new(PI.clone(), 64),
                ("e", ..) => extended("exp", &D::from(1), None, angle).ok_or(Undefined)?,
                _ => return Err(EvalError::UnknownVariable(name.clone())),
            },
            Token::Negate => -stack.pop().ok_or(Undefined)?,
            Token::Binary(op) => {
                let b = stack.pop().ok_or(Undefined)?;
                let a = stack.pop().ok_or(Undefined)?;
                match op {
                    Op::Add => a + b,
                    Op::Sub => a - b,
                    Op::Mul => a * b,
                    Op::Div | Op::Rem if b.is_zero() => return Err(DivisionByZero),
                    Op::Div => a / b,
                    Op::Rem => a % b,
                    Op::Pow => match b.to_i32().filter(|n| b == *n && (-1024..=1024).contains(n)) {
                        Some(n) if !(a.is_zero() && n <= 0) => a.powi(i64::from(n)),
                        _ => extended("pow", &a, Some(&b), angle).ok_or(Undefined)?,
                    },
                }
            }
            Token::Func(f, arguments) => {
                if !FUNCTIONS.contains(&(f.as_str(), *arguments)) {
                    return Err(EvalError::UnknownFunction(f.clone(), *arguments));
                }
                if *arguments == 2 {
                    let b = stack.pop().ok_or(Undefined)?;
                    let a = stack.pop().ok_or(Undefined)?;
                    extended(f, &a, Some(&b), angle).ok_or(Undefined)?
                } else {
                    let a = stack.pop().ok_or(Undefined)?;
                    unary(f, a, angle).ok_or(Undefined)?
                }
            }
        };
        if value.fractional_digit_count().unsigned_abs() > 2048 || value.digits() > 4096 {
            return Err(EvalError::OutOfRange);
        }
        stack.push(value);
    }
    stack.pop().ok_or(Undefined)
}

fn unary(f: &str, a: D, angle: Angle) -> Option<D> {
    Some(match f {
        "sqrt" => a.sqrt()?,
        "abs" => a.abs(),
        "sin" | "cos" | "tan" => trig(f, a, angle)?,
        "cbrt" => a.cbrt(),
        "floor" => a.with_scale_round(0, bigdecimal::RoundingMode::Floor),
        "ceil" => a.with_scale_round(0, bigdecimal::RoundingMode::Ceiling),
        "frac" => &a - a.with_scale(0),
        "trunc" => a.with_scale(0),
        "fact" => {
            let n = a.to_u32()?;
            if n > 1000 || a != n {
                return None;
            }
            (1..=n).fold(D::from(1), |v, k| v * k)
        }
        "dms" | "degrees" => {
            let x = a.abs();
            let h = x.with_scale(0);
            let (base, other): (i32, i32) = if f == "dms" { (60, 100) } else { (100, 60) };
            let m = (x - &h) * base;
            let whole = m.with_scale(0);
            let v = h + (&whole + (m - &whole) * base / other) / other;
            if a < D::zero() {
                -v
            } else {
                v
            }
        }
        "sec" | "csc" | "cot" => {
            let denominator = trig(if f == "sec" { "cos" } else { "sin" }, a.clone(), angle)?;
            if denominator.is_zero() {
                return None;
            }
            (if f == "cot" {
                trig("cos", a, angle)?
            } else {
                D::from(1)
            }) / denominator
        }
        _ => extended(f, &a, None, angle)?,
    })
}

/// Rounds to 32 significant digits, the precision Scientific shows.
pub fn display(value: &D) -> String {
    value
        .with_precision_round(
            std::num::NonZeroU64::new(32).unwrap(),
            bigdecimal::RoundingMode::HalfEven,
        )
        .normalized()
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn checks_functions_against_100_digit_references() {
        for (input, expected) in [
            ("ln(3)", "1.0986122886681096913952452369225"),
            ("asin(1/3)", "19.471220634490691369245999339962"),
            ("sinh(1.25)", "1.6019190803008256379028303015122"),
            ("log2(3)", "1.5849625007211561814537389439478"),
            ("logbase(8,2)", "3"),
            ("exp(1)", "2.7182818284590452353602874713527"),
            ("cosh(1.75)", "2.9641883097280877817736084817545"),
            ("cbrt(2)", "1.2599210498948731647672106072782"),
            ("root(7,5)", "1.4757731615945520692769166956322"),
            ("10^0.5", "3.1622776601683793319988935444327"),
            ("1.25e-10*4", "5.0e-10"),
            ("fact(20)", "2432902008176640000"),
            ("degrees(dms(12.125))", "12.125"),
            ("sqrt(2)^2", "2"),
            ("frac(-2.25)", "-0.25"),
            ("sin(1e-30)", "1.7453292519943295769236907684886e-32"),
            ("asinh(0.75)", "0.69314718055994530941723212145818"),
            ("acosh(2.25)", "1.4505745138225802087282617823668"),
            ("atanh(0.75)", "0.97295507452765665255267637172159"),
            ("acoth(2.25)", "0.47775572251371818072636405416957"),
            ("asech(0.75)", "0.79536546122390563052789093314781"),
            ("acsch(0.75)", "1.0986122886681096913952452369225"),
            ("cosh(0.75)", "1.2946832846768446878417081853902"),
            ("sinh(0.75)", "0.82231673193582998070366163444691"),
            ("tanh(0.75)", "0.6351489523872873192144343573125"),
            ("coth(0.75)", "1.5744338335777364886735632210865"),
            ("sech(0.75)", "0.7723896738572645016909950425221"),
            ("csch(0.75)", "1.2160764352269505423542029895334"),
            ("log(0.75)", "-0.12493873660829995313244988619387"),
            ("asin(0.75)", "48.590377890729140661519497813074"),
            ("acos(0.75)", "41.409622109270859338480502186926"),
            ("atan(0.75)", "36.869897645844021296855612559093"),
            ("asec(2.25)", "63.612200038757002247327175643529"),
            ("acsc(2.25)", "26.387799961242997752672824356471"),
            ("acot(0.75)", "53.130102354155978703144387440907"),
            ("sec(0.75)", "1.0000856797663864125857761681104"),
            ("csc(0.75)", "76.396554389288087216265884067823"),
            ("cot(0.75)", "76.390009311136053197008419193784"),
        ] {
            let value = compute(input, Angle::Degrees).unwrap_or_else(|| panic!("{input}"));
            assert_eq!(
                display(&value).parse::<D>().unwrap(),
                expected.parse::<D>().unwrap(),
                "{input}"
            );
        }
    }
    #[test]
    fn rounds_scientific_results_to_32_digits() {
        for (input, expected) in [
            ("123456789*987654321", "121932631112635269"),
            ("1/7", "0.14285714285714285714285714285714"),
            ("2^100", "1267650600228229401496703205376"),
            ("sqrt(2)", "1.4142135623730950488016887242097"),
            ("sqrt(2)^2", "2"),
            ("sin(37)", "0.60181502315204827991797700044149"),
            ("tan(89)", "57.289961630759424687278147537113"),
            ("sin(1000000030)", "-0.76604444311897803520239265055542"),
            ("9007199254740993-9007199254740992", "1"),
        ] {
            assert_eq!(
                display(&compute(input, Angle::Degrees).unwrap()),
                expected,
                "{input}"
            );
        }
        assert!(compute("1/0", Angle::Degrees).is_none());
        assert!(compute("tan(90)", Angle::Degrees).is_none());
    }
}
