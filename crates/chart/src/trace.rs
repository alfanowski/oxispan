//! The line itself, with no more points than a screen can show.

use crate::window::{below, place};

/// Numbers in a point: across and up.
const PAIR: usize = 2;
/// Points that a column of pixels needs, whatever goes through it: where the
/// line enters, its lowest, its highest, and where it leaves.
const COLUMN: usize = 4;

/// Writes the line between `low` and `high`, and gives back how many points it
/// has. It takes one pass over the visible points.
pub(crate) const fn trace(
    xs: &[f64],
    ys: &[f64],
    low: f64,
    high: f64,
    bottom: f64,
    top: f64,
    points: &mut [f64],
) -> u32 {
    if xs.is_empty() || xs.len() != ys.len() || !(low < high && bottom < top) {
        return 0;
    }
    let mut line = Line {
        xs,
        ys,
        across: [low, high],
        up: [bottom, top],
        points,
        written: 0,
    };
    // One point more on each side, for the line to come from and go to.
    let first = below(xs, low).saturating_sub(1);
    let mut last = below(xs, high);
    if last == xs.len() {
        last -= 1;
    }

    let room = line.points.len() / PAIR;
    if last - first < room {
        let mut index = first;
        while index <= last {
            line.write(index);
            index += 1;
        }
    } else if room >= 2 + COLUMN {
        line.write(first);
        line.thin(first + 1, last, (room - 2) / COLUMN);
        line.write(last);
    }
    line.written as u32
}

struct Line<'a> {
    xs: &'a [f64],
    ys: &'a [f64],
    across: [f64; 2],
    up: [f64; 2],
    points: &'a mut [f64],
    written: usize,
}

impl Line<'_> {
    const fn across(&self, index: usize) -> f64 {
        place(self.xs[index], self.across[0], self.across[1])
    }

    const fn write(&mut self, index: usize) {
        let at = self.written * PAIR;
        self.points[at] = self.across(index);
        self.points[at + 1] = place(self.ys[index], self.up[0], self.up[1]);
        self.written += 1;
    }

    /// Which column the point is in.
    const fn column(&self, index: usize, columns: usize) -> usize {
        let column = (self.across(index) * columns as f64) as usize;
        if column < columns {
            column
        } else {
            columns - 1
        }
    }

    /// Writes at most [`COLUMN`] points for each column between two indexes.
    const fn thin(&mut self, start: usize, end: usize, columns: usize) {
        let mut index = start;
        while index < end {
            let column = self.column(index, columns);
            let (enters, mut lowest, mut highest) = (index, index, index);
            index += 1;
            while index < end && self.column(index, columns) == column {
                if self.ys[index] < self.ys[lowest] {
                    lowest = index;
                }
                if self.ys[index] > self.ys[highest] {
                    highest = index;
                }
                index += 1;
            }
            let (sooner, later) = if lowest < highest {
                (lowest, highest)
            } else {
                (highest, lowest)
            };
            let leaves = index - 1;
            self.write(enters);
            if sooner > enters {
                self.write(sooner);
            }
            if later > sooner {
                self.write(later);
            }
            if leaves > later {
                self.write(leaves);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::trace;

    fn line(xs: &[f64], ys: &[f64], [low, high]: [f64; 2], room: usize) -> Vec<(f64, f64)> {
        let mut points = vec![f64::NAN; room];
        let count = trace(xs, ys, low, high, 0.0, 1.0, &mut points) as usize;
        points
            .as_chunks()
            .0
            .iter()
            .take(count)
            .map(|&[x, y]| (x, y))
            .collect()
    }

    /// A long noisy series that repeats exactly.
    fn noise(count: u32) -> (Vec<f64>, Vec<f64>) {
        let mut state = 1_u32;
        (0..count)
            .map(|x| {
                state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                (f64::from(x), f64::from(state) / f64::from(u32::MAX))
            })
            .unzip()
    }

    #[test]
    fn a_short_line_is_drawn_whole() {
        let line = line(&[0.0, 1.0, 2.0], &[0.0, 1.0, 0.5], [0.0, 2.0], 100);
        assert_eq!(line, [(0.0, 0.0), (0.5, 1.0), (1.0, 0.5)]);
    }

    #[test]
    fn the_line_comes_from_outside_and_goes_outside() {
        let xs = [0.0, 1.0, 2.0, 3.0, 4.0, 5.0];
        let line = line(&xs, &[0.5; 6], [1.5, 3.5], 100);
        let across: Vec<_> = line.iter().map(|(x, _)| *x).collect();
        assert_eq!(across, [-0.25, 0.25, 0.75, 1.25]);
    }

    #[test]
    fn a_long_line_fits_and_keeps_its_extremes() {
        let (xs, mut ys) = noise(50_000);
        (ys[12_345], ys[34_567]) = (-3.0, 4.0);
        let columns = 300;
        let line = line(&xs, &ys, [0.0, 49_999.0], columns * 8 + 4);
        assert!(line.len() <= columns * 4 + 2);
        assert!(line.is_sorted_by(|a, b| a.0 < b.0), "it goes forward");
        for extreme in [-3.0, 4.0] {
            assert!(line.iter().any(|(_, y)| (y - extreme).abs() < 1e-12));
        }
        assert_eq!(line.first(), Some(&(0.0, ys[0])));
        assert_eq!(line.last(), Some(&(1.0, ys[49_999])));
    }

    #[test]
    fn every_column_keeps_its_own_extremes() {
        let (xs, ys) = noise(10_000);
        let columns = 100_usize;
        let line = line(&xs, &ys, [0.0, 9_999.0], columns * 8 + 4);
        let column = |x: f64| ((x * 100.0) as usize).min(columns - 1);
        for wanted in 0..columns {
            let extremes = |points: &mut dyn Iterator<Item = (f64, f64)>| {
                points
                    .filter(|(x, _)| column(*x) == wanted)
                    .fold((f64::MAX, f64::MIN), |(low, high), (_, y)| {
                        (low.min(y), high.max(y))
                    })
            };
            let mut all = xs.iter().zip(&ys).map(|(x, y)| (x / 9_999.0, *y));
            assert_eq!(
                extremes(&mut line.iter().copied()),
                extremes(&mut all),
                "column {wanted}"
            );
        }
    }

    #[test]
    fn nothing_is_written_when_there_is_nothing_to_draw() {
        let xs = [0.0, 1.0];
        assert_eq!(line(&[], &[], [0.0, 1.0], 8), []);
        assert_eq!(line(&xs, &[0.0], [0.0, 1.0], 8), []);
        assert_eq!(line(&xs, &xs, [1.0, 1.0], 8), []);
        assert_eq!(line(&xs, &xs, [0.0, f64::NAN], 8), []);
        assert_eq!(line(&xs, &xs, [0.0, 1.0], 2), []);
    }

    #[test]
    fn a_window_between_two_points_shows_the_line_that_crosses_it() {
        let line = line(&[0.0, 10.0], &[0.0, 1.0], [4.0, 6.0], 8);
        assert_eq!(line, [(-2.0, 0.0), (3.0, 1.0)]);
    }
}
