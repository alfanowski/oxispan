//! Round numbers and round dates.

use super::Span;
use super::calendar::{first_day, month, number};

/// The digits a round step can have, besides zeros.
const DIGITS: [f64; 3] = [1.0, 2.0, 5.0];
/// How many steps a chart has from bottom to top, at most.
const STEPS: f64 = 10.0;

/// A distance between round numbers: a digit and a power of ten.
///
/// They are kept apart because 3 × 0.1 is not 0.3, while 3 ÷ 10 is.
#[derive(Clone, Copy)]
struct Step {
    digit: usize,
    exponent: i32,
}

impl Step {
    /// The largest power of ten that is not above `distance`, which is finite
    /// and above 0.
    const fn below(distance: f64) -> Self {
        let (mut exponent, mut power) = (0, 1.0);
        while power * 10.0 <= distance {
            power *= 10.0;
            exponent += 1;
        }
        while power > distance {
            power /= 10.0;
            exponent -= 1;
        }
        Self { digit: 0, exponent }
    }

    const fn next(self) -> Self {
        if self.digit + 1 < DIGITS.len() {
            Self {
                digit: self.digit + 1,
                ..self
            }
        } else {
            Self {
                digit: 0,
                exponent: self.exponent + 1,
            }
        }
    }

    /// `count` steps from zero.
    const fn times(self, count: f64) -> f64 {
        // Adding zero turns -0 into 0, which nobody has to read as "-0".
        let count = count * DIGITS[self.digit] + 0.0;
        if self.exponent < 0 {
            count / power(-self.exponent)
        } else {
            count * power(self.exponent)
        }
    }

    /// How many steps there are from zero to `value`.
    const fn count(self, value: f64) -> f64 {
        if self.exponent < 0 {
            value * power(-self.exponent) / DIGITS[self.digit]
        } else {
            value / power(self.exponent) / DIGITS[self.digit]
        }
    }

    /// The first and the last step that are from `low` to `high`.
    const fn within(self, low: f64, high: f64) -> (f64, f64) {
        (self.count(low).ceil(), self.count(high).floor())
    }
}

/// Ten to the `exponent`: exact up to 22, the largest a double can hold.
const fn power(exponent: i32) -> f64 {
    let (mut power, mut left) = (1.0, exponent);
    while left > 0 {
        power *= 10.0;
        left -= 1;
    }
    power
}

/// The round numbers from `low` to `high`.
pub(crate) const fn ticks(low: f64, high: f64, ticks: &mut [f64]) -> u32 {
    let distance = high - low;
    if !(distance > 0.0 && distance.is_finite()) || ticks.is_empty() {
        return 0;
    }
    let most = ticks.len() as f64;
    let mut step = Step::below(distance / most);
    let (mut first, mut last) = step.within(low, high);
    while last - first >= most {
        step = step.next();
        (first, last) = step.within(low, high);
    }
    let mut count = 0;
    while first + count as f64 <= last && count < ticks.len() {
        ticks[count] = step.times(first + count as f64);
        count += 1;
    }
    count as u32
}

/// The round span that holds `low` to `high`, or 0 to 1 when they are nothing.
pub(crate) const fn around(low: f64, high: f64) -> Span {
    if low > high || (low == 0.0 && high == 0.0) {
        return Span {
            low: 0.0,
            high: 1.0,
        };
    }
    let distance = high - low;
    if distance <= 0.0 {
        // One value has no distance to be round about: its own size gives one.
        // Half of the smallest is nothing, which would be no distance again.
        let room = (low.abs() / 2.0).max(f64::MIN_POSITIVE);
        return around((low - room).max(f64::MIN), (high + room).min(f64::MAX));
    }
    if distance.is_infinite() {
        return Span { low, high };
    }
    let mut step = Step::below(distance / STEPS);
    while step.times(STEPS) < distance {
        step = step.next();
    }
    Span {
        low: step.times(step.count(low).floor()).max(f64::MIN),
        high: step.times(step.count(high).ceil()).min(f64::MAX),
    }
}

/// A distance between dates, counted from a day or a month that starts one.
struct Every {
    count: i64,
    months: bool,
    from: i64,
}

const fn days(count: i64, from: i64) -> Every {
    Every {
        count,
        months: false,
        from,
    }
}

/// Months are counted from the year 0, so that ten years start at 2020.
const fn months(count: i64) -> Every {
    Every {
        count,
        months: true,
        from: -1970 * 12,
    }
}

/// Every distance worth a tick. Weeks start on Monday, as 5 January 1970 did.
/// The last one is longer than all the years a date can have.
const EVERY: [Every; 22] = [
    days(1, 0),
    days(2, 0),
    days(7, 4),
    days(14, 4),
    months(1),
    months(2),
    months(3),
    months(6),
    months(12),
    months(2 * 12),
    months(5 * 12),
    months(10 * 12),
    months(20 * 12),
    months(50 * 12),
    months(100 * 12),
    months(200 * 12),
    months(500 * 12),
    months(1_000 * 12),
    months(2_000 * 12),
    months(5_000 * 12),
    months(10_000 * 12),
    months(100_000 * 12),
];

/// Further than any date, and near enough to count days and months safely.
const FAR: f64 = 100_000.0 * 366.0;

/// The round dates from `low` to `high`.
pub(crate) const fn dates(low: f64, high: f64, ticks: &mut [f64]) -> u32 {
    if low.is_nan() || high.is_nan() || low > high {
        return 0;
    }
    let first = low.clamp(-FAR, FAR).ceil() as i64;
    let last = high.clamp(-FAR, FAR).floor() as i64;
    let first_month = month(first - 1) + 1;
    let last_month = month(last);

    let mut index = 0;
    while index < EVERY.len() {
        let Every {
            count,
            months,
            from,
        } = EVERY[index];
        let (first, last) = if months {
            (first_month, last_month)
        } else {
            (first, last)
        };
        let mut step = -(from - first).div_euclid(count);
        let end = (last - from).div_euclid(count);
        if end - step < ticks.len() as i64 {
            let mut written = 0;
            while step <= end {
                let at = from + step * count;
                ticks[written] = number(if months { first_day(at) } else { at });
                written += 1;
                step += 1;
            }
            return written as u32;
        }
        index += 1;
    }
    0
}

#[cfg(test)]
mod tests {
    use oxispan::Date;

    use super::super::calendar::day;
    use super::{around, dates, ticks};

    fn round(low: f64, high: f64, most: usize) -> Vec<f64> {
        let mut buffer = vec![f64::NAN; most];
        let count = ticks(low, high, &mut buffer);
        buffer.truncate(count as usize);
        buffer
    }

    fn round_dates(low: (u16, u8, u8), high: (u16, u8, u8), most: usize) -> Vec<f64> {
        let mut buffer = vec![f64::NAN; most];
        let count = dates(date(low), date(high), &mut buffer);
        buffer.truncate(count as usize);
        buffer
    }

    fn date((year, month, of_month): (u16, u8, u8)) -> f64 {
        day(Date::new(year, month, of_month).unwrap())
    }

    #[test]
    fn ticks_are_the_numbers_a_person_would_write() {
        assert_eq!(round(0.0, 1.0, 6), [0.0, 0.2, 0.4, 0.6, 0.8, 1.0]);
        assert_eq!(round(0.0, 0.3, 4), [0.0, 0.1, 0.2, 0.3]);
        assert_eq!(round(-7.0, 12.0, 5), [-5.0, 0.0, 5.0, 10.0]);
        assert_eq!(round(1e6, 1.2e6, 3), [1e6, 1.1e6, 1.2e6]);
        assert_eq!(round(1.0, 9.0, 1), [5.0]);
    }

    #[test]
    fn a_single_day_is_marked_and_a_span_that_goes_back_is_not() {
        let day = (2026, 12, 28);
        assert_eq!(round_dates(day, day, 4), [date(day)]);
        assert_eq!(round_dates(day, (2026, 12, 1), 4), []);
        let mut ticks = [0.0; 4];
        assert_eq!(dates(f64::NAN, date(day), &mut ticks), 0);
        assert_eq!(dates(date(day), f64::NAN, &mut ticks), 0);
    }

    #[test]
    fn long_spans_are_marked_at_round_years() {
        for years in [
            1, 2, 5, 10, 20, 50, 100, 200, 500, 1_000, 2_000, 5_000, 10_000,
        ] {
            let marks = [1, 2, 3, 4].map(|count| (count * years, 1, 1));
            assert_eq!(
                round_dates(marks[0], marks[3], 4),
                marks.map(date),
                "every {years} years"
            );
        }
    }

    #[test]
    fn zero_has_no_sign() {
        assert!(round(-0.4, 1.0, 3)[0].is_sign_positive());
    }

    #[test]
    fn ticks_fit_and_stay_inside_at_every_scale() {
        for exponent in -30..30 {
            for (low, high) in [(0.0, 1.0), (-3.7, 9.1), (0.99, 1.01), (-8.0, -7.0)] {
                let scale = 10_f64.powi(exponent);
                let (low, high) = (low * scale, high * scale);
                for most in 1..12 {
                    let ticks = round(low, high, most);
                    assert!(ticks.len() <= most);
                    assert!(ticks.is_sorted_by(|a, b| a < b), "{ticks:?}");
                    assert!(most < 3 || !ticks.is_empty(), "{low} to {high} in {most}");
                    let slack = (high - low) * 1e-9;
                    assert!(
                        ticks
                            .iter()
                            .all(|tick| (low - slack..=high + slack).contains(tick)),
                        "{ticks:?} from {low} to {high}"
                    );
                }
            }
        }
    }

    #[test]
    fn a_span_that_is_not_one_has_no_ticks() {
        for (low, high) in [
            (1.0, 1.0),
            (2.0, 1.0),
            (f64::NAN, 1.0),
            (0.0, f64::INFINITY),
            (f64::MIN, f64::MAX),
        ] {
            assert_eq!(round(low, high, 5), []);
        }
        assert_eq!(round(0.0, 1.0, 0), []);
    }

    #[test]
    fn the_room_around_the_values_is_round() {
        for ((low, high), expected) in [
            ((103.0, 118.0), (102.0, 118.0)),
            ((0.0, 118.0), (0.0, 120.0)),
            ((0.013, 0.094), (0.01, 0.1)),
            ((0.0, 0.0), (0.0, 1.0)),
            ((4.0, 4.0), (2.0, 6.0)),
            ((-4.0, -4.0), (-6.0, -2.0)),
            ((f64::INFINITY, f64::NEG_INFINITY), (0.0, 1.0)),
            ((f64::MIN, f64::MAX), (f64::MIN, f64::MAX)),
        ] {
            let room = around(low, high);
            assert_eq!((room.low, room.high), expected, "{low} to {high}");
        }
        assert!(around(f64::MAX, f64::MAX).high.is_finite());
        let least = f64::from_bits(1);
        assert!(around(least, least).low < around(least, least).high);
    }

    #[test]
    fn dates_are_the_ones_a_person_would_circle() {
        let days = round_dates((2026, 12, 20), (2026, 12, 23), 4);
        assert_eq!(days, [20, 21, 22, 23].map(|of| date((2026, 12, of))));

        let mondays = round_dates((2026, 12, 1), (2026, 12, 31), 5);
        assert_eq!(mondays, [7, 14, 21, 28].map(|of| date((2026, 12, of))));

        let months = round_dates((2026, 1, 15), (2026, 6, 15), 5);
        assert_eq!(months, [2, 3, 4, 5, 6].map(|month| date((2026, month, 1))));

        let years = round_dates((1987, 5, 1), (2026, 5, 1), 4);
        assert_eq!(
            years,
            [1990, 2000, 2010, 2020].map(|year| date((year, 1, 1)))
        );
    }

    #[test]
    fn dates_fit_whatever_the_span() {
        for most in 1..9 {
            for last in 1..2_000 {
                let mut buffer = vec![0.0; most];
                dates(0.5, f64::from(last * last), &mut buffer);
            }
            assert!(round_dates((1, 1, 1), (65_535, 12, 31), most).len() <= most);
        }
        let mut buffer = [0.0; 4];
        assert_eq!(dates(f64::NAN, 1.0, &mut buffer), 0);
        assert_eq!(dates(2.0, 1.0, &mut buffer), 0);
        dates(f64::NEG_INFINITY, f64::INFINITY, &mut buffer);
    }

    #[test]
    fn part_of_a_day_has_no_date() {
        let mut buffer = [0.0; 4];
        assert_eq!(dates(0.2, 0.8, &mut buffer), 0);
    }
}
