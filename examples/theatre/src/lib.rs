//! A small Oxispan app with two custom components of its own: the seats of a
//! theatre and a chart of how many were sold.
//!
//! `seating_plan` and `chart` are all the Rust that a custom component takes.
//! `docs/spec/custom-components.md` goes through them.

mod chart;
mod seating_plan;

use oxispan::{App, Date, Page, Role, Signal, action, custom, page, section, stack};

pub use chart::{Chart, ChartEvent, Line, chart};
pub use seating_plan::{Seat, SeatingPlan, SeatingPlanEvent};

oxispan_ffi::export!(launch);

const COLUMNS: u32 = 8;

/// What the app knows.
#[derive(Clone)]
pub struct State {
    seats: Signal<Vec<Seat>>,
    chosen: Signal<Option<u32>>,
    sold: Signal<Vec<(Date, f64)>>,
}

impl State {
    /// An evening with some seats already sold, today included.
    pub fn new() -> Self {
        let days = (14..).filter_map(|day| Date::new(2026, 12, day));
        let seat = |index: u32| Seat {
            name: format!(
                "{}{}",
                ["A", "B", "C", "D", "E"][(index / COLUMNS) as usize],
                index % COLUMNS + 1
            ),
            taken: index.is_multiple_of(3) || index % 7 == 1,
        };
        let sold = [4.0, 7.0, 5.0, 12.0, 9.0, 16.0, 11.0];
        Self {
            seats: Signal::new((0..5 * COLUMNS).map(seat).collect()),
            chosen: Signal::new(None),
            sold: Signal::new(days.zip(sold).collect()),
        }
    }

    /// The seat that was touched, unless somebody took it in the meantime.
    fn choose(&self, seat: u32) {
        let is_free = self.seats.with(|seats| {
            let seat = seats.get(seat as usize);
            seat.is_some_and(|seat| !seat.taken)
        });
        if is_free {
            self.chosen.set(Some(seat));
        }
    }

    fn reserve(&self) {
        let Some(seat) = self.chosen.get() else {
            return;
        };
        self.chosen.set(None);
        self.seats.update(|seats| seats[seat as usize].taken = true);
        self.sold.update(|sold| {
            if let Some((_, today)) = sold.last_mut() {
                *today += 1.0;
            }
        });
    }
}

impl Default for State {
    fn default() -> Self {
        Self::new()
    }
}

/// The app as a phone starts it.
pub fn launch() -> App {
    app(&State::new())
}

/// The app on `state`.
pub fn app(state: &State) -> App {
    let nowhere = Signal::new(Vec::<()>::new());
    App::launch(|| stack(evening(state), &nowhere, |()| page("")))
}

fn evening(state: &State) -> Page {
    let plan = {
        let (seats, chosen) = (state.seats.clone(), state.chosen.clone());
        move || SeatingPlan {
            seats: seats.get(),
            columns: COLUMNS,
            chosen: chosen.get(),
        }
    };
    let choose = {
        let state = state.clone();
        move |SeatingPlanEvent::Chosen { seat }| state.choose(seat)
    };
    let choice = {
        let (seats, chosen) = (state.seats.clone(), state.chosen.clone());
        move || match chosen.get() {
            Some(seat) => format!(
                "Seat {}.",
                seats.with(|seats| seats[seat as usize].name.clone())
            ),
            None => "Choose a free seat.".to_owned(),
        }
    };
    let has_chosen = {
        let chosen = state.chosen.clone();
        move || chosen.get().is_some()
    };
    let reserve = {
        let state = state.clone();
        move || state.reserve()
    };
    let sold = {
        let sold = state.sold.clone();
        move || Line::by_day(sold.get()).of("seats").over("Day").from_zero()
    };

    page("Tonight")
        .action(
            action("Reserve", reserve)
                .role(Role::Primary)
                .enabled(has_chosen),
        )
        .content(
            section()
                .detail(choice)
                .item(custom("Seats", plan).on_event(choose)),
        )
        .content(section().item(chart("Sold each day", sold)))
}
