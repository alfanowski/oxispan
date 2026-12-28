//! Kept state across whole applications, and the app's own types.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::mpsc::channel;
use std::time::Duration;

use ferrux::{App, Batch, Event, Runtime, Signal, action, kept, page, spawn, stack};
use ferrux_protocol::{Kind, Op, Prop};

ferrux::kept! {
    #[derive(Debug)]
    struct Point {
        x: i32,
        label: String,
        pair: (u8, u16),
    }
}

ferrux::kept! {
    #[derive(Debug)]
    enum Mode {
        Off,
        On,
        Named { label: String, level: u8 },
        Pair(i32, String),
        Nested(u8, Option<String>),
    }
}

ferrux::kept! {
    #[derive(Debug)]
    struct OldName {
        x: u32,
    }
}

ferrux::kept! {
    #[derive(Debug)]
    struct NewName {
        x: u32,
    }
}

// A type `kept!` cannot express, written by hand against the public surface.
#[derive(Clone, Debug, PartialEq)]
struct Meters(u32);

impl ferrux::Kept for Meters {
    fn write(&self, out: &mut Vec<u8>) {
        out.extend_from_slice(&self.0.to_le_bytes());
    }

    fn read(input: &mut ferrux::CodecInput<'_>) -> Option<Self> {
        let mut bytes = [0_u8; 4];
        bytes.copy_from_slice(input.take(4)?);
        Some(Self(u32::from_le_bytes(bytes)))
    }

    fn shape(shape: &mut ferrux::Shape) {
        shape.user(std::any::type_name::<Self>(), |shape| {
            shape.field("0");
            <u32 as ferrux::Kept>::shape(shape);
        });
    }
}

ferrux::kept! {
    #[derive(Debug)]
    enum Tree {
        Leaf(u8),
        Branch {
            children: Vec<Tree>,
            next: Option<Vec<Tree>>,
        },
    }
}

struct Dice(u64);

impl Dice {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn below(&mut self, limit: usize) -> usize {
        let limit = u64::try_from(limit).expect("small");
        usize::try_from(self.next() % limit).expect("fits")
    }

    fn u32(&mut self) -> u32 {
        u32::try_from(self.next() & u64::from(u32::MAX)).expect("fits")
    }

    fn u128(&mut self) -> u128 {
        (u128::from(self.next()) << 64) | u128::from(self.next())
    }

    fn string(&mut self) -> String {
        const ALPHABET: &[&str] = &["a", "b", "Z", "é", "世", "🦀", " ", "\n"];
        let mut text = String::new();
        for _ in 0..self.below(6) {
            text.push_str(ALPHABET[self.below(ALPHABET.len())]);
        }
        text
    }
}

#[derive(Default)]
struct Slots {
    flag: Option<Signal<bool>>,
    small: Option<Signal<i16>>,
    big: Option<Signal<u128>>,
    ratio: Option<Signal<f64>>,
    text: Option<Signal<String>>,
    maybe: Option<Signal<Option<u32>>>,
    list: Option<Signal<Vec<String>>>,
    pair: Option<Signal<(u8, bool)>>,
    point: Option<Signal<Point>>,
    mode: Option<Signal<Mode>>,
    unit: Option<Signal<()>>,
}

struct Signals {
    flag: Signal<bool>,
    small: Signal<i16>,
    big: Signal<u128>,
    ratio: Signal<f64>,
    text: Signal<String>,
    maybe: Signal<Option<u32>>,
    list: Signal<Vec<String>>,
    pair: Signal<(u8, bool)>,
    point: Signal<Point>,
    mode: Signal<Mode>,
    unit: Signal<()>,
}

fn ask(order: &[usize]) -> Signals {
    let mut slots = Slots::default();
    for &index in order {
        match index {
            0 => slots.flag = Some(kept("model-flag", false)),
            1 => slots.small = Some(kept("model-small", 0_i16)),
            2 => slots.big = Some(kept("model-big", 0_u128)),
            3 => slots.ratio = Some(kept("model-ratio", 0.0_f64)),
            4 => slots.text = Some(kept("model-text", String::new())),
            5 => slots.maybe = Some(kept("model-maybe", None::<u32>)),
            6 => slots.list = Some(kept("model-list", Vec::<String>::new())),
            7 => slots.pair = Some(kept("model-pair", (0_u8, false))),
            8 => {
                slots.point = Some(kept(
                    "model-point",
                    Point {
                        x: 0,
                        label: String::new(),
                        pair: (0, 0),
                    },
                ));
            }
            9 => slots.mode = Some(kept("model-mode", Mode::Off)),
            _ => slots.unit = Some(kept("model-unit", ())),
        }
    }
    Signals {
        flag: slots.flag.expect("asked"),
        small: slots.small.expect("asked"),
        big: slots.big.expect("asked"),
        ratio: slots.ratio.expect("asked"),
        text: slots.text.expect("asked"),
        maybe: slots.maybe.expect("asked"),
        list: slots.list.expect("asked"),
        pair: slots.pair.expect("asked"),
        point: slots.point.expect("asked"),
        mode: slots.mode.expect("asked"),
        unit: slots.unit.expect("asked"),
    }
}

#[derive(Clone, Debug, PartialEq)]
struct Values {
    flag: bool,
    small: i16,
    big: u128,
    ratio_bits: u64,
    text: String,
    maybe: Option<u32>,
    list: Vec<String>,
    pair: (u8, bool),
    point: Point,
    mode: Mode,
    unit: (),
}

fn random_values(dice: &mut Dice) -> Values {
    let mode = match dice.below(5) {
        0 => Mode::Off,
        1 => Mode::On,
        2 => Mode::Named {
            label: dice.string(),
            level: u8::try_from(dice.below(256)).expect("a byte"),
        },
        3 => Mode::Pair(i32::from_le_bytes(dice.u32().to_le_bytes()), dice.string()),
        _ => Mode::Nested(
            u8::try_from(dice.below(256)).expect("a byte"),
            (dice.below(2) == 1).then(|| dice.string()),
        ),
    };
    Values {
        flag: dice.below(2) == 1,
        small: i16::from_le_bytes(
            u16::try_from(dice.below(65_536))
                .expect("a word")
                .to_le_bytes(),
        ),
        big: dice.u128(),
        ratio_bits: if dice.below(4) == 0 {
            [0x7ff8_u64, 0x7ff0_u64, 0x8000_u64, 0][dice.below(4)] << 48
                | dice.next() & 0x0000_ffff_ffff_ffff
        } else {
            dice.next()
        },
        text: dice.string(),
        maybe: (dice.below(2) == 1).then(|| dice.u32()),
        list: (0..dice.below(6)).map(|_| dice.string()).collect(),
        pair: (
            u8::try_from(dice.below(256)).expect("a byte"),
            dice.below(2) == 1,
        ),
        point: Point {
            x: i32::from_le_bytes(dice.u32().to_le_bytes()),
            label: dice.string(),
            pair: (
                u8::try_from(dice.below(256)).expect("a byte"),
                u16::try_from(dice.below(65_536)).expect("a word"),
            ),
        },
        mode,
        unit: (),
    }
}

fn write(signals: &Signals, values: &Values) {
    signals.flag.set(values.flag);
    signals.small.set(values.small);
    signals.big.set(values.big);
    signals
        .ratio
        .update(|value| *value = f64::from_bits(values.ratio_bits));
    signals.text.set(values.text.clone());
    signals.maybe.set(values.maybe);
    signals.list.set(values.list.clone());
    signals.pair.set(values.pair);
    signals.point.set(values.point.clone());
    signals.mode.set(values.mode.clone());
    signals.unit.set(());
}

fn read(signals: &Signals) -> Values {
    Values {
        flag: signals.flag.get(),
        small: signals.small.get(),
        big: signals.big.get(),
        ratio_bits: signals.ratio.get().to_bits(),
        text: signals.text.get(),
        maybe: signals.maybe.get(),
        list: signals.list.get(),
        pair: signals.pair.get(),
        point: signals.point.get(),
        mode: signals.mode.get(),
        unit: signals.unit.get(),
    }
}

fn shuffle(dice: &mut Dice) -> Vec<usize> {
    let mut order: Vec<usize> = (0..11).collect();
    for index in (1..order.len()).rev() {
        let other = dice.below(index + 1);
        order.swap(index, other);
    }
    order
}

fn root() -> ferrux::Stack {
    stack(page("Kept"), &Signal::new(Vec::<()>::new()), |()| page(""))
}

const MODEL_NAMES: [&str; 11] = [
    "model-flag",
    "model-small",
    "model-big",
    "model-ratio",
    "model-text",
    "model-maybe",
    "model-list",
    "model-pair",
    "model-point",
    "model-mode",
    "model-unit",
];

fn forget_model() {
    for name in MODEL_NAMES {
        ferrux::forget(name);
    }
}

#[test]
fn a_random_model_comes_back_equal_whatever_the_order() {
    let mut dice = Dice(0x9e37_79b9_7f4a_7c15);
    for _ in 0..80 {
        let order = shuffle(&mut dice);
        let values = random_values(&mut dice);
        let captured = Rc::new(RefCell::new(None));
        let send = Rc::clone(&captured);
        let initial = values.clone();
        let app = App::launch_from(&[], move || {
            let signals = ask(&order);
            write(&signals, &initial);
            *send.borrow_mut() = Some(signals);
            root()
        });
        let saved_signals = captured.borrow_mut().take().expect("asked");
        let bytes = app.save();
        drop(app);
        drop(saved_signals);
        forget_model();

        let order = shuffle(&mut dice);
        let captured = Rc::new(RefCell::new(None));
        let send = Rc::clone(&captured);
        let app = App::launch_from(&bytes, move || {
            let signals = ask(&order);
            *send.borrow_mut() = Some(signals);
            root()
        });
        let restored = captured.borrow_mut().take().expect("asked");
        assert_eq!(read(&restored), values);
        drop(app);
        drop(restored);
        forget_model();
    }
}

#[test]
fn saving_settles_effects_before_writing() {
    let source = Rc::new(RefCell::new(None));
    let held = Rc::clone(&source);
    let app = App::launch_from(&[], move || {
        let source = Signal::new(1_u32);
        let target = kept("effect-target", 0_u32);
        *held.borrow_mut() = Some(source.clone());
        let showing = page(move || {
            let value = source.get();
            target.set(value * 2);
            format!("{value}")
        });
        stack(showing, &Signal::new(Vec::<()>::new()), |()| page(""))
    });
    source.borrow().as_ref().expect("asked").set(21);
    let bytes = app.save();
    drop(app);
    App::launch_from(&bytes, || {
        assert_eq!(kept("effect-target", 0_u32).get(), 42);
        root()
    });
}

fn runtime_app(report: Option<std::sync::mpsc::Sender<u32>>) -> App {
    let counter = kept("runtime-counter", 0_u32);
    let doubled = kept("runtime-doubled", 0_u32);
    if let Some(report) = report {
        let _ = report.send(doubled.get());
    }
    let bump = {
        let counter = counter.clone();
        move || counter.update(|value| *value += 1)
    };
    let showing = {
        let doubled = doubled.clone();
        page(move || {
            let value = counter.get();
            doubled.set(value * 2);
            format!("{value}")
        })
    }
    .action(action("Bump", bump));
    App::launch(&stack(showing, &Signal::new(Vec::<()>::new()), |()| {
        page("")
    }))
}

fn action_in(batch: &Batch) -> ferrux_protocol::NodeId {
    batch
        .ops
        .iter()
        .find_map(|op| match op {
            Op::Create {
                id,
                kind: Kind::Action,
            } => Some(*id),
            _ => None,
        })
        .expect("an action")
}

fn title(batch: &Batch) -> String {
    batch
        .ops
        .iter()
        .find_map(|op| match op {
            Op::Set {
                prop: Prop::Title(title),
                ..
            } if !title.is_empty() => Some(title.clone()),
            _ => None,
        })
        .expect("a title")
}

#[test]
fn runtime_saves_and_starts_from_bytes() {
    let (show, shown) = channel();
    let runtime = Runtime::start(
        || runtime_app(None),
        move |batch| {
            let _ = show.send(batch);
        },
    );
    let first = shown
        .recv_timeout(Duration::from_secs(10))
        .expect("a first batch");
    let id = action_in(&first);
    runtime.dispatch(Event::Activated { id });
    let bytes = runtime.save();
    drop(runtime);

    let (report, reported) = channel();
    let (show, shown) = channel();
    let runtime = Runtime::start_from(
        bytes,
        move || runtime_app(Some(report)),
        move |batch| {
            let _ = show.send(batch);
        },
    );
    assert_eq!(
        reported.recv_timeout(Duration::from_secs(10)),
        Ok(2),
        "the effect's write to the kept signal was saved"
    );
    let restored = shown
        .recv_timeout(Duration::from_secs(10))
        .expect("a restored batch");
    assert_eq!(title(&restored), "1");
    drop(runtime);
    drop(shown);
}

fn comes_back<T: ferrux::Kept + Clone + PartialEq + std::fmt::Debug>(
    name: &str,
    initial: T,
    value: T,
) {
    ferrux::forget(name);
    let app = App::launch_from(&[], {
        let (initial, value) = (initial.clone(), value.clone());
        move || {
            kept(name, initial).set(value);
            root()
        }
    });
    let bytes = app.save();
    drop(app);
    ferrux::forget(name);
    let app = App::launch_from(&bytes, move || {
        assert_eq!(kept(name, initial).get(), value);
        root()
    });
    drop(app);
    ferrux::forget(name);
}

#[test]
fn every_enum_variant_survives() {
    for value in [
        Mode::Off,
        Mode::On,
        Mode::Named {
            label: "named".into(),
            level: 7,
        },
        Mode::Pair(-3, "pair".into()),
        Mode::Nested(9, Some("nested".into())),
        Mode::Nested(9, None),
    ] {
        comes_back("model-mode", Mode::Off, value);
    }
}

#[test]
fn a_hand_written_type_round_trips() {
    comes_back("meters", Meters(0), Meters(42));
}

#[test]
fn a_renamed_type_uses_the_initial_value() {
    ferrux::forget("renamed");
    let app = App::launch_from(&[], || {
        kept("renamed", OldName { x: 7 });
        root()
    });
    let bytes = app.save();
    drop(app);
    ferrux::forget("renamed");
    let app = App::launch_from(&bytes, || {
        assert_eq!(kept("renamed", NewName { x: 3 }).get(), NewName { x: 3 });
        root()
    });
    drop(app);
    ferrux::forget("renamed");
}

#[test]
fn a_recursive_kept_type_round_trips() {
    comes_back(
        "tree",
        Tree::Leaf(0),
        Tree::Branch {
            children: vec![Tree::Leaf(1), Tree::Leaf(2)],
            next: Some(vec![Tree::Branch {
                children: Vec::new(),
                next: None,
            }]),
        },
    );
}

fn within(work: impl FnOnce() + Send + 'static) {
    let (done, wait) = channel();
    std::thread::spawn(move || {
        work();
        let _ = done.send(());
    });
    assert!(
        wait.recv_timeout(Duration::from_secs(10)).is_ok(),
        "saving on the core thread deadlocked"
    );
}

#[test]
fn saving_from_show_answers_once() {
    within(|| {
        let (runtime_tx, runtime_rx) = channel::<Runtime>();
        let (saved_tx, saved_rx) = channel();
        let (show_tx, shown) = channel();
        let runtime = Runtime::start(
            || {
                kept("show-save", 0_u32).set(42);
                App::launch(&root())
            },
            move |batch| {
                let _ = show_tx.send(batch);
                let runtime = runtime_rx.recv().expect("the runtime handle");
                let _ = saved_tx.send(runtime.save());
            },
        );
        runtime_tx.send(runtime.clone()).expect("the core thread");
        shown
            .recv_timeout(Duration::from_secs(10))
            .expect("a first batch");
        let bytes = saved_rx
            .recv_timeout(Duration::from_secs(10))
            .expect("the bytes from show");
        ferrux::forget("show-save");
        let app = App::launch_from(&bytes, || {
            assert_eq!(kept("show-save", 0_u32).get(), 42);
            root()
        });
        drop(app);
        drop(runtime);
    });
}

#[test]
fn saving_from_a_spawn_continuation_answers_once() {
    within(|| {
        let (runtime_tx, runtime_rx) = channel::<Runtime>();
        let (saved_tx, saved_rx) = channel();
        let (show_tx, shown) = channel();
        let runtime = Runtime::start(
            move || {
                kept("spawn-save", 0_u32).set(7);
                let runtime = runtime_rx.recv().expect("the runtime handle");
                spawn(
                    || (),
                    move |()| {
                        let _ = saved_tx.send(runtime.save());
                    },
                );
                App::launch(&root())
            },
            move |batch| {
                let _ = show_tx.send(batch);
            },
        );
        runtime_tx.send(runtime.clone()).expect("the core thread");
        shown
            .recv_timeout(Duration::from_secs(10))
            .expect("a first batch");
        let bytes = saved_rx
            .recv_timeout(Duration::from_secs(10))
            .expect("the bytes from the continuation");
        ferrux::forget("spawn-save");
        let app = App::launch_from(&bytes, || {
            assert_eq!(kept("spawn-save", 0_u32).get(), 7);
            root()
        });
        drop(app);
        drop(runtime);
    });
}
