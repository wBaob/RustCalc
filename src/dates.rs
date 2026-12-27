//! Date calculation: the difference between two dates, and adding or
//! subtracting years, months and days, as Windows Calculator does.

use chrono::{Datelike, Days, Months, NaiveDate};

/// The first and last years that date calculation accepts.
pub const YEARS: std::ops::RangeInclusive<i32> = 1601..=9999;

/// Adds or subtracts `[years, months, days]`. Adding goes from the largest
/// part down; subtracting removes days first, then months, as
/// DateCalculationEngine does when it clamps month ends.
pub fn shift(start: NaiveDate, delta: [u32; 3], subtract: bool) -> Option<NaiveDate> {
    let years = Months::new(delta[0].checked_mul(12)?);
    let months = Months::new(delta[1]);
    let days = Days::new(u64::from(delta[2]));
    if subtract {
        start
            .checked_sub_days(days)?
            .checked_sub_months(months)?
            .checked_sub_months(years)
    } else {
        start
            .checked_add_months(years)?
            .checked_add_months(months)?
            .checked_add_days(days)
    }
    .filter(|date| YEARS.contains(&date.year()))
}

/// The time between two dates in whole years, months, weeks and days, and
/// the total number of days.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Difference {
    pub years: u32,
    pub months: u32,
    pub weeks: u32,
    pub days: u32,
    pub total_days: u32,
}

/// The difference between two dates in either order, or `None` when they
/// are the same date.
pub fn difference(from: NaiveDate, to: NaiveDate) -> Option<Difference> {
    if from == to {
        return None;
    }
    let (start, end) = (from.min(to), from.max(to));
    let mut years = (end.year() - start.year()) as u32;
    let mut pivot = start.checked_add_months(Months::new(years * 12))?;
    if pivot > end {
        years -= 1;
        pivot = start.checked_add_months(Months::new(years * 12))?;
    }
    let mut months =
        ((end.year() - pivot.year()) * 12 + end.month() as i32 - pivot.month() as i32) as u32;
    let mut anchor = pivot.checked_add_months(Months::new(months))?;
    if anchor > end {
        months -= 1;
        anchor = pivot.checked_add_months(Months::new(months))?;
    }
    let remainder = (end - anchor).num_days() as u32;
    Some(Difference {
        years,
        months,
        weeks: remainder / 7,
        days: remainder % 7,
        total_days: (end - start).num_days() as u32,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn date(y: i32, m: u32, d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, d).unwrap()
    }

    #[test]
    fn clamps_month_ends_and_handles_leap_years() {
        assert_eq!(
            shift(date(2024, 1, 31), [0, 1, 0], false),
            Some(date(2024, 2, 29))
        );
        assert_eq!(
            shift(date(2024, 3, 31), [0, 1, 1], true),
            Some(date(2024, 2, 29))
        );
        assert_eq!(
            shift(date(2023, 2, 28), [1, 0, 0], false),
            Some(date(2024, 2, 28))
        );
        assert_eq!(
            shift(date(2024, 2, 29), [1, 1, 0], false),
            Some(date(2025, 3, 28))
        );
        assert_eq!(
            shift(date(2007, 3, 10), [0, 1, 10], true),
            Some(date(2007, 1, 28))
        );
        assert_eq!(
            shift(date(2008, 3, 31), [0, 1, 10], false),
            Some(date(2008, 5, 10))
        );
        assert_eq!(
            shift(date(2008, 1, 31), [0, 1, 10], false),
            Some(date(2008, 3, 10))
        );
        assert_eq!(
            shift(date(2008, 3, 10), [0, 1, 10], true),
            Some(date(2008, 1, 29))
        );
    }

    #[test]
    fn stays_within_the_calendar_years() {
        assert_eq!(shift(date(9999, 12, 31), [0, 0, 1], false), None);
        assert_eq!(shift(date(9999, 12, 30), [0, 0, 2], false), None);
        assert_eq!(shift(date(1601, 1, 1), [0, 0, 1], true), None);
        assert_eq!(shift(date(2024, 1, 1), [u32::MAX, 0, 0], false), None);
    }

    #[test]
    fn splits_differences_into_calendar_units() {
        let part = |from, to| difference(from, to).unwrap();
        assert_eq!(difference(date(2024, 1, 1), date(2024, 1, 1)), None);
        let leap = part(date(2024, 1, 31), date(2024, 2, 29));
        assert_eq!(
            (leap.months, leap.weeks, leap.days, leap.total_days),
            (1, 0, 0, 29)
        );
        let year = part(date(2025, 1, 1), date(2024, 1, 1));
        assert_eq!((year.years, year.total_days), (1, 366));
        let mixed = part(date(2008, 2, 29), date(2008, 3, 31));
        assert_eq!((mixed.months, mixed.weeks, mixed.days), (1, 0, 2));
        assert_eq!(part(date(2024, 2, 29), date(2024, 3, 1)).days, 1);
    }
}
