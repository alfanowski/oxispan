//! The part of the data on the screen, and what is where in it.

use super::Span;

/// How many of the sorted `xs` are below `x`, in logarithmic time.
pub(crate) const fn below(xs: &[f64], x: f64) -> usize {
    let (mut low, mut high) = (0, xs.len());
    while low < high {
        let middle = low.midpoint(high);
        if xs[middle] < x {
            low = middle + 1;
        } else {
            high = middle;
        }
    }
    low
}

/// All of the sorted `xs`.
pub(crate) const fn whole(xs: &[f64]) -> Span {
    let (low, high) = match xs {
        [] => (0.0, 1.0),
        [first, .., last] => (*first, *last),
        // One point stands in the middle.
        [only] => (*only - 0.5, *only + 0.5),
    };
    Span { low, high }
}

/// What `low` to `high` becomes under two fingers.
pub(crate) const fn visible(
    xs: &[f64],
    low: f64,
    high: f64,
    at: f64,
    shift: f64,
    zoom: f64,
) -> Span {
    let all = whole(xs);
    let widest = all.high - all.low;
    if !(low < high && zoom > 0.0 && at.is_finite() && shift.is_finite()) {
        return all;
    }
    let closest = if xs.len() > 2 {
        widest / (xs.len() - 1) as f64
    } else {
        widest
    };
    let width = ((high - low) / zoom).max(closest).min(widest);
    // What was under the fingers stays under them.
    let under = low + at * (high - low);
    let start = under - (at + shift) * width;
    let low = start.min(all.high - width).max(all.low);
    Span {
        low,
        high: low + width,
    }
}

/// Where `value` is between `low` and `high`, from 0 to 1.
pub(crate) const fn place(value: f64, low: f64, high: f64) -> f64 {
    (value - low) / (high - low)
}

/// What is at `place`, from 0 to 1, between `low` and `high`.
pub(crate) const fn value(place: f64, low: f64, high: f64) -> f64 {
    low + place * (high - low)
}

/// Which of the sorted `xs` is closest to `x`; the first of two as close.
pub(crate) const fn nearest(xs: &[f64], x: f64) -> u32 {
    let after = below(xs, x);
    let nearest = if after == 0 {
        0
    } else if after == xs.len() || x - xs[after - 1] <= xs[after] - x {
        after - 1
    } else {
        after
    };
    nearest as u32
}

#[cfg(test)]
mod tests {
    use super::{below, nearest, place, value, visible, whole};

    const XS: [f64; 5] = [0.0, 1.0, 4.0, 9.0, 16.0];

    #[test]
    fn counting_those_below_agrees_with_looking_at_each() {
        for x in [-1.0, 0.0, 0.5, 1.0, 8.9, 9.0, 16.0, 17.0] {
            let expected = XS.iter().filter(|known| **known < x).count();
            assert_eq!(below(&XS, x), expected, "{x}");
        }
    }

    #[test]
    fn the_nearest_point_is_found_from_anywhere() {
        for (x, expected) in [
            (f64::NEG_INFINITY, 0),
            (0.4, 0),
            (0.5, 0),
            (0.6, 1),
            (9.0, 3),
            (12.6, 4),
            (f64::INFINITY, 4),
        ] {
            assert_eq!(nearest(&XS, x), expected, "{x}");
        }
        assert_eq!(nearest(&[], 1.0), 0);
        assert_eq!(nearest(&[3.0], 1.0), 0);
    }

    #[test]
    fn a_place_and_its_value_undo_each_other() {
        let at = place(4.0, 2.0, 10.0);
        assert!((at - 0.25).abs() < 1e-12);
        assert!((value(at, 2.0, 10.0) - 4.0).abs() < 1e-12);
    }

    #[test]
    fn everything_is_visible_at_first_even_when_it_is_little() {
        for (xs, expected) in [
            (&XS[..], (0.0, 16.0)),
            (&[], (0.0, 1.0)),
            (&[3.0], (2.5, 3.5)),
        ] {
            let all = whole(xs);
            assert_eq!((all.low, all.high), expected);
        }
    }

    #[test]
    fn what_is_under_the_fingers_stays_there() {
        let shown = visible(&XS, 0.0, 16.0, 0.25, 0.0, 2.0);
        assert_eq!((shown.low, shown.high), (2.0, 10.0));
        let moved = visible(&XS, 2.0, 10.0, 0.25, 0.125, 1.0);
        assert_eq!((moved.low, moved.high), (1.0, 9.0));
    }

    #[test]
    fn the_window_never_leaves_the_data() {
        for (shift, expected) in [(9.0, (0.0, 8.0)), (-9.0, (8.0, 16.0))] {
            let shown = visible(&XS, 2.0, 10.0, 0.5, shift, 1.0);
            assert_eq!((shown.low, shown.high), expected);
        }
        let shown = visible(&XS, 2.0, 10.0, 0.5, 0.0, 0.01);
        assert_eq!((shown.low, shown.high), (0.0, 16.0));
        let shown = visible(&XS, 2.0, 10.0, 0.5, 0.0, 1e9);
        assert_eq!((shown.low, shown.high), (4.0, 8.0));
    }

    #[test]
    fn a_gesture_that_makes_no_sense_shows_everything() {
        for (low, at, shift, zoom) in [
            (10.0, 0.5, 0.0, 1.0),
            (f64::NAN, 0.5, 0.0, 1.0),
            (2.0, f64::NAN, 0.0, 1.0),
            (2.0, 0.5, f64::INFINITY, 1.0),
            (2.0, 0.5, 0.0, 0.0),
            (2.0, 0.5, 0.0, f64::NAN),
        ] {
            assert_eq!(visible(&XS, low, 10.0, at, shift, zoom), whole(&XS));
        }
    }
}
