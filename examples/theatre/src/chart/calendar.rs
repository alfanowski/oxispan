//! Days and months as numbers, both counted from January 1970.
//!
//! The arithmetic is Howard Hinnant's, with years that start in March so that
//! the leap day is the last: <https://howardhinnant.github.io/date_algorithms.html>.

use oxispan::Date;

/// Days in the 400 years after which the calendar repeats.
const ERA: i64 = 146_097;
/// 1 January 1970, counted from 1 March of the year 0.
const EPOCH: i64 = 719_468;

/// The day of `date`.
pub(crate) fn day(date: Date) -> f64 {
    let month = (i64::from(date.year()) - 1970) * 12 + i64::from(date.month()) - 1;
    number(first_day(month) + i64::from(date.day()) - 1)
}

/// The first day of a month.
pub(crate) const fn first_day(month: i64) -> i64 {
    // Months from March of the year 0.
    let month = month + 1970 * 12 - 2;
    let (year, month) = (month.div_euclid(12), month.rem_euclid(12));
    let days = (153 * month + 2) / 5;
    year * 365 + year.div_euclid(4) - year.div_euclid(100) + year.div_euclid(400) + days - EPOCH
}

/// The month that `day` is in.
pub(crate) const fn month(day: i64) -> i64 {
    let day = day + EPOCH;
    let (era, day) = (day.div_euclid(ERA), day.rem_euclid(ERA));
    let year = (day - day / 1460 + day / 36_524 - day / 146_096) / 365;
    let day = day - (365 * year + year / 4 - year / 100);
    let month = (5 * day + 2) / 153;
    (era * 400 + year) * 12 + month + 2 - 1970 * 12
}

/// A count of days as a place on the chart: far below 2^53, so exact.
pub(crate) const fn number(day: i64) -> f64 {
    day as f64
}

#[cfg(test)]
mod tests {
    use oxispan::Date;

    use super::{day, first_day, month};

    #[test]
    fn known_days() {
        for ((year, month, of_month), expected) in [
            ((1970, 1, 1), 0.0),
            ((1969, 12, 31), -1.0),
            ((2000, 2, 29), 11_016.0),
            ((2000, 3, 1), 11_017.0),
            ((2026, 12, 22), 20_809.0),
        ] {
            let date = Date::new(year, month, of_month).unwrap();
            assert!((day(date) - expected).abs() < f64::EPSILON, "{date:?}");
        }
    }

    #[test]
    fn months_follow_each_other_without_gaps() {
        for index in -30_000..30_000 {
            let (first, next) = (first_day(index), first_day(index + 1));
            assert!((28..=31).contains(&(next - first)), "month {index}");
            assert_eq!((month(first), month(next - 1)), (index, index));
        }
    }
}
