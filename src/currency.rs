//! Currency conversion through rates against one base currency.

use bigdecimal::{BigDecimal as D, Zero};

/// A currency with its rate against the base currency of its table.
#[derive(Clone, Debug, PartialEq)]
pub struct Rate {
    /// A country and currency name, such as "Kazakhstan - Tenge", if known.
    pub label: String,
    pub symbol: String,
    /// The ISO 4217 code, such as "KZT".
    pub quote: String,
    /// When the rate was published or downloaded, as the source writes it.
    pub date: String,
    /// Units of this currency for one unit of the base currency.
    pub rate: D,
}

/// Converts `value` from the currency at `source` to the one at `dest`.
pub fn convert(rows: &[Rate], value: &D, source: usize, dest: usize) -> Option<D> {
    let divisor = &rows.get(source)?.rate;
    if divisor.is_zero() {
        return None;
    }
    Some(value * &rows.get(dest)?.rate / divisor)
}

/// The older of the two rates' dates, or the one that has a date.
pub fn rate_date(rows: &[Rate], source: usize, dest: usize) -> Option<&str> {
    let a = rows.get(source)?.date.as_str();
    let b = rows.get(dest)?.date.as_str();
    Some(if a.is_empty() {
        b
    } else if b.is_empty() {
        a
    } else {
        a.min(b)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_cross_rates_through_the_base() {
        let row = |quote: &str, date: &str, rate: &str| Rate {
            label: String::new(),
            symbol: String::new(),
            quote: quote.into(),
            date: date.into(),
            rate: rate.parse().unwrap(),
        };
        let rows = [
            row("EUR", "2026-12-10", "0.8"),
            row("GBP", "2026-12-11", "0.7"),
        ];
        assert_eq!(
            convert(&rows, &D::from(100), 0, 1).unwrap(),
            "87.5".parse::<D>().unwrap()
        );
        assert_eq!(rate_date(&rows, 0, 1), Some("2026-12-10"));
        assert_eq!(convert(&rows, &D::from(1), 0, 5), None);
    }
}
