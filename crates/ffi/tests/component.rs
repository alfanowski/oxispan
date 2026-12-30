//! A component from its declaration to native code and back.

use oxispan::custom::{Component, Passed, Report, Spoken, Value};
use oxispan::{App, Signal, custom, page, section, stack};
use oxispan_headless::Headless;
use oxispan_protocol::{Event, Kind, Op, Prop, PropKey};

oxispan_ffi::component! {
    /// A dial.
    pub struct Dial {
        /// Where the hand is.
        pub amount: f64,
        /// What the marks say.
        pub marks: Vec<String>,
    }

    drawn {
        ios: "drawn/DialView.swift",
        android: "drawn/DialView.kt",
    }

    /// The amount.
    spoken: values,

    /// What the user did.
    pub enum DialEvent {
        /// The hand was put back.
        Reset {},
        /// The hand was left somewhere else.
        Turned {
            /// Where.
            amount: f64,
            /// On which mark, if on one.
            mark: Option<u32>,
        },
    }

    places {
        /// Where the hand ends.
        pub struct Tip {
            /// From the left.
            x: f64,
            /// From the top.
            y: f64,
        }
    }

    geometry {
        /// Where the hand of a dial `side` wide ends.
        fn tip(amount: f64, side: f64) -> Tip;
        /// The mark closest to `amount`.
        fn mark(marks: &[f64], amount: f64) -> u32;
        /// Writes the double of each number, and gives back the last.
        fn double(numbers: &[f64], doubled: &mut [f64]) -> f64;
    }
}

const fn tip(amount: f64, side: f64) -> Tip {
    Tip {
        x: amount * side,
        y: side,
    }
}

const fn mark(marks: &[f64], amount: f64) -> u32 {
    let mut mark = 0;
    while (mark as usize) < marks.len() && marks[mark as usize] < amount {
        mark += 1;
    }
    mark
}

const fn double(numbers: &[f64], doubled: &mut [f64]) -> f64 {
    let (mut index, mut last) = (0, 0.0);
    while index < numbers.len() && index < doubled.len() {
        last = numbers[index] * 2.0;
        doubled[index] = last;
        index += 1;
    }
    last
}

unsafe extern "C" {
    safe fn oxispan_contract_Dial() -> u64;
    fn oxispan_Dial_tip(amount: f64, side: f64, place: *mut Tip);
    fn oxispan_Dial_mark(marks: *const f64, count: u32, amount: f64) -> u32;
    fn oxispan_Dial_double(from: *const f64, count: u32, to: *mut f64, room: u32) -> f64;
}

#[test]
fn the_contract_says_what_was_declared() {
    let contract = Dial::CONTRACT;
    assert_eq!(contract.data.name, "Dial");
    assert_eq!(contract.spoken, Spoken::Values);
    assert_eq!(contract.events[1].fields.len(), 2);
    assert_eq!(contract.places[0].fields[1].name, "y");
    assert_eq!(contract.geometry[1].gives, "u32");
    assert_eq!(
        contract.geometry[2].takes,
        [("numbers", Passed::Input), ("doubled", Passed::Output)]
    );
    assert!(contract.kotlin.starts_with("package com.example.dials"));
}

#[test]
fn the_library_says_which_contract_it_was_built_from() {
    assert_eq!(oxispan_contract_Dial(), Dial::CONTRACT.fingerprint());
}

#[test]
fn geometry_answers_through_c() {
    let numbers = [1.0, 2.0, 3.0];
    let (mut place, mut doubled) = (Tip { x: 0.0, y: 0.0 }, [0.0; 2]);
    // SAFETY: every pointer is to as many numbers as are declared.
    let (mark, last, none) = unsafe {
        oxispan_Dial_tip(0.5, 10.0, &raw mut place);
        (
            oxispan_Dial_mark(numbers.as_ptr(), 3, 2.0),
            oxispan_Dial_double(numbers.as_ptr(), 3, doubled.as_mut_ptr(), 2),
            oxispan_Dial_mark(std::ptr::null(), 0, 2.0),
        )
    };
    assert_eq!(place, Tip { x: 5.0, y: 10.0 });
    assert_eq!((mark, none), (1, 0));
    assert_eq!((last, doubled), (4.0, [2.0, 4.0]));
}

#[test]
fn an_event_is_what_its_contract_says_or_nothing() {
    let turned = vec![Value::Number(0.5), Value::List(Vec::new())];
    assert_eq!(DialEvent::read(0, Vec::new()), Some(DialEvent::Reset {}));
    assert_eq!(
        DialEvent::read(1, turned.clone()),
        Some(DialEvent::Turned {
            amount: 0.5,
            mark: None
        })
    );
    assert_eq!(DialEvent::read(0, turned.clone()), None);
    assert_eq!(DialEvent::read(2, turned), None);
}

#[test]
fn a_component_on_a_page_shows_and_hears() {
    let amount = Signal::new(0.25);
    let dial = custom("Volume", {
        let amount = amount.clone();
        move || Dial {
            amount: amount.get(),
            marks: vec!["Low".into()],
        }
    })
    .on_event({
        let amount = amount.clone();
        move |event| match event {
            DialEvent::Reset {} => amount.set(0.0),
            DialEvent::Turned { amount: to, .. } => amount.set(to),
        }
    });
    let nowhere = Signal::new(Vec::<()>::new());
    let mut app = App::launch(|| {
        stack(
            page("P").content(section().item(dial)),
            &nowhere,
            |()| -> oxispan::Page<oxispan::Blank> { unreachable!("nothing is pushed") },
        )
    });
    let mut screen = Headless::new();
    screen.apply(&app.turn().expect("it launches")).unwrap();
    assert!(
        screen
            .to_string()
            .contains("Custom \"Volume\" Dial [0.25, [\"Low\"]]"),
        "{screen}"
    );

    let id = screen.find(Kind::Custom, "Volume").expect("it is there");
    app.dispatch(&Event::Reported {
        id,
        event: 1,
        values: vec![Value::Number(0.75), Value::List(vec![Value::Number(0.0)])],
    });
    let batch = app.turn().expect("the dial follows");
    let [Op::Set { prop, .. }] = &batch.ops[..] else {
        panic!("one change: {batch:?}");
    };
    assert_eq!(prop.key(), PropKey::Data);
    let marks = Value::List(vec![Value::Text("Low".into())]);
    let data = Value::List(vec![Value::Number(0.75), marks]);
    assert_eq!(*prop, Prop::Data(data));
}
