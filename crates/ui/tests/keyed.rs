//! What a keyed collection pays for what changed.

mod device;

use std::cell::RefCell;
use std::rc::Rc;

use device::Device;
use oxispan::{Load, Page, Row, Signal, action, empty, failed, list, page, row};
use oxispan_headless::View;
use oxispan_protocol::{Event, Kind, NodeId, Op, Prop, PropKey};

#[derive(Clone, PartialEq)]
struct Note {
    id: u32,
    title: String,
}

fn note(id: u32) -> Note {
    Note {
        id,
        title: format!("Note {id}"),
    }
}

fn note_row(note: &Note) -> Row {
    row(&note.title)
}

type Notes = Signal<Load<Vec<Note>>>;

fn ready(notes: impl IntoIterator<Item = Note>) -> Load<Vec<Note>> {
    Load::Ready(notes.into_iter().collect())
}

fn list_page(notes: &Notes) -> Page {
    page("Notes").content(list(notes, |note| note.id, note_row).otherwise(
        empty("No notes"),
        failed("Couldn't load", action("Try again", || {})),
    ))
}

fn notes_device(ids: &[u32]) -> (Device, Notes) {
    let notes = Signal::new(ready(ids.iter().copied().map(note)));
    let device = Device::page(list_page(&notes));
    (device, notes)
}

fn set_notes(notes: &Notes, ids: &[u32]) {
    notes.update(|load| *load = ready(ids.iter().copied().map(note)));
}

fn shown(device: &Device, list: NodeId) -> Vec<&str> {
    let Some(view) = device.screen.view(list) else {
        return Vec::new();
    };
    view.children()
        .iter()
        .filter_map(|id| device.screen.view(*id))
        .filter(|view| view.kind() == Kind::Row)
        .map(View::title)
        .collect()
}

/// A small deterministic generator: xorshift.
struct Dice(u32);

impl Dice {
    fn below(&mut self, limit: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0 as usize % limit
    }
}

fn random_turn(current: &mut Vec<Note>, dice: &mut Dice, next_id: &mut u32, version: &mut u32) {
    let choice = dice.below(8);
    match choice {
        2 | 3 if current.len() < 5 => {
            let at = dice.below(current.len() + 1);
            current.insert(at, note(*next_id));
            *next_id += 1;
        }
        4 if !current.is_empty() => drop(current.remove(dice.below(current.len()))),
        5 if current.len() > 1 => {
            let moved = current.remove(dice.below(current.len()));
            current.insert(dice.below(current.len() + 1), moved);
        }
        6 => {
            for index in (1..current.len()).rev() {
                current.swap(index, dice.below(index + 1));
            }
        }
        7 => current.clear(),
        _ if current.is_empty() => {
            current.push(note(*next_id));
            *next_id += 1;
        }
        _ => {
            let at = dice.below(current.len());
            *version += 1;
            current[at].title = format!("Note {} ({version})", current[at].id);
        }
    }
}

/// The fewest placements: every new row, plus the survivors outside a longest
/// run that keeps its old order. Found by trying every subset.
fn minimum_moves(old: &[u32], new: &[u32]) -> usize {
    let mut new_rows = 0;
    let mut positions = Vec::new();
    for id in new {
        match old.iter().position(|old| old == id) {
            Some(position) => positions.push(position),
            None => new_rows += 1,
        }
    }
    let mut best = 0;
    for mask in 0..(1_u32 << positions.len()) {
        let mut last: Option<usize> = None;
        let mut kept = 0;
        let mut grows = true;
        for (index, position) in positions.iter().enumerate() {
            if mask & (1 << index) == 0 {
                continue;
            }
            if last.is_some_and(|last| last >= *position) {
                grows = false;
                break;
            }
            last = Some(*position);
            kept += 1;
        }
        if grows {
            best = best.max(kept);
        }
    }
    new_rows + positions.len() - best
}

#[test]
fn reconciliation_matches_a_naive_model_after_every_edit() {
    let mut current: Vec<Note> = (0..3).map(note).collect();
    let notes = Signal::new(ready(current.clone()));
    let mut device = Device::page(list_page(&notes));
    let list = device.find(Kind::List, "");
    let mut dice = Dice(0x2545_F491);
    let mut next_id = 3;
    let mut version = 0;

    for _ in 0..4_000 {
        let before: Vec<u32> = current.iter().map(|note| note.id).collect();
        random_turn(&mut current, &mut dice, &mut next_id, &mut version);
        let after: Vec<u32> = current.iter().map(|note| note.id).collect();

        notes.update(|load| *load = ready(current.clone()));
        let ops = device.turn();

        let expected: Vec<&str> = current.iter().map(|note| note.title.as_str()).collect();
        assert_eq!(shown(&device, list), expected);

        let places = ops
            .iter()
            .filter(|op| {
                matches!(
                    op,
                    Op::Place { parent, child, .. }
                        if *parent == list
                            && device
                                .screen
                                .view(*child)
                                .is_some_and(|view| view.kind() == Kind::Row)
                )
            })
            .count();
        assert_eq!(places, minimum_moves(&before, &after), "{ops:?}");
    }
}

#[test]
fn rows_leave_in_the_order_they_stood() {
    let (mut device, notes) = notes_device(&[1, 2, 3, 4, 5, 6]);
    let leaving =
        ["Note 1", "Note 3", "Note 4", "Note 6"].map(|title| device.find(Kind::Row, title));

    set_notes(&notes, &[5, 2]);
    let removed: Vec<NodeId> = device
        .turn()
        .iter()
        .filter_map(|op| match op {
            Op::Remove { id } => Some(*id),
            _ => None,
        })
        .collect();

    assert_eq!(removed, leaving);
}

#[test]
fn a_row_says_when_it_starts_and_stops_leading_somewhere() {
    let opens = Signal::new(Load::Ready(vec![(1, true), (2, false)]));
    let opened = Rc::new(RefCell::new(Vec::new()));
    let content = list(&opens, |(id, _)| *id, {
        let opened = Rc::clone(&opened);
        move |(id, opens)| {
            let (id, row) = (*id, row(format!("Row {id}")));
            if *opens {
                let opened = Rc::clone(&opened);
                row.on_open(move || opened.borrow_mut().push(id))
            } else {
                row
            }
        }
    })
    .otherwise(
        empty("No rows"),
        failed("Couldn't load", action("Try again", || {})),
    );
    let mut device = Device::page(page("Rows").content(content));
    let [first, second] = ["Row 1", "Row 2"].map(|title| device.find(Kind::Row, title));
    assert_eq!(device.prop(first, PropKey::Opens), Some(&Prop::Opens(true)));
    assert_eq!(device.prop(second, PropKey::Opens), None);

    opens.set(Load::Ready(vec![(1, false), (2, true)]));

    assert_eq!(
        device.turn(),
        [
            Op::Clear {
                id: first,
                key: PropKey::Opens,
            },
            Op::Set {
                id: second,
                prop: Prop::Opens(true),
            },
        ]
    );
    // A tap can still be on its way to the row that leads nowhere now.
    for id in [first, second] {
        device.send(&Event::Activated { id });
    }
    assert_eq!(*opened.borrow(), [2]);
}

#[cfg(debug_assertions)]
#[test]
#[should_panic(expected = "two items of a collection have the same key")]
fn a_duplicate_at_the_start_panics_in_debug() {
    let (mut device, notes) = notes_device(&[1, 2, 3]);
    set_notes(&notes, &[1, 1, 2, 3]);
    device.turn();
}

#[cfg(debug_assertions)]
#[test]
#[should_panic(expected = "two items of a collection have the same key")]
fn a_duplicate_at_the_end_panics_in_debug() {
    let (mut device, notes) = notes_device(&[1, 2, 3]);
    set_notes(&notes, &[1, 2, 3, 3]);
    device.turn();
}

#[cfg(debug_assertions)]
#[test]
#[should_panic(expected = "two items of a collection have the same key")]
fn a_duplicate_in_the_middle_panics_in_debug() {
    let (mut device, notes) = notes_device(&[1, 2, 3]);
    set_notes(&notes, &[1, 2, 9, 9, 3]);
    device.turn();
}

#[cfg(debug_assertions)]
#[test]
#[should_panic(expected = "two items of a collection have the same key")]
fn a_duplicate_of_a_suffix_key_panics_in_debug() {
    let (mut device, notes) = notes_device(&[1, 2, 3]);
    set_notes(&notes, &[1, 3, 2, 3]);
    device.turn();
}

#[cfg(not(debug_assertions))]
#[test]
fn duplicates_are_skipped_in_release_without_breaking_the_walk() {
    let (mut device, notes) = notes_device(&[1, 2, 3]);
    let list = device.find(Kind::List, "");
    set_notes(&notes, &[1, 1, 2, 3]);
    device.turn();
    assert_eq!(shown(&device, list), ["Note 1", "Note 2", "Note 3"]);
    assert_eq!(device.screen.len(), 4 + 3);

    set_notes(&notes, &[1, 2, 3, 3]);
    device.turn();
    assert_eq!(shown(&device, list), ["Note 1", "Note 2", "Note 3"]);
    assert_eq!(device.screen.len(), 4 + 3);

    set_notes(&notes, &[1, 2, 9, 9, 3]);
    device.turn();
    assert_eq!(
        shown(&device, list),
        ["Note 1", "Note 2", "Note 9", "Note 3"]
    );
    assert_eq!(device.screen.len(), 4 + 4);

    set_notes(&notes, &[1, 2, 3]);
    device.turn();
    set_notes(&notes, &[1, 3, 2, 3]);
    device.turn();
    assert_eq!(device.screen.len(), 4 + 3);
    assert_eq!(
        shown(&device, list),
        ["Note 1", "Note 2", "Note 3"],
        "every shown key stays unique"
    );
}
