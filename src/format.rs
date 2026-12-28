//! Number formatting shared by every mode. Results use ASCII: `.` before the
//! fraction and `-` for negative numbers. The desktop app localizes them.

use bigdecimal::{BigDecimal as D, Zero, num_bigint::BigInt};
use std::num::NonZeroU64;

/// Significant digits that Scientific and the command line show.
pub const SCIENTIFIC_DIGITS: u64 = 32;
/// Significant digits that Standard shows.
pub const STANDARD_DIGITS: u64 = 16;

/// The power of ten of the leading digit: 2 for 123, -3 for 0.00456.
pub fn magnitude(n: &D) -> i64 {
    n.digits() as i64 - n.fractional_digit_count() - 1
}

fn round_significant(value: &D, digits: u64) -> D {
    value
        .with_precision_round(
            NonZeroU64::new(digits.max(1)).unwrap(),
            bigdecimal::RoundingMode::HalfEven,
        )
        .normalized()
}

/// One digit before the point and a signed exponent, such as `1.5e+40`.
fn with_exponent(rounded: &D) -> String {
    let (digits, _) = rounded.as_bigint_and_exponent();
    let sign = if digits < BigInt::zero() { "-" } else { "" };
    let text = digits.magnitude().to_string();
    let (first, rest) = text.split_at(1);
    let point = if rest.is_empty() { "" } else { "." };
    format!("{sign}{first}{point}{rest}e{:+}", magnitude(rounded))
}

/// Writes 32 significant digits with an exponent whatever the size, as F-E
/// does.
pub fn exponent(value: &D) -> String {
    let rounded = round_significant(value, SCIENTIFIC_DIGITS);
    if rounded.is_zero() {
        return "0e+0".into();
    }
    with_exponent(&rounded)
}

/// Reads a number copied from elsewhere, with or without digit grouping.
///
/// Spaces, apostrophes and underscores group digits. With both a point and a
/// comma, the later one is the decimal separator. A comma alone separates
/// the decimals when `decimal_comma` says so, or when it cannot be grouping,
/// which is how the calculator has always read `1,5`.
pub fn pasted_number(text: &str, decimal_comma: bool) -> Option<D> {
    let text: String = text
        .trim()
        .chars()
        .filter(|c| !matches!(c, ' ' | '_' | '\'' | '\u{a0}' | '\u{202f}' | '\u{2009}'))
        .map(|c| if c == '\u{2212}' { '-' } else { c })
        .collect();
    let (mantissa, exponent) = match text.find(['e', 'E']) {
        Some(at) => text.split_at(at),
        None => (text.as_str(), ""),
    };
    // Whether `separator` splits the digits before the decimals in threes.
    let groups = |part: &str, separator: char| {
        let mut runs = part.trim_start_matches(['-', '+']).split(separator);
        runs.next()
            .is_some_and(|first| (1..=3).contains(&first.len()) && first != "0")
            && runs.all(|run| run.len() == 3 && run.bytes().all(|b| b.is_ascii_digit()))
    };
    let decimal = match (mantissa.rfind('.'), mantissa.rfind(',')) {
        (Some(point), Some(comma)) => Some(if point > comma { '.' } else { ',' }),
        (None, Some(_)) => {
            let commas = mantissa.matches(',').count();
            let grouping = groups(mantissa, ',') && (commas > 1 || !decimal_comma);
            (!grouping).then_some(',')
        }
        (Some(_), None) => {
            let grouping = mantissa.matches('.').count() > 1 && decimal_comma;
            (!grouping).then_some('.')
        }
        (None, None) => None,
    };
    let (whole, fraction) = match decimal {
        Some(separator) => {
            let (whole, fraction) = mantissa.rsplit_once(separator)?;
            // The decimal separator comes once.
            if whole.contains(separator) {
                return None;
            }
            (whole, Some(fraction))
        }
        None => (mantissa, None),
    };
    let grouped = whole.contains([',', '.']);
    if grouped {
        let separator = if whole.contains(',') { ',' } else { '.' };
        if !groups(whole, separator) {
            return None;
        }
    }
    let mut plain: String = whole.chars().filter(|c| !matches!(c, ',' | '.')).collect();
    if let Some(fraction) = fraction {
        plain.push('.');
        plain.push_str(fraction);
    }
    plain.push_str(exponent);
    if !plain.bytes().any(|b| b.is_ascii_digit()) {
        return None;
    }
    plain
        .parse::<D>()
        .ok()
        .filter(|value| value.digits() <= 4096 && magnitude(value).abs() <= 9999)
}

/// Rounds to 32 significant digits, the precision Scientific shows.
///
/// Numbers from 1e-8 up to 32 integer digits are written in full. Others use
/// one digit before the point and a signed exponent, such as `1.5e+40`.
pub fn scientific(value: &D) -> String {
    scientific_digits(value, SCIENTIFIC_DIGITS)
}

/// Like [`scientific`], rounded to `digits` significant digits, at most 32.
pub fn scientific_digits(value: &D, digits: u64) -> String {
    let rounded = round_significant(value, digits.clamp(1, SCIENTIFIC_DIGITS));
    if rounded.is_zero() {
        return "0".into();
    }
    if (-8..SCIENTIFIC_DIGITS as i64).contains(&magnitude(&rounded)) {
        rounded.to_plain_string()
    } else {
        with_exponent(&rounded)
    }
}

/// Rounds to the 16 digits that Standard shows, switching to an exponent
/// outside 1e-8 to 1e16, as Windows Calculator does.
pub fn standard(value: &D) -> String {
    let rounded = round_significant(value, STANDARD_DIGITS);
    if rounded.is_zero() {
        return "0".into();
    }
    if (-8..STANDARD_DIGITS as i64).contains(&magnitude(&rounded)) {
        rounded.to_plain_string()
    } else {
        with_exponent(&rounded)
    }
}

/// Rounds to a fixed number of decimal places and drops trailing zeros.
pub fn fixed(n: &D, places: usize) -> String {
    n.with_scale_round(places as i64, bigdecimal::RoundingMode::HalfEven)
        .normalized()
        .to_plain_string()
}

/// A converted unit value. The precision follows the entered digits and the
/// integer part, as UnitConverter.cpp in Windows Calculator chooses it.
pub fn converted(n: &D, input: &str) -> String {
    if n.is_zero() {
        return "0".into();
    }
    if !(-14..15).contains(&magnitude(n)) {
        // Seven significant digits, written as other modes write exponents.
        let rounded = round_significant(n, 7);
        return with_exponent(&rounded);
    }
    let input = if input.contains('.') {
        input.trim_end_matches('0')
    } else {
        input
    };
    let count = input
        .bytes()
        .filter(u8::is_ascii_digit)
        .count()
        .clamp(7, 15);
    let whole = 1 + magnitude(n).max(0) as usize;
    fixed(
        n,
        if magnitude(n) < -6 {
            15
        } else {
            count.saturating_sub(whole)
        },
    )
}

/// An amount of money with the currency's usual decimal places, or enough
/// places to show four significant digits of an amount below one.
pub fn currency(n: &D, code: &str) -> String {
    let decimals = match code {
        "JPY" | "KRW" | "VND" | "ISK" | "CLP" | "BIF" | "DJF" | "GNF" | "KMF" | "PYG" | "RWF"
        | "UGX" | "VUV" | "XAF" | "XOF" | "XPF" => 0,
        "BHD" | "IQD" | "JOD" | "KWD" | "LYD" | "OMR" | "TND" => 3,
        _ => 2,
    };
    if !n.is_zero() && n.abs() < 1 {
        fixed(n, decimals.max(4 + (-magnitude(n)) as usize))
    } else {
        fixed(n, decimals)
    }
}

/// Groups the integer digits of an ASCII number in threes with `separator`.
/// Text that is not a plain number, such as `1e+40`, stays as it is.
pub fn group_digits(text: &str, separator: char) -> String {
    let (sign, unsigned) = text
        .strip_prefix('-')
        .map_or(("", text), |rest| ("-", rest));
    let end = unsigned.find('.').unwrap_or(unsigned.len());
    let (integer, fraction) = unsigned.split_at(end);
    if integer.len() <= 3 || !integer.bytes().all(|byte| byte.is_ascii_digit()) {
        return text.to_owned();
    }
    let mut grouped = sign.to_owned();
    for (index, digit) in integer.chars().enumerate() {
        if index != 0 && (integer.len() - index) % 3 == 0 {
            grouped.push(separator);
        }
        grouped.push(digit);
    }
    grouped.push_str(fraction);
    grouped
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(text: &str) -> D {
        text.parse().unwrap()
    }

    #[test]
    fn writes_scientific_results() {
        assert_eq!(
            scientific(&d("1.6069380442589902755419620923412e60")),
            "1.6069380442589902755419620923412e+60"
        );
        assert_eq!(scientific(&d("-1.5e-9")), "-1.5e-9");
        assert_eq!(scientific(&d("0.00000001")), "0.00000001");
        assert_eq!(scientific_digits(&d("123456789"), 3), "123000000");
    }

    #[test]
    fn writes_standard_results() {
        assert_eq!(standard(&d("0.31622776601683793")), "0.3162277660168379");
        assert_eq!(standard(&d("-2.3")), "-2.3");
        assert_eq!(standard(&d("1e16")), "1e+16");
        assert_eq!(standard(&d("1234567890123456")), "1234567890123456");
        assert_eq!(standard(&d("1e-9")), "1e-9");
        assert_eq!(standard(&D::zero()), "0");
    }

    #[test]
    fn writes_converter_and_currency_amounts() {
        assert_eq!(converted(&d("0.017453292519943295"), "1"), "0.017453");
        assert_eq!(converted(&(D::from(1) / 3), "1"), "0.333333");
        assert_eq!(converted(&d("1.23456789"), "1.23456789"), "1.23456789");
        assert_eq!(converted(&d("123456789012345678"), "1"), "1.234568e+17");
        assert_eq!(converted(&d("1e20"), "1"), "1e+20");
        assert_eq!(currency(&d("1234.5678"), "USD"), "1234.57");
        assert_eq!(currency(&d("1234.5678"), "JPY"), "1235");
        assert_eq!(currency(&d("0.000123456"), "EUR"), "0.00012346");
        assert_eq!(fixed(&d("2.50"), 1), "2.5");
    }

    #[test]
    fn reads_pasted_numbers() {
        for (text, comma, expected) in [
            ("1,234", false, Some("1234")),
            ("1,234,567.5", false, Some("1234567.5")),
            ("1,5", false, Some("1.5")),
            ("0,125", false, Some("0.125")),
            ("1,234", true, Some("1.234")),
            ("1\u{a0}234,5", true, Some("1234.5")),
            ("1.234,5", false, Some("1234.5")),
            ("1.234.567", true, Some("1234567")),
            ("1.234.567", false, None),
            ("1'000 000", false, Some("1000000")),
            ("−2.5e3", false, Some("-2500")),
            ("12,34,5", false, None),
            ("1,23.4", false, None),
            ("abc", false, None),
            ("", false, None),
            ("1e999999999", false, None),
        ] {
            assert_eq!(
                pasted_number(text, comma),
                expected.map(d),
                "{text} comma={comma}"
            );
        }
        assert_eq!(exponent(&d("12345")), "1.2345e+4");
        assert_eq!(exponent(&d("-0.00012")), "-1.2e-4");
        assert_eq!(exponent(&D::zero()), "0e+0");
    }

    #[test]
    fn groups_integer_digits() {
        assert_eq!(group_digits("12345.67", ','), "12,345.67");
        assert_eq!(group_digits("-1234567", '\u{a0}'), "-1\u{a0}234\u{a0}567");
        assert_eq!(group_digits("123", ','), "123");
        assert_eq!(group_digits("1e+40", ','), "1e+40");
    }
}
