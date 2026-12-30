//! The seats of a theatre: what they are, and where they go.

#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "a finger is inside the plan before it becomes a row and a column"
)]

oxispan::record! {
    /// One place to sit.
    #[derive(Debug)]
    pub struct Seat {
        /// What is written on it, as in "B4".
        pub name: String,
        /// Whether somebody has it.
        pub taken: bool,
    }
}

oxispan_ffi::component! {
    /// A theatre seen from above, to choose a seat.
    pub struct SeatingPlan {
        /// The seats, row by row, from the stage.
        pub seats: Vec<Seat>,
        /// How many seats a row has.
        pub columns: u32,
        /// The seat that the user has chosen.
        pub chosen: Option<u32>,
    }

    drawn {
        ios: "../ios/App/SeatingPlanView.swift",
        android: "../android/src/main/kotlin/dev/oxispan/theatre/SeatingPlanView.kt",
    }

    /// Each seat: its name, and whether it is free. A free one can be chosen.
    spoken: parts,

    /// What the user did.
    pub enum SeatingPlanEvent {
        /// A free seat was touched.
        Chosen {
            /// Which one.
            seat: u32,
        },
    }

    places {
        /// A square with a seat in it. The unit is the width of the plan.
        pub struct Place {
            /// From the left.
            left: f64,
            /// From the stage.
            top: f64,
            /// Of the square.
            side: f64,
        }
    }

    geometry {
        /// How high a plan of `seats` seats is, when it is 1 wide.
        fn height(seats: u32, columns: u32) -> f64;
        /// Where `seat` is.
        fn place(seat: u32, columns: u32) -> Place;
        /// The seat under a finger, or `seats` when there is none there.
        fn touched(left: f64, top: f64, seats: u32, columns: u32) -> u32;
    }
}

/// How much of its square a seat fills.
const FILLED: f64 = 0.8;

/// The squares in a row: one for each seat, and an aisle in the middle.
const fn squares(columns: u32) -> f64 {
    columns as f64 + 1.0
}

const fn height(seats: u32, columns: u32) -> f64 {
    if columns == 0 {
        return 0.0;
    }
    seats.div_ceil(columns) as f64 / squares(columns)
}

const fn place(seat: u32, columns: u32) -> Place {
    if columns == 0 {
        return Place {
            left: 0.0,
            top: 0.0,
            side: 0.0,
        };
    }
    let (row, column) = (seat / columns, seat % columns);
    let square = 1.0 / squares(columns);
    let aisle = if column < columns.div_ceil(2) {
        0.0
    } else {
        1.0
    };
    let around = (1.0 - FILLED) / 2.0;
    Place {
        left: (column as f64 + aisle + around) * square,
        top: (row as f64 + around) * square,
        side: FILLED * square,
    }
}

const fn touched(left: f64, top: f64, seats: u32, columns: u32) -> u32 {
    let inside = left >= 0.0 && left < 1.0 && top >= 0.0 && top < height(seats, columns);
    if !inside {
        return seats;
    }
    let row = (top * squares(columns)) as u32;
    let square = (left * squares(columns)) as u32;
    let aisle = columns.div_ceil(2);
    if square == aisle {
        return seats;
    }
    let column = if square < aisle { square } else { square - 1 };
    let seat = row * columns + column;
    if seat < seats { seat } else { seats }
}

#[cfg(test)]
mod tests {
    use super::{height, place, touched};

    #[test]
    fn a_finger_on_a_seat_finds_that_seat() {
        for columns in 1..12 {
            for seat in 0..50 {
                let place = place(seat, columns);
                let middle = place.side / 2.0;
                let (left, top) = (place.left + middle, place.top + middle);
                assert_eq!(touched(left, top, 50, columns), seat, "{columns} columns");
            }
        }
    }

    #[test]
    fn a_finger_elsewhere_finds_none() {
        let aisle = 4.5 / 9.0;
        for (left, top) in [(aisle, 0.1), (-0.1, 0.1), (0.1, 5.0), (f64::NAN, 0.1)] {
            assert_eq!(touched(left, top, 40, 8), 40, "{left}, {top}");
        }
        assert_eq!(touched(0.95, 0.15, 10, 8), 10, "the last row is not full");
        assert_eq!(touched(0.5, 0.5, 40, 0), 40);
    }

    #[test]
    fn every_seat_is_inside_the_plan() {
        for seat in 0..50 {
            let place = place(seat, 7);
            assert!(place.left > 0.0 && place.left + place.side < 1.0);
            assert!(place.top > 0.0 && place.top + place.side < height(50, 7));
        }
    }
}
