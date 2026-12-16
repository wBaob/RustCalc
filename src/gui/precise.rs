use super::Angle;
use bigdecimal::{num_bigint::BigInt, BigDecimal as D, ToPrimitive, Zero};
use meval::tokenizer::{Operation::*, Token::*};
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
    if x.abs() > D::from(0) && x.abs() < D::new(1.into(), 24) {
        return None;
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

pub(super) fn compute(text: &str, angle: Angle) -> Option<D> {
    if text.len() > 1024 || text.contains(['e', 'E']) {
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
    let expr = text.parse::<meval::Expr>().ok()?;
    // RPN preserves operand order. Read the original digits before f64 rounding.
    let mut literals = text
        .split(|c: char| !c.is_ascii_digit() && c != '.')
        .filter(|x| !x.is_empty());
    let mut stack: Vec<D> = Vec::new();
    for token in expr.iter() {
        let value = match token {
            Number(_) => literals.next()?.parse::<D>().ok()?,
            Unary(Minus) => -stack.pop()?,
            Unary(Plus) => continue,
            Binary(op) => {
                let b = stack.pop()?;
                let a = stack.pop()?;
                match op {
                    Plus => a + b,
                    Minus => a - b,
                    Times => a * b,
                    Div if !b.is_zero() => a / b,
                    Pow => {
                        let n = b.to_i32()?;
                        if b != D::from(n)
                            || !(-1024..=1024).contains(&n)
                            || (a.is_zero() && n <= 0)
                        {
                            return None;
                        }
                        a.powi(i64::from(n))
                    }
                    _ => return None,
                }
            }
            Func(f, Some(1)) => {
                let a = stack.pop()?;
                match f.as_str() {
                    "sqrt" => a.sqrt()?,
                    "abs" => a.abs(),
                    "sin" | "cos" | "tan" => trig(f, a, angle)?,
                    _ => return None,
                }
            }
            _ => return None,
        };
        if value.fractional_digit_count().unsigned_abs() > 2048 || value.digits() > 4096 {
            return None;
        }
        stack.push(value);
    }
    stack.pop()
}

pub(super) fn display(value: &D) -> String {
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
