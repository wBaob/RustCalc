//! Decimal evaluation for Scientific, Graphing and the command line.
//! [`crate::format::scientific`] rounds results for display.

use crate::Angle;
use crate::expr::{Expr, Op, Syntax, Token};
use astro_float_num::{BigFloat as F, Consts, Radix, RoundingMode};
use bigdecimal::{BigDecimal as D, ToPrimitive, Zero, num_bigint::BigInt};
use std::cell::RefCell;
use std::fmt;
use std::num::NonZeroU64;
use std::sync::LazyLock;

/// Largest binary exponent of a float result that is converted back to a
/// decimal, about 10^10000. Larger results are out of range.
const MAX_FLOAT_EXPONENT: u32 = 33_220;
/// Values on the evaluation stack lie between 10^-9999 and 10^10000, as in
/// Windows Calculator.
const MAX_MAGNITUDE: i64 = 9999;
/// Most significant digits a value on the evaluation stack may have.
const MAX_DIGITS: u64 = 4096;
/// Significant digits kept of a result computed in binary floating point,
/// whose 256 bits carry about 77.
const FLOAT_DIGITS: u64 = 72;
/// Significant digits that a rounded value is trusted to, where a function
/// depends on whether it is a whole number.
const TRUSTED_DIGITS: u64 = 60;
/// Longest text that [`compute`] reads: room for a full result of
/// [`MAX_DIGITS`] digits used again.
const MAX_INPUT: usize = 16_384;

thread_local! {
    /// Constants that astro-float computes once per thread.
    static CACHE: RefCell<Option<Consts>> = RefCell::new(Consts::new().ok());
}

// Keep guard digits during argument reduction and the Taylor recurrence.
static SCALE: LazyLock<BigInt> = LazyLock::new(|| BigInt::from(10).pow(64));
static PI: LazyLock<BigInt> = LazyLock::new(|| {
    "31415926535897932384626433832795028841971693993751058209749445923"
        .parse()
        .unwrap()
});

/// Sines and cosines below 10^-TRIG_NOISE_DIGITS are taken as 0.
const TRIG_NOISE_DIGITS: u32 = 50;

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
        return extended(name, &x, None, angle).ok();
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
        if quadrant >= 2 { -value } else { value }
    };
    // Arguments here are at least 1e-24, so a component this small is the
    // rounding error of pi, as in sin(pi) in radians, and the value is 0.
    let noise = BigInt::from(10).pow(64 - TRIG_NOISE_DIGITS);
    let component = |offset: i32| {
        let value = component(offset);
        if value.magnitude() < noise.magnitude() {
            BigInt::zero()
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

/// Bits of precision for functions evaluated in binary floating point.
const FLOAT_BITS: usize = 256;
static PI_DECIMAL: LazyLock<D> = LazyLock::new(|| D::new(PI.clone(), 64));
static E: LazyLock<D> = LazyLock::new(|| {
    "2.7182818284590452353602874713526624977572470936999595749669676277"
        .parse()
        .unwrap()
});
static INV_PI: LazyLock<D> = LazyLock::new(|| D::from(1) / &*PI_DECIMAL);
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
/// Evaluates the functions that need more than the exact decimal arithmetic.
/// Results too large or too small to keep are out of range; values outside a
/// function's domain are undefined.
fn extended(name: &str, a: &D, b: Option<&D>, angle: Angle) -> Result<D, EvalError> {
    use EvalError::Undefined;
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
            .to_u128()
            .ok_or(Undefined)?;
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
        return Ok(if odd && a < &D::zero() { -value } else { value });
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
            return Ok(match angle {
                Angle::Degrees => D::from(k * 30),
                Angle::Gradians => D::from(k * 100) / 3,
                Angle::Radians => &*PI_DECIMAL * k / 6,
            });
        }
    }
    if name == "ln"
        && a > &D::zero()
        && let Some(n) = a.to_u64().filter(|n| n.is_power_of_two() && *a == *n)
    {
        return Ok(&*LN2 * n.trailing_zeros());
    }
    // Evaluate the arcsine series where its terms decay geometrically.
    if name == "asin" && a.abs() <= D::new(5.into(), 1) && a.abs() >= D::new(1.into(), 2) {
        const B: u128 = 10u128.pow(19);
        let mut term = a
            .abs()
            .with_scale(38)
            .into_bigint_and_exponent()
            .0
            .to_u128()
            .ok_or(Undefined)?;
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
        return Ok(match angle {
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
        return Ok(D::new(sum * 2, 48) + &*LN2 * shift);
    }
    CACHE.with(|cache| {
        let mut borrow = cache.borrow_mut();
        let c = borrow.as_mut().ok_or(Undefined)?;
        let p = 256;
        // No correct rounding: astro-float then never finishes a function
        // whose value is exact, such as 4^0.5. The extra bits are far beyond
        // the digits shown.
        let r = RoundingMode::None;
        // A large argument of a sine needs as many extra bits as it has, so
        // that its remainder after whole turns keeps full precision.
        let p = if matches!(name, "sin" | "cos" | "tan") {
            let bits = crate::format::magnitude(a).max(0) as usize * 10 / 3;
            (p + bits).next_multiple_of(64)
        } else {
            p
        };
        let parse = |v: &D, c: &mut Consts| {
            F::parse(&v.to_string(), Radix::Dec, p, RoundingMode::ToEven, c)
        };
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
            "logbase" => x.log(&parse(b.ok_or(Undefined)?, c), p, r, c),
            "pow" => x.pow(&parse(b.ok_or(Undefined)?, c), p, r, c),
            "root" => {
                let n = b.ok_or(Undefined)?;
                if n.is_zero() {
                    return Err(Undefined);
                }
                let e = inv(&parse(n, c));
                if a < &D::zero() && (n % D::from(2)).abs() == 1 {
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
            _ => return Err(Undefined),
        };
        let mut v = to_decimal(&y, matches!(name, "exp" | "pow" | "sinh" | "cosh"), c)?;
        if matches!(name, "asin" | "acos" | "atan" | "asec" | "acsc" | "acot")
            && angle != Angle::Radians
        {
            v = v * (if angle == Angle::Degrees { 180 } else { 200 }) / &*PI_DECIMAL;
        }
        Ok(v)
    })
}

/// Converts a binary result. Only growth functions reach infinity by
/// overflowing; elsewhere an infinite result is a pole, such as ln(0).
fn to_decimal(y: &F, growth: bool, c: &mut Consts) -> Result<D, EvalError> {
    use EvalError::{OutOfRange, Undefined};
    if y.is_nan() {
        return Err(Undefined);
    }
    if y.is_inf() {
        return Err(if growth { OutOfRange } else { Undefined });
    }
    if y.exponent()
        .is_some_and(|e| e.unsigned_abs() > MAX_FLOAT_EXPONENT)
    {
        return Err(OutOfRange);
    }
    let value = y
        .format(Radix::Dec, RoundingMode::ToEven, c)
        .ok()
        .and_then(|text| text.parse::<D>().ok())
        .ok_or(Undefined)?;
    // The last bits are not correctly rounded, so drop them: an exact result
    // such as 4^0.5 then reads as 2 rather than 1.999…
    Ok(value
        .with_precision_round(
            NonZeroU64::new(FLOAT_DIGITS).unwrap(),
            bigdecimal::RoundingMode::HalfEven,
        )
        .normalized())
}

fn to_float(value: &D, c: &mut Consts) -> F {
    F::parse(
        &value.to_string(),
        Radix::Dec,
        FLOAT_BITS,
        RoundingMode::ToEven,
        c,
    )
}

/// Bernoulli numbers B2 to B40 for the Stirling series of ln Γ.
const BERNOULLI: [(&str, u64); 20] = [
    ("1", 6),
    ("-1", 30),
    ("1", 42),
    ("-1", 30),
    ("5", 66),
    ("-691", 2730),
    ("7", 6),
    ("-3617", 510),
    ("43867", 798),
    ("-174611", 330),
    ("854513", 138),
    ("-236364091", 2730),
    ("8553103", 6),
    ("-23749461029", 870),
    ("8615841276005", 14322),
    ("-7709321041217", 510),
    ("2577687858367", 6),
    ("-26315271553053477373", 1919190),
    ("2929993913841559", 6),
    ("-261082718496449122051", 13530),
];

/// Γ(z) for a real z that is not a pole. Arguments below 1/2 use the
/// reflection formula; the rest are shifted to at least 40, where twenty
/// terms of the Stirling series leave an error far below 32 digits.
fn gamma_float(z: &D, c: &mut Consts) -> F {
    // Without correct rounding, as in `extended`, so exact values finish.
    let (p, r) = (FLOAT_BITS, RoundingMode::None);
    let one = F::from_u64(1, p);
    if *z < D::new(5.into(), 1) {
        let pi = c.pi(p, r);
        let sine = pi.mul(&to_float(z, c), p, r).sin(p, r, c);
        let reflected = gamma_float(&(D::from(1) - z), c);
        return pi.div(&sine.mul(&reflected, p, r), p, r);
    }
    let shift = (D::from(40) - z)
        .with_scale_round(0, bigdecimal::RoundingMode::Ceiling)
        .to_u32()
        .unwrap_or(0);
    let mut w = to_float(z, c);
    let mut product = one.clone();
    for _ in 0..shift {
        product = product.mul(&w, p, r);
        w = w.add(&one, p, r);
    }
    let half = one.div(&F::from_u64(2, p), p, r);
    let two_pi = c.pi(p, r).mul(&F::from_u64(2, p), p, r);
    let mut ln = w
        .sub(&half, p, r)
        .mul(&w.ln(p, r, c), p, r)
        .sub(&w, p, r)
        .add(&half.mul(&two_pi.ln(p, r, c), p, r), p, r);
    let square = w.mul(&w, p, r);
    let mut power = w.clone();
    for (k, (numerator, denominator)) in (1u64..).zip(BERNOULLI) {
        let numerator = F::parse(numerator, Radix::Dec, p, r, c);
        let denominator = F::from_u64(denominator * 2 * k * (2 * k - 1), p);
        ln = ln.add(&numerator.div(&denominator.mul(&power, p, r), p, r), p, r);
        power = power.mul(&square, p, r);
    }
    ln.exp(p, r, c).div(&product, p, r)
}

/// Γ(z), which `fact` uses for numbers that are not whole.
fn gamma(z: &D) -> Result<D, EvalError> {
    CACHE.with(|cache| {
        let mut borrow = cache.borrow_mut();
        let c = borrow.as_mut().ok_or(EvalError::Undefined)?;
        let y = to_decimal(&gamma_float(z, c), true, c)?;
        // Write a huge Γ as a whole number, so its size is limited by its
        // digits, as for whole factorials, and not by its exponent.
        Ok(if y.fractional_digit_count() < 0 {
            y.with_scale(0)
        } else {
            y
        })
    })
}

/// A whole number, or `Undefined` for any other value.
fn whole(value: &D) -> Result<BigInt, EvalError> {
    if !value.is_integer() {
        return Err(EvalError::Undefined);
    }
    Ok(value.with_scale(0).into_bigint_and_exponent().0)
}

/// Results of combinatorial functions stop growing past this many bits,
/// about 4200 decimal digits, before the evaluator's digit limit applies.
const MAX_PRODUCT_BITS: u64 = 14_000;

/// nCr and nPr for whole numbers n ≥ r ≥ 0; both are 0 when r > n.
fn arrangements(n: &D, r: &D, choose: bool) -> Result<D, EvalError> {
    use EvalError::{OutOfRange, Undefined};
    let (n, r) = (whole(n)?, whole(r)?);
    if n < BigInt::zero() || r < BigInt::zero() {
        return Err(Undefined);
    }
    if r > n {
        return Ok(D::zero());
    }
    let k = if choose { r.clone().min(&n - &r) } else { r };
    let mut result = BigInt::from(1);
    let mut i = BigInt::zero();
    while i < k {
        result *= &n - &i;
        i += 1;
        if choose {
            result /= &i;
        }
        if result.bits() > MAX_PRODUCT_BITS {
            return Err(OutOfRange);
        }
    }
    Ok(D::from(result))
}

fn gcd(mut a: BigInt, mut b: BigInt) -> BigInt {
    while !b.is_zero() {
        let rest = &a % &b;
        a = b;
        b = rest;
    }
    a
}

/// Half a turn in the current angle unit.
fn half_turn(angle: Angle) -> D {
    match angle {
        Angle::Degrees => D::from(180),
        Angle::Gradians => D::from(200),
        Angle::Radians => PI_DECIMAL.clone(),
    }
}

/// The angle of the point (x, y), from minus to plus half a turn.
fn atan2(y: &D, x: &D, angle: Angle) -> Result<D, EvalError> {
    if x.is_zero() {
        if y.is_zero() {
            return Err(EvalError::Undefined);
        }
        let quarter = half_turn(angle) / 2;
        return Ok(if *y > D::zero() { quarter } else { -quarter });
    }
    let base = extended("atan", &(y / x), None, angle)?;
    Ok(if *x > D::zero() {
        base
    } else if *y >= D::zero() {
        base + half_turn(angle)
    } else {
        base - half_turn(angle)
    })
}

/// A random number from 0 up to 1, with the randomness that seeds hash maps.
pub fn random_unit() -> D {
    use std::hash::{BuildHasher, RandomState};
    let bits = RandomState::new().hash_one(std::time::SystemTime::now());
    D::from(bits) / D::from(1u128 << 64)
}

fn binary(f: &str, a: D, b: D, angle: Angle) -> Result<D, EvalError> {
    use EvalError::Undefined;
    Ok(match f {
        "gcd" | "lcm" => {
            let (m, n) = (whole(&a)?, whole(&b)?);
            let divisor = gcd(m.clone(), n.clone());
            if f == "gcd" {
                D::from(divisor).abs()
            } else if divisor.is_zero() {
                D::zero()
            } else {
                D::from(m * n / divisor).abs()
            }
        }
        "nCr" | "nPr" => arrangements(&a, &b, f == "nCr")?,
        "round" => {
            let places = b
                .to_i64()
                .filter(|n| b == *n && (-100..=100).contains(n))
                .ok_or(Undefined)?;
            a.with_scale_round(places, bigdecimal::RoundingMode::HalfUp)
        }
        "min" => a.min(b),
        "max" => a.max(b),
        "hypot" => (&a * &a + &b * &b).sqrt().ok_or(Undefined)?,
        "atan2" => atan2(&a, &b, angle)?,
        _ => extended(f, &a, Some(&b), angle)?,
    })
}

/// Why an expression has no value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EvalError {
    DivisionByZero,
    /// A name that is not a known constant or bound variable.
    UnknownVariable(String),
    /// A function name that is not supported, with its number of arguments.
    UnknownFunction(String, usize),
    /// A known function called with the wrong number of arguments.
    WrongArgumentCount {
        name: String,
        expected: usize,
        found: usize,
    },
    /// Text that is not a valid expression.
    InvalidExpression,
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
            Self::WrongArgumentCount {
                name,
                expected,
                found,
            } => write!(f, "'{name}' takes {expected} argument(s), not {found}"),
            Self::InvalidExpression => f.write_str("invalid expression"),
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
    ("atan2", 2),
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
    ("gcd", 2),
    ("hypot", 2),
    ("lcm", 2),
    ("ln", 1),
    ("log", 1),
    ("log2", 1),
    ("logbase", 2),
    ("max", 2),
    ("min", 2),
    ("nCr", 2),
    ("nPr", 2),
    ("pow", 2),
    ("rand", 0),
    ("root", 2),
    ("round", 1),
    ("round", 2),
    ("sec", 1),
    ("sech", 1),
    ("sin", 1),
    ("sinh", 1),
    ("sqrt", 1),
    ("tan", 1),
    ("tanh", 1),
    ("trunc", 1),
];

/// Functions that also take more than two arguments, folding them in turn.
const VARIADIC: &[&str] = &["gcd", "lcm", "max", "min"];

/// Other names for functions, as Russian and older textbooks write them.
const ALIASES: &[(&str, &str)] = &[
    ("arccos", "acos"),
    ("arccot", "acot"),
    ("arcctg", "acot"),
    ("arcsin", "asin"),
    ("arctan", "atan"),
    ("arctg", "atan"),
    ("ctg", "cot"),
    ("lg", "log"),
    ("tg", "tan"),
];

/// The name the evaluator uses for a function written as `name`, in any case.
pub(crate) fn function_name(name: &str) -> Option<&'static str> {
    let name = ALIASES
        .iter()
        .find(|(alias, _)| alias.eq_ignore_ascii_case(name))
        .map_or(name, |&(_, function)| function);
    FUNCTIONS
        .iter()
        .find(|(function, _)| function.eq_ignore_ascii_case(name))
        .map(|&(function, _)| function)
}

/// Whether expressions can call a function with this name.
pub fn is_function(name: &str) -> bool {
    function_name(name).is_some()
}

/// Evaluates the text that Scientific shows, or says why it has no value.
///
/// A number written with at least 64 significant digits, some of them after
/// the decimal point, is taken as an earlier rounded result that is used
/// again, so that `0.999…9 - 1` after 1/3 × 3 is 0.
pub fn compute(text: &str, angle: Angle) -> Result<D, EvalError> {
    if text.len() > MAX_INPUT {
        return Err(EvalError::InvalidExpression);
    }
    let expr = Expr::parse(text, Syntax::default()).map_err(|_| EvalError::InvalidExpression)?;
    run(
        &expr,
        angle,
        |_| None,
        &mut Vec::new(),
        |number| number.digits() >= ROUNDED_SCALE as u64 && number.fractional_digit_count() > 0,
    )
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
    evaluate_with(
        expr,
        angle,
        |name| match name {
            "x" => x.cloned(),
            "y" => y.cloned(),
            _ => None,
        },
        stack,
    )
}

/// A sum whose value falls this many digits below its larger operand is
/// treated as zero when an operand was rounded: the digits left are rounding
/// error, as in `(1/3)*3 - 1`.
const CANCELLATION_DIGITS: i64 = 50;
/// A value with this many decimal places is treated as rounded when nothing
/// else tells: pi and trigonometric results keep 64, quotients 100.
const ROUNDED_SCALE: i64 = 64;

/// Whether a value of unknown origin looks rounded.
pub(crate) fn is_rounded(value: &D) -> bool {
    let places = value.fractional_digit_count();
    // Quotients keep 100 significant digits and functions 72, however large
    // they are.
    places >= ROUNDED_SCALE || (places > 0 && value.digits() >= 70)
}

/// A rounded value without the digits its rounding error may have reached,
/// so that `floor(1/3*3)` is 1 rather than 0.
pub fn settle(value: D, rounded: bool) -> D {
    if rounded && value.digits() > TRUSTED_DIGITS {
        value
            .with_precision_round(
                NonZeroU64::new(TRUSTED_DIGITS).unwrap(),
                bigdecimal::RoundingMode::HalfEven,
            )
            .normalized()
    } else {
        value
    }
}

/// `base^n` for a whole `n`, exact while the result has at most
/// [`MAX_DIGITS`] digits and rounded to 100 digits otherwise. The flag says
/// whether it was rounded.
fn whole_power(base: &D, n: i32) -> (D, bool) {
    let exponent = n.unsigned_abs();
    if n >= 0 && base.digits().saturating_mul(u64::from(exponent)) <= MAX_DIGITS {
        let (digits, scale) = base.as_bigint_and_exponent();
        return (D::new(digits.pow(exponent), scale * i64::from(n)), false);
    }
    (base.powi(i64::from(n)), true)
}

/// `a % b`, where `rounded` operands leave a remainder within their rounding
/// error of 0 or of `b` as 0, as in `1 % (1/3)`.
fn remainder(a: D, b: D, rounded: bool) -> D {
    let (a, b) = (settle(a, rounded), settle(b, rounded));
    let value = a % &b;
    if rounded {
        let error = b.abs() * D::new(1.into(), CANCELLATION_DIGITS);
        if value.abs() <= error || b.abs() - value.abs() <= error {
            return D::zero();
        }
    }
    value
}

/// Whether `a + b` or `a - b`, giving `sum`, lost every digit that rounded
/// operands carried.
pub(crate) fn cancels(a: &D, b: &D, sum: &D) -> bool {
    use crate::format::magnitude;
    !(a.is_zero() || b.is_zero() || sum.is_zero())
        && magnitude(sum) < magnitude(a).max(magnitude(b)) - CANCELLATION_DIGITS
}

/// Whether a value is short and small enough to keep calculating with.
fn fits(value: &D) -> bool {
    // Counting digits is slow next to the sizes, which settle almost every
    // value: 13,000 bits are fewer than 4,096 digits.
    let (number, scale) = value.as_bigint_and_scale();
    (number.bits() < 13_000 && scale.unsigned_abs() < 5_000)
        || (value.digits() <= MAX_DIGITS && crate::format::magnitude(value).abs() <= MAX_MAGNITUDE)
}

/// Pops a value and whether it was rounded.
fn pop(stack: &mut Vec<D>, rounded: &mut u128) -> Result<(D, bool), EvalError> {
    let value = stack.pop().ok_or(EvalError::Undefined)?;
    let i = stack.len();
    let bit = if i < 128 { 1u128 << i } else { 0 };
    let was_rounded = *rounded & bit != 0;
    *rounded &= !bit;
    Ok((value, was_rounded))
}

/// Whether a function depends on which side of a whole number its argument
/// lies, so that rounding error is removed from the argument first.
fn counts_whole_numbers(f: &str) -> bool {
    matches!(
        f,
        "floor" | "ceil" | "frac" | "trunc" | "round" | "fact" | "gcd" | "lcm" | "nCr" | "nPr"
    )
}

/// Whether a function keeps exact arguments exact.
fn exact_function(f: &str, value: &D) -> bool {
    match f {
        "abs" | "min" | "max" | "rand" => true,
        // Exact roots are short; others keep 100 digits.
        "sqrt" | "cbrt" | "hypot" => !is_rounded(value),
        _ => false,
    }
}

/// Evaluates a parsed expression, reading names through `variable` before
/// the constants `pi` and `e`.
pub fn evaluate_with(
    expr: &Expr,
    angle: Angle,
    variable: impl Fn(&str) -> Option<D>,
    stack: &mut Vec<D>,
) -> Result<D, EvalError> {
    run(expr, angle, variable, stack, |_| false)
}

/// [`evaluate_with`], where `rounded_number` says which numbers in the
/// expression were rounded before.
fn run(
    expr: &Expr,
    angle: Angle,
    variable: impl Fn(&str) -> Option<D>,
    stack: &mut Vec<D>,
    rounded_number: impl Fn(&D) -> bool,
) -> Result<D, EvalError> {
    use EvalError::{DivisionByZero, Undefined};
    stack.clear();
    // Bit i is set when stack[i] was rounded, as 1/3 and pi are. Deeper
    // entries count as exact, which only keeps their digits.
    let mut rounded: u128 = 0;
    let mut values = Vec::new();
    for token in expr.tokens() {
        let (value, inexact) = match token {
            Token::Number(n) => (n.clone(), rounded_number(n)),
            Token::Var(name) => match variable(name) {
                Some(value) => {
                    let inexact = is_rounded(&value);
                    (value, inexact)
                }
                None => match name.as_str() {
                    "pi" | "Pi" | "PI" => (PI_DECIMAL.clone(), true),
                    "e" => (E.clone(), true),
                    _ => return Err(EvalError::UnknownVariable(name.clone())),
                },
            },
            Token::Negate => {
                let (value, inexact) = pop(stack, &mut rounded)?;
                (-value, inexact)
            }
            Token::Binary(op) => {
                let (b, b_inexact) = pop(stack, &mut rounded)?;
                let (a, a_inexact) = pop(stack, &mut rounded)?;
                let inexact = a_inexact || b_inexact;
                match op {
                    Op::Add | Op::Sub => {
                        let value = if *op == Op::Add { &a + &b } else { &a - &b };
                        if inexact && cancels(&a, &b, &value) {
                            (D::zero(), false)
                        } else {
                            (value, inexact)
                        }
                    }
                    Op::Mul => (a * b, inexact),
                    Op::Div | Op::Rem if b.is_zero() => return Err(DivisionByZero),
                    Op::Div => {
                        // Exact quotients are short; others keep 100 digits.
                        let value = a / b;
                        let inexact = inexact || is_rounded(&value);
                        (value, inexact)
                    }
                    Op::Rem => (remainder(a, b, inexact), inexact),
                    // 0^-n divides by zero, as Windows Calculator reports.
                    Op::Pow if a.is_zero() && b < D::zero() => return Err(DivisionByZero),
                    Op::Pow => {
                        let b = settle(b, b_inexact);
                        match b.to_i32().filter(|n| b == *n && (-1024..=1024).contains(n)) {
                            Some(n) if !(a.is_zero() && n <= 0) => {
                                let (value, rounded) = whole_power(&a, n);
                                (value, inexact || rounded)
                            }
                            _ => (extended("pow", &a, Some(&b), angle)?, true),
                        }
                    }
                }
            }
            Token::Func(written, arguments) => {
                let unknown = || EvalError::UnknownFunction(written.clone(), *arguments);
                let f = function_name(written).ok_or_else(unknown)?;
                let variadic = VARIADIC.contains(&f) && *arguments > 2;
                if !variadic && !FUNCTIONS.contains(&(f, *arguments)) {
                    return Err(match FUNCTIONS.iter().find(|&&(name, _)| name == f) {
                        Some(&(_, expected)) => EvalError::WrongArgumentCount {
                            name: written.clone(),
                            expected,
                            found: *arguments,
                        },
                        None => unknown(),
                    });
                }
                let whole = counts_whole_numbers(f);
                values.clear();
                let mut inexact = false;
                for _ in 0..*arguments {
                    let (value, rounded) = pop(stack, &mut rounded)?;
                    inexact |= rounded;
                    values.push(if whole { settle(value, rounded) } else { value });
                }
                values.reverse();
                let value = match values.as_slice() {
                    [] => random_unit(),
                    [a] => unary(f, a.clone(), angle)?,
                    [first, rest @ ..] => rest
                        .iter()
                        .try_fold(first.clone(), |acc, b| binary(f, acc, b.clone(), angle))?,
                };
                let inexact = match f {
                    // The fraction of a rounded number is as rounded as it.
                    "frac" => inexact,
                    "fact" => !values[0].is_integer(),
                    // Other functions of whole numbers give exact results.
                    _ if whole => false,
                    _ => inexact || !exact_function(f, &value),
                };
                (value, inexact)
            }
        };
        let value = if value.is_zero() {
            D::zero()
        } else if fits(&value) {
            value
        } else {
            return Err(EvalError::OutOfRange);
        };
        let i = stack.len();
        if inexact && i < 128 {
            rounded |= 1 << i;
        }
        stack.push(value);
    }
    stack.pop().ok_or(Undefined)
}

fn unary(f: &str, a: D, angle: Angle) -> Result<D, EvalError> {
    use EvalError::{OutOfRange, Undefined};
    Ok(match f {
        "sqrt" => a.sqrt().ok_or(Undefined)?,
        "abs" => a.abs(),
        "sin" | "cos" | "tan" => trig(f, a, angle).ok_or(Undefined)?,
        "cbrt" => a.cbrt(),
        "floor" => a.with_scale_round(0, bigdecimal::RoundingMode::Floor),
        "ceil" => a.with_scale_round(0, bigdecimal::RoundingMode::Ceiling),
        "frac" => &a - a.with_scale(0),
        "trunc" => a.with_scale(0),
        "round" => a.with_scale_round(0, bigdecimal::RoundingMode::HalfUp),
        "fact" if a.abs() > MAX_FACTORIAL => return Err(OutOfRange),
        // Numbers that are not whole use Γ(x + 1), as Windows Calculator does.
        "fact" if !a.is_integer() => gamma(&(a + 1))?,
        "fact" => {
            let n = a.to_u32().ok_or(Undefined)?;
            (1..=n).fold(D::from(1), |v, k| v * k)
        }
        "dms" | "degrees" => {
            let x = a.abs();
            let h = x.with_scale(0);
            let (base, other): (i32, i32) = if f == "dms" { (60, 100) } else { (100, 60) };
            let m = (x - &h) * base;
            let whole = m.with_scale(0);
            let v = h + (&whole + (m - &whole) * base / other) / other;
            if a < D::zero() { -v } else { v }
        }
        "sec" | "csc" | "cot" => {
            let denominator =
                trig(if f == "sec" { "cos" } else { "sin" }, a.clone(), angle).ok_or(Undefined)?;
            if denominator.is_zero() {
                return Err(Undefined);
            }
            (if f == "cot" {
                trig("cos", a, angle).ok_or(Undefined)?
            } else {
                D::from(1)
            }) / denominator
        }
        _ => extended(f, &a, None, angle)?,
    })
}

/// Largest `n` for which `fact(n)` is evaluated.
pub const MAX_FACTORIAL: u32 = 1000;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::format::{scientific as display, scientific_digits as display_digits};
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
            let value =
                compute(input, Angle::Degrees).unwrap_or_else(|error| panic!("{input}: {error}"));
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
        assert_eq!(
            compute("1/0", Angle::Degrees),
            Err(EvalError::DivisionByZero)
        );
        assert_eq!(
            compute("tan(90)", Angle::Degrees),
            Err(EvalError::Undefined)
        );
    }

    #[test]
    fn writes_large_and_small_results_with_one_exponent_style() {
        for (input, expected) in [
            ("2^100", "1267650600228229401496703205376"),
            ("10^31", "10000000000000000000000000000000"),
            ("10^32", "1e+32"),
            ("10^40", "1e+40"),
            ("2^200", "1.6069380442589902755419620923412e+60"),
            ("-2^200", "-1.6069380442589902755419620923412e+60"),
            ("1e-8", "0.00000001"),
            ("1e-50", "1e-50"),
            ("1/7e30", "1.4285714285714285714285714285714e-31"),
            ("-1.5e-9", "-1.5e-9"),
            ("0", "0"),
        ] {
            assert_eq!(display(&compute(input, Angle::Degrees).unwrap()), expected);
        }
    }

    #[test]
    fn extends_factorials_with_the_gamma_function() {
        // References from mpmath at 50 digits, rounded to 32.
        for (input, expected) in [
            ("fact(0.5)", "0.88622692545275801364908374167057"),
            ("fact(-0.5)", "1.7724538509055160272981674833411"),
            ("fact(10.5)", "11899423.083962248457013028738683"),
            ("fact(-2.5)", "2.3632718012073547030642233111215"),
            ("fact(-10.25)", "0.0000069503384943770399587513279605074"),
            ("fact(0.001)", "0.99942377248459546611498220129964"),
            ("fact(33.3)", "2.4933633396420613004613580627819e+37"),
            ("fact(170.5)", "9.483367566824799336253405469205e+307"),
            ("fact(999.5)", "1.2723011956950554641822441803774e+2566"),
        ] {
            assert_eq!(
                display(&compute(input, Angle::Degrees).unwrap()),
                expected,
                "{input}"
            );
        }
    }

    #[test]
    fn evaluates_number_theory_rounding_and_two_argument_functions() {
        for (input, angle, expected) in [
            ("gcd(12, 18)", Angle::Degrees, "6"),
            ("gcd(-12, 18)", Angle::Degrees, "6"),
            ("gcd(0, 0)", Angle::Degrees, "0"),
            ("lcm(4, -6)", Angle::Degrees, "12"),
            ("lcm(0, 5)", Angle::Degrees, "0"),
            ("nCr(52, 5)", Angle::Degrees, "2598960"),
            ("nCr(5, 7)", Angle::Degrees, "0"),
            ("nPr(10, 3)", Angle::Degrees, "720"),
            (
                "nCr(10^30, 2)",
                Angle::Degrees,
                "4.999999999999999999999999999995e+59",
            ),
            ("round(2.5)", Angle::Degrees, "3"),
            ("round(-2.5)", Angle::Degrees, "-3"),
            ("round(1234.5678, 2)", Angle::Degrees, "1234.57"),
            ("round(1234.5678, -2)", Angle::Degrees, "1200"),
            ("min(2, -3)", Angle::Degrees, "-3"),
            ("max(2, -3)", Angle::Degrees, "2"),
            ("hypot(5, 12)", Angle::Degrees, "13"),
            ("atan2(1, 1)", Angle::Degrees, "45"),
            ("atan2(-1, -1)", Angle::Gradians, "-150"),
            ("atan2(1, 0)", Angle::Degrees, "90"),
            (
                "atan2(0, -1)",
                Angle::Radians,
                "3.1415926535897932384626433832795",
            ),
            ("2pi", Angle::Degrees, "6.283185307179586476925286766559"),
            ("e", Angle::Degrees, "2.7182818284590452353602874713527"),
        ] {
            assert_eq!(
                display(&compute(input, angle).unwrap()),
                expected,
                "{input}"
            );
        }
        let random = compute("rand()", Angle::Degrees).unwrap();
        assert!(random >= D::zero() && random < 1);
        assert_ne!(random, compute("rand()", Angle::Degrees).unwrap());
    }

    #[test]
    fn rounds_to_fewer_digits_on_request() {
        let third = compute("1/3", Angle::Degrees).unwrap();
        assert_eq!(display_digits(&third, 5), "0.33333");
        assert_eq!(display_digits(&D::from(123456789), 3), "123000000");
        assert_eq!(display_digits(&third, 100), display(&third));
    }

    #[test]
    fn reads_variables_before_constants() {
        let expr: Expr = "2a + e".parse().unwrap();
        let value = evaluate_with(
            &expr,
            Angle::Degrees,
            |name| (name == "a").then(|| D::from(3)),
            &mut Vec::new(),
        );
        assert_eq!(
            display(&value.unwrap()),
            "8.7182818284590452353602874713527"
        );
    }

    #[test]
    fn tells_overflow_from_undefined_results() {
        use EvalError::{DivisionByZero, OutOfRange, Undefined};
        for (input, error) in [
            ("10^1000000", OutOfRange),
            ("exp(100000)", OutOfRange),
            ("exp(10000000000)", OutOfRange),
            ("fact(1001)", OutOfRange),
            ("fact(1e12)", OutOfRange),
            ("fact(-2)", Undefined),
            ("gcd(1.5, 2)", Undefined),
            ("nCr(-1, 2)", Undefined),
            ("round(1, 0.5)", Undefined),
            ("atan2(0, 0)", Undefined),
            ("nCr(100000, 50000)", OutOfRange),
            ("nPr(10^20, 2000)", OutOfRange),
            ("fact(-1)", Undefined),
            ("sqrt(-1)", Undefined),
            ("asin(2)", Undefined),
            ("ln(0)", Undefined),
            ("ln(-1)", Undefined),
            ("0^-1", DivisionByZero),
            ("1/0", DivisionByZero),
        ] {
            assert_eq!(compute(input, Angle::Degrees), Err(error), "{input}");
        }
        assert_eq!(
            compute("root(8)", Angle::Degrees),
            Err(EvalError::WrongArgumentCount {
                name: "root".into(),
                expected: 2,
                found: 1
            })
        );
        assert_eq!(
            compute("2+", Angle::Degrees),
            Err(EvalError::InvalidExpression)
        );
    }

    #[test]
    fn shows_zero_when_rounding_error_is_all_that_is_left() {
        for (input, angle, expected) in [
            ("(1/3)*3-1", Angle::Degrees, "0"),
            ("sqrt(2)^2-2", Angle::Degrees, "0"),
            ("1-1/7*7", Angle::Degrees, "0"),
            ("sin(pi)", Angle::Radians, "0"),
            ("tan(pi)", Angle::Radians, "0"),
            ("sin(2pi)", Angle::Radians, "0"),
            ("cos(3pi/2)", Angle::Radians, "0"),
            ("sin(pi)+1", Angle::Radians, "1"),
            // Exact operands keep every digit, however many cancel.
            ("2^200+1-2^200", Angle::Degrees, "1"),
            ("1e-60+1-1", Angle::Degrees, "1e-60"),
            ("0.1+0.2-0.3", Angle::Degrees, "0"),
            // A real difference from a rounded operand stays.
            (
                "pi-3.14159265358979323846264338327950288",
                Angle::Degrees,
                "4.1971693993751058209749445923e-36",
            ),
            ("sin(1e-20)", Angle::Radians, "1e-20"),
        ] {
            assert_eq!(
                display(&compute(input, angle).unwrap()),
                expected,
                "{input}"
            );
        }
    }

    #[test]
    fn takes_odd_roots_of_negative_numbers() {
        for (input, expected) in [
            ("root(-8; 3)", "-2"),
            ("root(-8; -3)", "-0.5"),
            ("root(-32; 5)", "-2"),
        ] {
            assert_eq!(
                display(&compute(input, Angle::Degrees).unwrap()),
                expected,
                "{input}"
            );
        }
        assert_eq!(
            compute("root(-8; 2)", Angle::Degrees),
            Err(EvalError::Undefined)
        );
    }

    #[test]
    fn folds_min_max_gcd_and_lcm_over_many_arguments() {
        for (input, expected) in [
            ("min(4; 2; 8; 3)", "2"),
            ("max(4; -2; 8; 3)", "8"),
            ("gcd(12; 18; 30)", "6"),
            ("lcm(2; 3; 4)", "12"),
            ("5!", "120"),
            ("3!^2", "36"),
            ("0.5!", "0.88622692545275801364908374167057"),
        ] {
            assert_eq!(
                display(&compute(input, Angle::Degrees).unwrap()),
                expected,
                "{input}"
            );
        }
        assert!(matches!(
            compute("round(1; 2; 3)", Angle::Degrees),
            Err(EvalError::WrongArgumentCount { .. })
        ));
    }

    #[test]
    fn counts_whole_numbers_without_rounding_error() {
        for (input, expected) in [
            ("floor(1/3*3)", "1"),
            ("ceil(sqrt(2)^2)", "2"),
            ("trunc(1/7*7)", "1"),
            ("frac(1/3*3)", "0"),
            ("(1/3*3) % 1", "0"),
            ("1 % (1/3)", "0"),
            ("7 % 3", "1"),
            ("-7 % 3", "-1"),
            ("gcd(1/3*3; 2)", "1"),
            ("(1/3*3)!", "1"),
            ("round(1/3*3*2.5; 0)", "3"),
            ("1e40/3*3-1e40", "0"),
            ("2^(1/3*9)", "8"),
        ] {
            assert_eq!(
                display(&compute(input, Angle::Degrees).unwrap()),
                expected,
                "{input}"
            );
        }
    }

    #[test]
    fn keeps_whole_powers_and_large_magnitudes() {
        for (input, expected) in [
            // 2^400 has 121 digits, more than quotients keep.
            ("2^400 % 7", "2"),
            ("10^3000", "1e+3000"),
            ("10^9999", "1e+9999"),
            ("sqrt(1e-3000)", "1e-1500"),
            ("0 * 1e-9999", "0"),
        ] {
            assert_eq!(
                display(&compute(input, Angle::Degrees).unwrap()),
                expected,
                "{input}"
            );
        }
        for input in ["10^10000", "1e9999 * 10", "1e-9999 / 10", "3^100000"] {
            assert_eq!(
                compute(input, Angle::Degrees),
                Err(EvalError::OutOfRange),
                "{input}"
            );
        }
        // Reference from mpmath with 3400 digits.
        assert_eq!(
            display(&compute("sin(10^3000)", Angle::Radians).unwrap()),
            "0.83483907032619924281695204825446"
        );
    }

    #[test]
    fn treats_long_results_used_again_as_rounded() {
        // What Scientific evaluates after 1 ÷ 3 = × 3 = − 1 =.
        let product = compute("1/3*3", Angle::Degrees).unwrap().to_string();
        assert_eq!(
            display(&compute(&format!("{product}-1"), Angle::Degrees).unwrap()),
            "0"
        );
        // A result of more than 1024 characters can be used again.
        let factorial = compute("fact(1000)", Angle::Degrees).unwrap().to_string();
        assert_eq!(
            display(&compute(&format!("{factorial}/fact(999)"), Angle::Degrees).unwrap()),
            "1000"
        );
    }

    #[test]
    fn reads_function_names_in_any_case_and_their_aliases() {
        for (input, expected) in [
            ("SIN(30)", "0.5"),
            ("NCR(5; 2)", "10"),
            ("arctg(1)", "45"),
            ("lg(1000)", "3"),
            ("Arcsin(0.5)", "30"),
            ("PI - Pi", "0"),
        ] {
            assert_eq!(
                display(&compute(input, Angle::Degrees).unwrap()),
                expected,
                "{input}"
            );
        }
    }

    #[test]
    fn finishes_functions_whose_value_is_exact() {
        // These never returned while results were correctly rounded.
        for (input, expected) in [
            ("4^0.5", "2"),
            ("16^0.25", "2"),
            ("2.25^0.5", "1.5"),
            ("4^-0.5", "0.5"),
            ("pow(9; 0.5)", "3"),
            ("root(4; 2)", "2"),
            ("root(1; 5)", "1"),
            ("exp(0)", "1"),
            ("ln(1)", "0"),
            ("log2(8)", "3"),
            ("logbase(100; 10)", "2"),
            ("acosh(1)", "0"),
            ("floor(4^0.5)", "2"),
            ("4^0.5 - 2", "0"),
        ] {
            assert_eq!(
                display(&compute(input, Angle::Degrees).unwrap()),
                expected,
                "{input}"
            );
        }
    }
}
