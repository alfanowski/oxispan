//! Kept state across whole applications, and the app's own types.

use std::any::Any;
use std::cell::{Cell, RefCell};
use std::fmt::Debug;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::rc::Rc;
use std::sync::mpsc::{Sender, channel};
use std::time::Duration;

use ferrux::__kept::{Kept, Shape};
use ferrux::{App, Batch, Effect, Event, Runtime, Signal, action, kept, page, stack};
use ferrux_core::flush;
use ferrux_protocol::{Color, Coordinate, Date, DateTime, Kind, Moment, Op, Time};

const PATIENCE: Duration = Duration::from_secs(10);

ferrux::kept! {
    #[derive(Clone, Debug, PartialEq)]
    enum Mode {
        Off,
        On,
        Named { label: String, level: u8 },
        Pair(i32, String),
        Nested(u8, Option<String>),
    }
}
ferrux::kept! {
    #[derive(Clone, Debug, PartialEq)]
    enum Tree {
        Leaf(u8),
        Branch {
            children: Vec<Tree>,
            next: Option<Vec<Tree>>,
        },
    }
}
ferrux::kept! {
    #[derive(Clone, Debug, PartialEq)]
    struct OldName {
        x: u32,
    }
}
ferrux::kept! {
    #[derive(Clone, Debug, PartialEq)]
    struct NewName {
        x: u32,
    }
}
ferrux::kept! {
    #[derive(Clone, Debug, PartialEq)]
    struct Meters(u32);
}
ferrux::kept! {
    #[derive(Clone, Debug, PartialEq)]
    struct Other(u32);
}
ferrux::kept! {
    #[derive(Clone, Debug, PartialEq)]
    enum Only {
        One(u32),
    }
}
ferrux::kept! {
    #[derive(Clone, Debug, PartialEq)]
    enum Only2 {
        One(u32),
    }
}
ferrux::kept! {
    #[derive(Clone, Debug, PartialEq)]
    struct Noisy(u32);
}
ferrux::kept! {
    #[derive(Clone, Debug, PartialEq)]
    struct Reentrant(u8);
}
ferrux::kept! {
    #[derive(Clone, Debug, PartialEq)]
    struct Closing(u8);
}

impl Drop for Noisy {
    fn drop(&mut self) {
        kept("noise-other", 0_u8).set(1);
    }
}

thread_local! {
    static TAKEN: RefCell<Option<Signal<Reentrant>>> = const { RefCell::new(None) };
    static CLOSING: RefCell<Option<(bool, u8)>> = const { RefCell::new(None) };
}

impl Drop for Reentrant {
    fn drop(&mut self) {
        match self.0 {
            0 => {
                let handle = kept("x", Reentrant(1));
                TAKEN.with_borrow_mut(|slot| *slot = Some(handle));
            }
            1 => ferrux::forget("other"),
            _ => {}
        }
    }
}

impl Drop for Closing {
    fn drop(&mut self) {
        let refused = caught(|| {
            app(|| {});
        })
        .contains("already running");
        let signal = kept("closing-kept", 0_u8);
        signal.set(7);
        CLOSING.with_borrow_mut(|slot| *slot = Some((refused, signal.get())));
    }
}

mod outer {
    use super::inner;

    ferrux::kept! {
        #[derive(Clone, Debug, PartialEq)]
        pub struct Node {
            pub child: inner::Node,
        }
    }
}

mod inner {
    ferrux::kept! {
        #[derive(Clone, Debug, PartialEq)]
        pub struct Node {
            pub x: u8,
        }
    }
}

mod outer_changed {
    use super::inner_changed;

    ferrux::kept! {
        #[derive(Clone, Debug, PartialEq)]
        pub struct Node {
            pub child: inner_changed::Node,
        }
    }
}

mod inner_changed {
    ferrux::kept! {
        #[derive(Clone, Debug, PartialEq)]
        pub struct Node {
            pub x: i8,
        }
    }
}

macro_rules! kmod {
    ($name:ident $($decl:tt)*) => {
        mod $name {
            ferrux::kept! { $($decl)* }
        }
    };
}

macro_rules! pair {
    ($a:ident $b:ident [$($x:tt)*] [$($y:tt)*]) => {
        kmod!($a $($x)*);
        kmod!($b $($y)*);
    };
}

fn root() -> ferrux::Stack {
    stack(page("K"), &Signal::new(Vec::<()>::new()), |()| page(""))
}

fn app(build: impl FnOnce()) -> App {
    App::launch(|| {
        build();
        root()
    })
}

fn saved(build: impl FnOnce()) -> Vec<u8> {
    let mut app = app(build);
    let bytes = app.save();
    drop(app);
    bytes
}

fn restored(bytes: &[u8], check: impl FnOnce()) -> App {
    App::launch_from(bytes, || {
        check();
        root()
    })
}

fn caught(run: impl FnOnce()) -> String {
    let Err(panic) = catch_unwind(AssertUnwindSafe(run)) else {
        panic!("expected a panic")
    };
    statement_of(panic)
}

fn shape_of<T: Kept>() -> u64 {
    let mut shape = Shape::new();
    T::shape(&mut shape);
    shape.hash()
}

fn differ<A: Kept, B: Kept>() {
    assert_ne!(shape_of::<A>(), shape_of::<B>());
}

fn round_trip<T: Kept + Clone + PartialEq + Debug>(name: &str, initial: T, value: &T) {
    let bytes = saved(|| {
        kept(name, initial.clone()).set(value.clone());
    });
    let app = restored(&bytes, || {
        assert_eq!(kept(name, initial).get(), *value);
    });
    drop(app);
}

fn statement_of(panic: Box<dyn Any + Send>) -> String {
    *panic.downcast::<String>().expect("a sentence")
}

fn named(label: String, level: u8) -> Mode {
    Mode::Named { label, level }
}

fn branch(children: Vec<Tree>, next: Option<Vec<Tree>>) -> Tree {
    Tree::Branch { children, next }
}

fn color(red: u8, green: u8, blue: u8) -> Color {
    Color { red, green, blue }
}

fn next(state: &mut u64) -> u64 {
    *state = state
        .wrapping_mul(6_364_136_223_846_793_005)
        .wrapping_add(1);
    *state >> 33
}

fn same<T: Kept + Clone + PartialEq + Debug>(name: &str, initial: T, value: T, save: bool) {
    let signal = kept(name, initial);
    if save {
        signal.set(value);
    } else {
        assert_eq!(signal.get(), value);
    }
}

fn touch(slot: usize, seed: u64, save: bool) {
    let text = format!("v{}", seed % 17);
    match slot {
        0 => same("m-flag", false, true, save),
        1 => same("m-small", 0_i16, -123, save),
        2 => same("m-big", 0_u128, 7, save),
        3 => same("m-text", String::new(), text, save),
        4 => same("m-maybe", None::<u32>, Some(7), save),
        5 => same("m-list", Vec::<u16>::new(), vec![1, 2, 65_535], save),
        6 => same("m-pair", (0_u8, false), (9, true), save),
        7 => same("m-bytes", Vec::<u8>::new(), vec![1, 2, 3], save),
        _ => same("m-mode", Mode::Off, Mode::Nested(9, None), save),
    }
}

fn touch_all(order: &[usize], seed: u64, save: bool) {
    for &slot in order {
        touch(slot, seed, save);
    }
}

#[test]
fn a_random_model_comes_back_equal_whatever_the_order() {
    let bits = 0x7ff8_0000_0000_0000_u64;
    let nan = saved(|| {
        kept("nan", 0.0_f64).update(|value| *value = f64::from_bits(bits));
    });
    restored(&nan, || {
        assert_eq!(kept("nan", 0.0_f64).get().to_bits(), bits);
    });
    let mut state = 0x9e37_79b9_7f4a_7c15;
    for _ in 0..16 {
        let seed = next(&mut state);
        let mut order: Vec<usize> = (0..9).collect();
        order.rotate_left(usize::try_from(next(&mut state) % 9).expect("small"));
        let bytes = saved(|| touch_all(&order, seed, true));
        order.rotate_right(usize::try_from(next(&mut state) % 9).expect("small"));
        restored(&bytes, || touch_all(&order, seed, false));
    }
}

#[test]
fn every_enum_variant_survives() {
    round_trip("mode", Mode::On, &Mode::Off);
    round_trip("mode", Mode::Off, &Mode::On);
    round_trip("mode", Mode::Off, &named("n".into(), 7));
    round_trip("mode", Mode::Off, &Mode::Pair(-3, "p".into()));
    round_trip("mode", Mode::Off, &Mode::Nested(9, Some("n".into())));
    round_trip("mode", Mode::Off, &Mode::Nested(9, None));
}

#[test]
fn kept_macro_types_round_trip() {
    round_trip("meters", Meters(0), &Meters(42));
    round_trip("only", Only::One(0), &Only::One(7));
    round_trip(
        "tree",
        Tree::Leaf(0),
        &branch(vec![Tree::Leaf(2)], Some(vec![Tree::Leaf(3)])),
    );
}

#[test]
fn protocol_types_survive() {
    let (old, dawn) = (Date::new(2000, 1, 1).unwrap(), Time::new(1, 2).unwrap());
    let (day, time) = (Date::new(2026, 12, 28).unwrap(), Time::new(9, 30).unwrap());
    let (start, end) = (DateTime::new(old, dawn), DateTime::new(day, time));
    let here = Coordinate::new(0.0, 0.0).unwrap();
    let there = Coordinate::new(45.0, 9.0).unwrap();
    round_trip("date", old, &day);
    round_trip("time", dawn, &time);
    round_trip("datetime", start, &end);
    round_trip("moment-day", Moment::Time(time), &Moment::Date(day));
    round_trip("color", color(0, 0, 0), &color(1, 2, 3));
    round_trip("coord", here, &there);
}

#[test]
fn every_shape_token_changes_the_shape() {
    pair!(f1 f2 [pub struct S { pub a: u8 }] [pub struct S { pub b: u8 }]);
    pair!(t1 t2 [pub struct S { pub a: u8 }] [pub struct S { pub a: bool }]);
    pair!(o1 o2 [pub struct S { pub a: u16, pub b: u8 }] [pub struct S { pub b: u8, pub a: u16 }]);
    pair!(s1 s2 [pub struct S {}] [pub struct S { pub a: u8 }]);
    pair!(m1 m2 [pub struct M(u8);] [pub struct M(bool);]);
    pair!(uv1 uv2 [pub enum E { A }] [pub enum E { B }]);
    pair!(nv1 nv2 [pub enum E { A { a: u8 } }] [pub enum E { B { a: u8 } }]);
    pair!(tv1 tv2 [pub enum E { A(u8) }] [pub enum E { B(u8) }]);
    pair!(nf1 nf2 [pub enum E { V { a: u8 } }] [pub enum E { V { b: u8 } }]);
    pair!(nt1 nt2 [pub enum E { V { a: u8 } }] [pub enum E { V { a: bool } }]);
    pair!(tf1 tf2 [pub enum E { V(u8) }] [pub enum E { V(bool) }]);
    pair!(eo1 eo2 [pub enum E { A, B }] [pub enum E { B, A }]);
    ferrux::kept! {
        struct A {
            a: u32,
        }
    }
    ferrux::kept! {
        struct B {
            a: u32,
        }
    }
    differ::<A, B>();
    differ::<Only, Only2>();
    differ::<f1::S, f2::S>();
    differ::<t1::S, t2::S>();
    differ::<o1::S, o2::S>();
    differ::<s1::S, s2::S>();
    differ::<m1::M, m2::M>();
    differ::<Meters, Other>();
    differ::<uv1::E, uv2::E>();
    differ::<nv1::E, nv2::E>();
    differ::<tv1::E, tv2::E>();
    differ::<nf1::E, nf2::E>();
    differ::<nt1::E, nt2::E>();
    differ::<tf1::E, tf2::E>();
    differ::<eo1::E, eo2::E>();
    differ::<u8, bool>();
    differ::<u8, (u8,)>();
    differ::<(u8,), (u8, u8)>();
    differ::<String, Vec<u8>>();
    differ::<Option<u8>, Vec<u8>>();
    differ::<usize, u64>();
    differ::<isize, i64>();
    differ::<f64, u64>();
}

#[test]
fn a_shape_names_the_type_and_fields_not_the_file() {
    pair!(old new [#[derive(Clone, Debug, PartialEq)] pub struct Note { pub id: u32 }] [#[derive(Clone, Debug, PartialEq)] pub struct Note { pub id: u32 }]);
    let moved = saved(|| {
        kept("moved", old::Note { id: 7 });
    });
    restored(&moved, || {
        assert_eq!(
            kept("moved", new::Note { id: 0 }).get(),
            new::Note { id: 7 }
        );
    });
    let changed = saved(|| {
        kept("shape-old", OldName { x: 7 });
        kept("shape-intact", String::new()).set("here".into());
    });
    restored(&changed, || {
        assert_eq!(kept("shape-old", NewName { x: 3 }).get(), NewName { x: 3 });
        assert_eq!(kept("shape-intact", String::new()).get(), "here");
    });
}

#[test]
fn a_recursive_shape_follows_types_not_names() {
    assert_ne!(shape_of::<outer::Node>(), shape_of::<outer_changed::Node>());
    let bytes = saved(|| {
        kept(
            "outer-node",
            outer::Node {
                child: inner::Node { x: 255 },
            },
        );
    });
    let app = restored(&bytes, || {
        let initial = outer_changed::Node {
            child: inner_changed::Node { x: 0 },
        };
        assert_eq!(kept("outer-node", initial.clone()).get(), initial);
    });
    drop(app);
}

mod to_the_outer {
    ferrux::kept! { #[derive(Clone, PartialEq)] pub struct A { b: B } }
    ferrux::kept! { #[derive(Clone, PartialEq)] pub struct B { next: Vec<A> } }
}

mod to_itself {
    ferrux::kept! { #[derive(Clone, PartialEq)] pub struct A { b: B } }
    ferrux::kept! { #[derive(Clone, PartialEq)] pub struct B { next: Vec<B> } }
}

#[test]
fn a_recursion_says_which_open_type_it_goes_back_to() {
    // The same names in the same order: only the distance tells them apart.
    differ::<to_the_outer::A, to_itself::A>();
}

#[test]
fn a_waiting_entry_is_saved_again_before_its_page_opens() {
    let first = saved(|| {
        kept("waiting", String::new()).set("kept draft".into());
        kept("opened", String::new()).set("seen".into());
    });
    let mut app = restored(&first, || {
        assert_eq!(kept("opened", String::new()).get(), "seen");
    });
    let second = app.save();
    drop(app);
    restored(&second, || {
        assert_eq!(kept("waiting", String::new()).get(), "kept draft");
    });
}

#[test]
fn every_byte_flipped_or_cut_restores_nothing() {
    let bytes = saved(|| {
        kept("flip-a", String::new()).set("alpha".into());
        kept("flip-b", 1_u32);
    });
    let check = |bytes: &[u8]| {
        let app = restored(bytes, || {
            assert_eq!(kept("flip-a", String::new()).get(), "");
            assert_eq!(kept("flip-b", 0_u32).get(), 0);
        });
        drop(app);
    };
    let flips =
        (0..bytes.len()).flat_map(|index| [0x01, 0x80, 0xff, 0x7f].map(move |mask| (index, mask)));
    for (index, mask) in flips {
        let mut changed = bytes.clone();
        changed[index] ^= mask;
        check(&changed);
    }
    for length in 0..bytes.len() {
        check(&bytes[..length]);
    }
    assert_eq!(&bytes[..5], b"FRXK\x02");
}

#[test]
fn random_messages_never_panic() {
    let mut state = 0x9e37_79b9_7f4a_7c15;
    for _ in 0..3000 {
        let mut bytes = Vec::from(&b"FRXK\x02"[..]);
        for _ in 0..next(&mut state) % 96 {
            bytes.push(u8::try_from(next(&mut state) & 0xff).expect("a byte"));
        }
        restored(&bytes, || {
            let _ = kept("fuzz-bool", false).get();
            let _ = kept("fuzz-string", String::new()).get();
            let _ = kept("fuzz-vec", Vec::<u64>::new()).get();
            let _ = kept("fuzz-option", None::<(u8, String)>).get();
        });
    }
}

#[test]
fn an_entry_over_the_limit_is_left_out_and_the_others_stay() {
    let big = "x".repeat(256 * 1024);
    let bytes = saved(|| {
        kept("a", String::new()).set("kept".into());
        kept("m", String::new()).set(big);
        kept("z", String::new()).set("also kept".into());
    });
    assert!(bytes.len() <= 256 * 1024);
    restored(&bytes, || {
        assert_eq!(kept("a", String::new()).get(), "kept");
        assert_eq!(kept("m", String::new()).get(), "");
        assert_eq!(kept("z", String::new()).get(), "also kept");
    });
}

#[test]
fn an_entry_that_does_not_fit_the_message_is_left_out_in_name_order() {
    let first = "a".repeat(200 * 1024);
    let second = "b".repeat(100 * 1024);
    let bytes = saved(|| {
        kept("a", String::new()).set(first);
        kept("b", String::new()).set(second);
        kept("c", String::new()).set("small".into());
    });
    assert!(bytes.len() <= 256 * 1024);
    restored(&bytes, || {
        assert_eq!(kept("a", String::new()).get().len(), 200 * 1024);
        assert_eq!(kept("b", String::new()).get(), "");
        assert_eq!(kept("c", String::new()).get(), "small");
    });
}

#[test]
fn a_value_nested_past_the_limit_is_left_out() {
    let allowed = (0..128).fold(Tree::Leaf(1), |child, _| branch(vec![child], None));
    let bytes = saved(|| {
        kept("deep-tree", Tree::Leaf(0)).set(allowed.clone());
    });
    restored(&bytes, || {
        assert_eq!(kept("deep-tree", Tree::Leaf(0)).get(), allowed);
    });
    let refused = (0..129).fold(Tree::Leaf(1), |child, _| branch(vec![child], None));
    let bytes = saved(|| {
        kept("deep-tree", Tree::Leaf(0)).set(refused);
    });
    assert_eq!(bytes, saved(|| {}));
    restored(&bytes, || {
        assert_eq!(kept("deep-tree", Tree::Leaf(0)).get(), Tree::Leaf(0));
    });
}

#[test]
fn one_name_has_one_type() {
    let message = caught(|| {
        app(|| {
            kept("two-types", 1_u8);
            kept("two-types", String::new());
        });
    });
    assert!(message.contains("two-types") && message.contains("u8") && message.contains("String"));
}

#[test]
fn a_second_app_is_refused_and_drop_clears_the_store() {
    let live = app(|| {
        kept("lifecycle", 0_u8).set(5);
    });
    let message = caught(|| {
        app(|| {});
    });
    assert!(message.contains("already running"), "{message}");
    assert_eq!(kept("lifecycle", 0_u8).get(), 5);
    drop(live);
    app(|| {
        assert_eq!(kept("lifecycle", 0_u8).get(), 0);
    });
}

#[test]
fn kept_before_the_app_is_refused_at_launch() {
    kept("early", 0_u8).set(7);
    let message = caught(|| {
        app(|| {});
    });
    assert!(message.contains("builder"), "{message}");
    ferrux::forget("early");
    app(|| {
        assert_eq!(kept("early", 0_u8).get(), 0);
    });
}

#[test]
fn forgetting_drops_outside_the_borrow() {
    let _app = app(|| {
        kept("noisy", Noisy(1));
        kept("noise-other", 0_u8);
    });
    ferrux::forget("noisy");
    assert_eq!(kept("noise-other", 0_u8).get(), 1);
}

#[test]
fn a_launch_and_kept_while_closing_are_refused_or_unkept() {
    let live = app(|| {
        kept("closing", Closing(1));
    });
    drop(live);
    let (refused, value) = CLOSING
        .with_borrow_mut(Option::take)
        .expect("the destructor ran");
    assert!(refused);
    assert_eq!(value, 7);
    app(|| {
        assert_eq!(kept("closing-kept", 0_u8).get(), 0);
    });
}

#[test]
fn dropping_the_app_hides_its_store_from_destructors() {
    let live = app(|| {
        kept("noisy", Noisy(1));
    });
    drop(live);
    app(|| {
        assert_eq!(kept("noise-other", 0_u8).get(), 0);
    });
}

#[test]
fn what_a_page_drops_does_not_find_the_store_open() {
    struct Asks(Rc<Cell<Option<u8>>>);
    impl Drop for Asks {
        fn drop(&mut self) {
            self.0.set(Some(kept("held-by-a-page", 0_u8).get()));
        }
    }
    let seen = Rc::new(Cell::new(None));
    let asks = Asks(Rc::clone(&seen));
    let live = App::launch(move || {
        kept("held-by-a-page", 7_u8);
        let held = action("Hold", move || {
            let _ = &asks;
        });
        stack(
            page("Page").action(held),
            &Signal::new(Vec::<()>::new()),
            |()| page(""),
        )
    });
    assert_eq!(seen.get(), None);
    drop(live);
    assert_eq!(seen.get(), Some(0));
    app(|| {
        assert_eq!(kept("held-by-a-page", 1_u8).get(), 1);
    });
}

#[test]
fn a_kept_asked_while_dropping_gets_the_published_signal() {
    let bytes = saved(|| {
        kept("x", Reentrant(9)).set(Reentrant(2));
        kept("other", 0_u8);
    });
    let mut app = App::launch_from(&bytes, || {
        let signal = kept("x", Reentrant(0));
        assert_eq!(signal.get(), Reentrant(2));
        let taken = TAKEN
            .with_borrow_mut(Option::take)
            .expect("asked inside Drop");
        assert_eq!(taken.get(), Reentrant(2));
        taken.set(Reentrant(3));
        assert_eq!(signal.get(), Reentrant(3));
        root()
    });
    let _ = app.save();
}

#[test]
fn saving_does_not_follow_signals() {
    let app = Rc::new(RefCell::new(app(|| {
        kept("effect-draft", String::new());
        kept("effect-saves", 0_u32);
    })));
    let draft = kept("effect-draft", String::new());
    let saves = kept("effect-saves", 0_u32);
    let counted = saves.clone();
    let handle = Rc::clone(&app);
    let effect = Effect::new(move || {
        let _ = draft.get();
        let _ = handle.borrow_mut().save();
        counted.update(|count| *count += 1);
    });
    assert_eq!(saves.reader_count(), 0);
    flush();
    assert_eq!(saves.get(), 1);
    drop(effect);
    drop(app);
}

fn action_id(batch: &Batch) -> ferrux_protocol::NodeId {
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

fn runtime_app(report: Option<Sender<u32>>) -> App {
    App::launch(|| {
        let (counter, doubled) = (
            kept("runtime-counter", 0_u32),
            kept("runtime-doubled", 0_u32),
        );
        if let Some(report) = report {
            let _ = report.send(doubled.get());
        }
        let bump = {
            let counter = counter.clone();
            move || counter.update(|value| *value += 1)
        };
        let showing = {
            let (counter, doubled) = (counter.clone(), doubled.clone());
            page(move || {
                let value = counter.get();
                doubled.set(value * 2);
                format!("{value}")
            })
            .action(action("Bump", bump))
        };
        stack(showing, &Signal::new(Vec::<()>::new()), |()| page(""))
    })
}

#[test]
fn runtime_saves_and_starts_from_bytes() {
    let (show, shown) = channel();
    let runtime = Runtime::start(|| runtime_app(None), move |batch| drop(show.send(batch)));
    let first = shown.recv_timeout(PATIENCE).expect("a first batch");
    let id = action_id(&first);
    runtime.dispatch(Event::Activated { id });
    let bytes = runtime.save(PATIENCE).expect("the core is alive");
    drop(runtime);
    let (report, reported) = channel();
    let (show, shown) = channel();
    let _runtime = Runtime::start_from(
        bytes,
        move || runtime_app(Some(report)),
        move |batch| drop(show.send(batch)),
    );
    assert_eq!(reported.recv_timeout(PATIENCE), Ok(2));
    assert!(shown.recv_timeout(PATIENCE).is_ok());
}

#[test]
fn a_late_save_is_none_and_the_next_one_works_with_new_bytes() {
    let (show, shown) = channel();
    let (release, gate) = channel::<()>();
    let first = std::sync::atomic::AtomicBool::new(true);
    let runtime = Runtime::start(
        || runtime_app(None),
        move |batch| {
            let _ = show.send(batch);
            if first.swap(false, std::sync::atomic::Ordering::SeqCst) {
                let _ = gate.recv();
            }
        },
    );
    let initial = shown.recv_timeout(PATIENCE).expect("a first batch");
    let id = action_id(&initial);
    assert_eq!(
        runtime.save(Duration::from_millis(20)),
        None,
        "the core is busy"
    );
    release.send(()).expect("the show returns");
    runtime.dispatch(Event::Activated { id });
    let bytes = runtime.save(PATIENCE).expect("the next save works");
    restored(&bytes, || {
        assert_eq!(kept("runtime-counter", 0_u32).get(), 1);
    });
}

fn restored_value(bytes: &[u8]) -> u32 {
    let seen = Cell::new(0);
    restored(bytes, || {
        seen.set(kept("runtime-shared", 0_u32).get());
    });
    seen.get()
}

#[test]
fn two_runtimes_do_not_see_each_other() {
    let b = Runtime::start(
        || {
            app(|| {
                kept("runtime-shared", 0_u32).set(22);
            })
        },
        |_| {},
    );
    let other = b.clone();
    let (said, heard) = channel();
    let a = Runtime::start(
        || {
            app(|| {
                kept("runtime-shared", 0_u32).set(11);
            })
        },
        move |_| drop(said.send(other.save(PATIENCE))),
    );
    let from_a = a.save(PATIENCE).expect("a is alive");
    let from_b = heard
        .recv_timeout(PATIENCE)
        .expect("b answered")
        .expect("b is alive");
    assert_eq!(restored_value(&from_a), 11);
    assert_eq!(restored_value(&from_b), 22);
}

#[test]
fn saving_from_its_own_core_thread_is_refused() {
    let (runtime_tx, runtime_rx) = channel::<Runtime>();
    let (said_tx, said) = channel();
    let runtime = Runtime::start(
        move || {
            let runtime = runtime_rx.recv().expect("the runtime handle");
            let message = caught(|| {
                let _ = runtime.save(PATIENCE).expect("a panic");
            });
            let _ = said_tx.send(message);
            app(|| {})
        },
        |_| {},
    );
    runtime_tx.send(runtime.clone()).expect("the core thread");
    let message = said.recv_timeout(PATIENCE).expect("the sentence");
    assert!(message.contains("another thread"), "{message}");
}
