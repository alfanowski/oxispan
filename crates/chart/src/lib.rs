//! A line chart: the first custom component, made as anyone would make one.
//!
//! Rust knows where things go: domains, ticks, the visible window, the points
//! worth drawing, the one under a finger. Swift and Kotlin draw, speak and
//! follow the finger.
//!
//! A page says what the line means, never how it looks:
//!
//! ```
//! use ferrux::{Date, Signal, page, section};
//! use ferrux_chart::{Line, chart};
//!
//! let written = Signal::new(vec![(Date::new(2026, 3, 1).unwrap(), 320.0)]);
//! let words = move || Line::by_day(written.get()).of("words").from_zero();
//! let page = page("Writing").content(section().item(chart("Words a day", words)));
//! ```

#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss,
    reason = "counts of points in memory and of pixels, far below 2^53; a float stops at the edge of an integer by itself"
)]

mod calendar;
mod line;
mod ticks;
mod trace;
mod window;

use ferrux::{Custom, Dynamic, custom};

pub use line::Line;
use ticks::{dates, ticks};
use trace::trace;
use window::{nearest, place, value, visible, whole};

ferrux_ffi::component! {
    /// A line through values, over numbers or over days.
    pub struct Chart {
        /// Where the values are, from the lowest. Days count from 1 January 1970.
        pub xs: Vec<f64>,
        /// The values, one for each of `xs`.
        pub ys: Vec<f64>,
        /// Whether `xs` are days.
        pub days: bool,
        /// What is being counted or measured, as in "320 words".
        pub unit: Option<String>,
        /// What the values are over, as in "Page": read aloud, never drawn.
        pub across: Option<String>,
        /// The lowest value there is room for.
        pub bottom: f64,
        /// The highest value there is room for.
        pub top: f64,
    }

    drawn {
        ios: "../../../platforms/ios/Sources/FerruxChart/ChartView.swift",
        android: "../../../platforms/android/chart/src/main/kotlin/dev/ferrux/custom/ChartView.kt",
    }

    /// Each value with its unit, and where it is: the number or the day.
    spoken: values,

    /// What the user did.
    pub enum ChartEvent {
        /// The finger that was reading the values let go.
        Read {
            /// The last point it was on.
            point: u32,
        },
    }

    places {
        /// The part of the chart between two places.
        pub struct Span {
            /// Where it starts.
            low: f64,
            /// Where it ends.
            high: f64,
        }
    }

    geometry {
        /// The span that shows all of `xs`. It is never empty, even when they are.
        fn whole(xs: &[f64]) -> Span;
        /// The span to show after a gesture, starting from `low` to `high`.
        ///
        /// The fingers are at `at`, from 0 to 1 across. They have moved by `shift`, in widths
        /// of the chart, and spread by `zoom`, where 2 shows half as much. It never leaves the
        /// data, nor shows less than the average distance between two points.
        fn visible(xs: &[f64], low: f64, high: f64, at: f64, shift: f64, zoom: f64) -> Span;
        /// Where `value` is between `low` and `high`, from 0 to 1.
        fn place(value: f64, low: f64, high: f64) -> f64;
        /// What is at `place`, from 0 to 1, between `low` and `high`.
        fn value(place: f64, low: f64, high: f64) -> f64;
        /// Writes the round numbers from `low` to `high`, as many as fit in `round`, and gives
        /// back how many they are.
        fn ticks(low: f64, high: f64, round: &mut [f64]) -> u32;
        /// As `ticks`, for days: whole days, Mondays, or the first of a month or of a year.
        fn dates(low: f64, high: f64, round: &mut [f64]) -> u32;
        /// Writes the line between `low` and `high` and gives back how many points it has.
        ///
        /// Each point is two numbers, across and up, both from 0 to 1. `points` has room for
        /// eight numbers for each pixel across, and four more: when the data has more points
        /// than that, the line keeps what a pixel can show, highest and lowest included.
        fn trace(xs: &[f64], ys: &[f64], low: f64, high: f64, bottom: f64, top: f64, points: &mut [f64]) -> u32;
        /// Which of `xs` is closest to `x`; 0 when there are none.
        fn nearest(xs: &[f64], x: f64) -> u32;
    }
}

/// A chart called `title` that shows `line`.
///
/// ```
/// use ferrux::Signal;
/// use ferrux_chart::{Line, chart};
///
/// let halves = Signal::new(Line::new((0..5).map(|x| (f64::from(x), f64::from(x) / 2.0))));
/// chart("Halves", halves);
/// ```
pub fn chart(title: impl Into<Dynamic<String>>, line: impl Into<Dynamic<Line>>) -> Custom<Chart> {
    let line = line.into();
    custom(title, move || line.get().chart())
}
