use oxispan::Date;

use super::Chart;
use super::calendar::day;
use super::ticks::around;

/// Values in order, and what they mean.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    points: Vec<(f64, f64)>,
    days: bool,
    unit: Option<String>,
    across: Option<String>,
    from_zero: bool,
}

impl Line {
    /// A line over numbers, through each `(x, y)`.
    ///
    /// The points may come in any order. The last one said for an `x` is the
    /// one that counts.
    ///
    /// # Panics
    ///
    /// When a number is not finite: a value that is not known is a point to
    /// leave out.
    pub fn new(points: impl IntoIterator<Item = (f64, f64)>) -> Self {
        // Adding zero makes -0 the same place as 0.
        let mut points: Vec<_> = points.into_iter().map(|(x, y)| (x + 0.0, y)).collect();
        assert!(
            points.iter().all(|(x, y)| x.is_finite() && y.is_finite()),
            "a line goes through finite numbers"
        );
        // Backwards and stable, so that among equals the last said comes first.
        points.reverse();
        points.sort_by(|(a, _), (b, _)| a.total_cmp(b));
        points.dedup_by(|(next, _), (kept, _)| next.total_cmp(kept).is_eq());
        Self {
            points,
            days: false,
            unit: None,
            across: None,
            from_zero: false,
        }
    }

    /// A line over days, with a value for some of them.
    ///
    /// # Panics
    ///
    /// As [`new`](Self::new).
    pub fn by_day(points: impl IntoIterator<Item = (Date, f64)>) -> Self {
        Self {
            days: true,
            ..Self::new(points.into_iter().map(|(date, y)| (day(date), y)))
        }
    }

    /// What the values count or measure, in the user's language: "words".
    #[must_use]
    pub fn of(mut self, unit: impl Into<String>) -> Self {
        self.unit = Some(unit.into());
        self
    }

    /// What the values are over, in the user's language: "Page". Only a
    /// screen reader says it, because it is what the axis cannot show.
    #[must_use]
    pub fn over(mut self, across: impl Into<String>) -> Self {
        self.across = Some(across.into());
        self
    }

    /// The values are amounts, so their distance from nothing matters: twice
    /// the value is twice as high.
    #[must_use]
    pub fn from_zero(mut self) -> Self {
        self.from_zero = true;
        self
    }

    pub(crate) fn chart(self) -> Chart {
        let zero = self.from_zero.then_some(0.0);
        let (mut low, mut high) = (f64::INFINITY, f64::NEG_INFINITY);
        for y in self.points.iter().map(|(_, y)| *y).chain(zero) {
            (low, high) = (low.min(y), high.max(y));
        }
        let room = around(low, high);
        let (xs, ys) = self.points.into_iter().unzip();
        Chart {
            xs,
            ys,
            days: self.days,
            unit: self.unit,
            across: self.across,
            bottom: room.low,
            top: room.high,
        }
    }
}

#[cfg(test)]
mod tests {
    use oxispan::Date;

    use super::Line;

    #[test]
    fn points_are_put_in_order_and_the_last_word_counts() {
        let chart = Line::new([(2.0, 1.0), (0.0, 5.0), (2.0, 3.0), (-0.0, 4.0)]).chart();
        assert_eq!((chart.xs, chart.ys), (vec![0.0, 2.0], vec![4.0, 3.0]));
    }

    #[test]
    fn days_are_counted_from_1970() {
        let date = |day| Date::new(1970, 1, day).unwrap();
        let chart = Line::by_day([(date(3), 1.0), (date(1), 1.0)]).chart();
        assert_eq!((chart.xs, chart.days), (vec![0.0, 2.0], true));
    }

    #[test]
    fn there_is_room_for_every_value_and_for_zero_when_it_matters() {
        let line = Line::new([(0.0, 103.0), (1.0, 118.0)]);
        let chart = line.clone().chart();
        assert_eq!((chart.bottom, chart.top), (102.0, 118.0));
        let chart = line.from_zero().chart();
        assert_eq!((chart.bottom, chart.top), (0.0, 120.0));
        let chart = Line::new([(0.0, -7.0)]).from_zero().chart();
        assert_eq!((chart.bottom, chart.top), (-7.0, 0.0));
    }

    #[test]
    fn no_points_still_make_a_chart() {
        let chart = Line::new([]).chart();
        assert_eq!((chart.bottom, chart.top), (0.0, 1.0));
    }

    #[test]
    #[should_panic(expected = "finite numbers")]
    fn an_unknown_value_is_not_a_point() {
        let _ = Line::new([(0.0, f64::NAN)]);
    }
}
