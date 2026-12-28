//! Kept state across whole applications, and the app's own types.

use std::any::Any;
use std::cell::Cell;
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

ferrux::kept! { #[derive(Clone, Debug, PartialEq)] enum Mode { Off, On, Named { label: String, level: u8 }, Pair(i32, String), Nested(u8, Option<String>) } }
ferrux::kept! { #[derive(Clone, Debug, PartialEq)] enum Tree { Leaf(u8), Branch { children: Vec<Tree>, next: Option<Vec<Tree>> } } }
ferrux::kept! { #[derive(Clone, Debug, PartialEq)] struct OldName { x: u32 } }
ferrux::kept! { #[derive(Clone, Debug, PartialEq)] struct NewName { x: u32 } }
ferrux::kept! { #[derive(Clone, Debug, PartialEq)] struct Meters(u32); }
ferrux::kept! { #[derive(Clone, Debug, PartialEq)] struct Other(u32); }
ferrux::kept! { #[derive(Clone, Copy, Debug, PartialEq)] struct Copyable(u8); }
ferrux::kept! { #[derive(Clone, Debug, PartialEq)] enum Only { One(u32) } }
ferrux::kept! { #[derive(Clone, Debug, PartialEq)] enum Only2 { One(u32) } }
ferrux::kept! { #[derive(Clone, Debug, PartialEq)] struct Noisy(u32); }

impl Drop for Noisy {
    fn drop(&mut self) {
        kept("noise-other", 0_u8).set(1);
    }
}

fn root() -> ferrux::Stack {
    stack(page("K"), &Signal::new(Vec::<()>::new()), |()| page(""))
}

fn shape_of<T: Kept>() -> u64 {
    let mut shape = Shape::new();
    T::shape(&mut shape);
    shape.hash()
}

fn statement_of(panic: Box<dyn Any + Send>) -> String {
    *panic.downcast::<String>().expect("a sentence")
}

macro_rules! app { ($($t:tt)*) => { App::launch(|| { $($t)* root() }) }; }
macro_rules! app_with { ($root:expr; $($t:tt)*) => { App::launch(|| { $($t)* $root }) }; }
macro_rules! saved { ($($t:tt)*) => {{ let app = App::launch_from(&[], || { $($t)* root() }); let bytes = app.save(); drop(app); bytes }}; }
macro_rules! restored { ($bytes:expr, $($t:tt)*) => { App::launch_from($bytes, || { $($t)* root() }) }; }
macro_rules! kmod { ($name:ident $($decl:tt)*) => { mod $name { ferrux::kept! { $($decl)* } } }; }
macro_rules! pair { ($a:ident $b:ident [$($x:tt)*] [$($y:tt)*]) => { kmod!($a $($x)*); kmod!($b $($y)*); }; }
macro_rules! differ { ($($a:ty, $b:ty);* $(;)?) => { $( assert_ne!(shape_of::<$a>(), shape_of::<$b>()); )* }; }
macro_rules! round_trip { ($name:literal, $initial:expr, $value:expr) => {{ let bytes = saved!(kept($name, $initial.clone()).set($value.clone());); restored!(&bytes, assert_eq!(kept($name, $initial).get(), $value);); }}; }
macro_rules! caught { ($($t:tt)*) => {{ let Err(panic) = catch_unwind(AssertUnwindSafe(|| { $($t)* })) else { panic!("expected a panic") }; statement_of(panic) }}; }
macro_rules! effect { ($($t:tt)*) => { Effect::new(move || { $($t)* }) }; }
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
    let nan = saved!(kept("nan", 0.0_f64).update(|value| *value = f64::from_bits(bits)););
    restored!(&nan, assert_eq!(kept("nan", 0.0_f64).get().to_bits(), bits););
    let mut state = 0x9e37_79b9_7f4a_7c15;
    for _ in 0..16 {
        let seed = next(&mut state);
        let mut order: Vec<usize> = (0..9).collect();
        order.rotate_left(usize::try_from(next(&mut state) % 9).expect("small"));
        let bytes = saved!(touch_all(&order, seed, true););
        order.rotate_right(usize::try_from(next(&mut state) % 9).expect("small"));
        restored!(&bytes, touch_all(&order, seed, false););
    }
}

#[test]
fn every_enum_variant_survives() {
    round_trip!("mode", Mode::On, Mode::Off);
    round_trip!("mode", Mode::Off, Mode::On);
    round_trip!("mode", Mode::Off, named("n".into(), 7));
    round_trip!("mode", Mode::Off, Mode::Pair(-3, "p".into()));
    round_trip!("mode", Mode::Off, Mode::Nested(9, Some("n".into())));
    round_trip!("mode", Mode::Off, Mode::Nested(9, None));
}

#[test]
fn kept_macro_types_round_trip() {
    round_trip!("meters", Meters(0), Meters(42));
    round_trip!("only", Only::One(0), Only::One(7));
    round_trip!(
        "tree",
        Tree::Leaf(0),
        branch(vec![Tree::Leaf(2)], Some(vec![Tree::Leaf(3)]))
    );
}

#[test]
fn protocol_types_survive() {
    let (old, dawn) = (Date::new(2000, 1, 1).unwrap(), Time::new(1, 2).unwrap());
    let (day, time) = (Date::new(2026, 12, 28).unwrap(), Time::new(9, 30).unwrap());
    let (start, end) = (DateTime::new(old, dawn), DateTime::new(day, time));
    let here = Coordinate::new(0.0, 0.0).unwrap();
    let there = Coordinate::new(45.0, 9.0).unwrap();
    round_trip!("date", old, day);
    round_trip!("time", dawn, time);
    round_trip!("datetime", start, end);
    round_trip!("moment-day", Moment::Time(time), Moment::Date(day));
    round_trip!("color", color(0, 0, 0), color(1, 2, 3));
    round_trip!("coord", here, there);
}

#[test]
fn every_shape_token_changes_the_shape() {
    pair!(f1 f2 [pub struct S { pub a: u8 }] [pub struct S { pub b: u8 }]);
    pair!(t1 t2 [pub struct S { pub a: u8 }] [pub struct S { pub a: bool }]);
    pair!(o1 o2 [pub struct S { pub a: u16, pub b: u8 }] [pub struct S { pub b: u8, pub a: u16 }]);
    pair!(ev1 ev2 [pub enum E { A, B }] [pub enum E { A, C }]);
    pair!(eo1 eo2 [pub enum E { A, B }] [pub enum E { B, A }]);
    pair!(ef1 ef2 [pub enum E { V { a: u8 } }] [pub enum E { V { b: u8 } }]);
    pair!(et1 et2 [pub enum E { V(u8) }] [pub enum E { V(bool) }]);
    pair!(m1 m2 [pub struct M(u8);] [pub struct M(bool);]);
    ferrux::kept! { struct A { a: u32 } }
    ferrux::kept! { struct B { a: u32 } }
    differ!(A, B; Only, Only2; f1::S, f2::S; t1::S, t2::S; o1::S, o2::S; ev1::E, ev2::E);
    differ!(eo1::E, eo2::E; ef1::E, ef2::E; et1::E, et2::E; Meters, Other; m1::M, m2::M);
    differ!(u8, bool; u8, (u8,); (u8,), (u8, u8); String, Vec<u8>; Option<u8>, Vec<u8>);
    differ!(usize, u64; isize, i64; f64, u64);
}

#[test]
fn a_shape_names_the_type_and_fields_not_the_file() {
    pair!(old new [#[derive(Clone, Debug, PartialEq)] pub struct Note { pub id: u32 }] [#[derive(Clone, Debug, PartialEq)] pub struct Note { pub id: u32 }]);
    let moved = saved!(kept("moved", old::Note { id: 7 }););
    restored!(&moved, assert_eq!(kept("moved", new::Note { id: 0 }).get(), new::Note { id: 7 }););
    let changed = saved!(kept("shape-old", OldName { x: 7 }); kept("shape-intact", String::new()).set("here".into()););
    restored!(&changed, assert_eq!(kept("shape-old", NewName { x: 3 }).get(), NewName { x: 3 }); assert_eq!(kept("shape-intact", String::new()).get(), "here"););
}

#[test]
fn a_waiting_entry_is_saved_again_before_its_page_opens() {
    let first = saved!(kept("waiting", String::new()).set("kept draft".into()); kept("opened", String::new()).set("seen".into()););
    let app = restored!(&first, assert_eq!(kept("opened", String::new()).get(), "seen"););
    let second = app.save();
    drop(app);
    restored!(&second, assert_eq!(kept("waiting", String::new()).get(), "kept draft"););
}

#[test]
fn every_byte_flipped_or_cut_restores_nothing() {
    let bytes = saved!(kept("flip-a", String::new()).set("alpha".into()); kept("flip-b", 1_u32););
    let check = |bytes: &[u8]| restored!(bytes, assert_eq!(kept("flip-a", String::new()).get(), ""); assert_eq!(kept("flip-b", 0_u32).get(), 0););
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
        restored!(&bytes, let _ = kept("fuzz-bool", false).get(); let _ = kept("fuzz-string", String::new()).get(); let _ = kept("fuzz-vec", Vec::<u64>::new()).get(); let _ = kept("fuzz-option", None::<(u8, String)>).get(););
    }
}

#[test]
fn a_large_value_is_not_refused() {
    let big = vec![7_u8; (1 << 20) + 1];
    let bytes = saved!(kept("big-vec", Vec::new()).set(big.clone()););
    restored!(&bytes, assert_eq!(kept("big-vec", Vec::<u8>::new()).get(), big););
}

#[test]
fn a_value_nested_past_the_limit_is_left_out() {
    let allowed = (0..128).fold(Tree::Leaf(1), |child, _| branch(vec![child], None));
    let bytes = saved!(kept("deep-tree", Tree::Leaf(0)).set(allowed.clone()););
    restored!(&bytes, assert_eq!(kept("deep-tree", Tree::Leaf(0)).get(), allowed););
    let refused = (0..129).fold(Tree::Leaf(1), |child, _| branch(vec![child], None));
    let bytes = saved!(kept("deep-tree", Tree::Leaf(0)).set(refused););
    assert_eq!(bytes, saved!());
    restored!(&bytes, assert_eq!(kept("deep-tree", Tree::Leaf(0)).get(), Tree::Leaf(0)););
}

#[test]
fn one_name_has_one_type() {
    let message = caught!(app!(kept("two-types", 1_u8); kept("two-types", String::new());));
    assert!(message.contains("two-types") && message.contains("u8") && message.contains("String"));
}

#[test]
fn a_second_app_is_refused_and_drop_clears_the_store() {
    let app = app!(kept("lifecycle", 0_u8).set(5););
    let message = caught!(app!());
    assert!(message.contains("already running"), "{message}");
    assert_eq!(kept("lifecycle", 0_u8).get(), 5);
    drop(app);
    app!(assert_eq!(kept("lifecycle", 0_u8).get(), 0););
}

#[test]
fn kept_before_the_app_is_refused_at_launch() {
    kept("early", 0_u8).set(7);
    let message = caught!(app!());
    assert!(message.contains("builder"), "{message}");
    ferrux::forget("early");
    app!(assert_eq!(kept("early", 0_u8).get(), 0););
}

#[test]
fn forgetting_drops_outside_the_borrow() {
    let _app = app!(kept("noisy", Noisy(1)); kept("noise-other", 0_u8););
    ferrux::forget("noisy");
    assert_eq!(kept("noise-other", 0_u8).get(), 1);
}

#[test]
fn saving_does_not_follow_signals() {
    let app = Rc::new(app!(kept("effect-draft", String::new()); kept("effect-saves", 0_u32);));
    let draft = kept("effect-draft", String::new());
    let saves = kept("effect-saves", 0_u32);
    let save_it = saves.clone();
    let handle = Rc::clone(&app);
    let _effect =
        effect!(let _ = draft.get(); let _ = handle.save(); save_it.update(|count| *count += 1););
    flush();
    assert_eq!(saves.get(), 1);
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
    app_with!(
        stack(showing, &Signal::new(Vec::<()>::new()), |()| page(""));
        let (counter, doubled) = (kept("runtime-counter", 0_u32), kept("runtime-doubled", 0_u32)); if let Some(report) = report { let _ = report.send(doubled.get()); }
        let bump = { let counter = counter.clone(); move || counter.update(|value| *value += 1) }; let showing = { let (counter, doubled) = (counter.clone(), doubled.clone()); page(move || { let value = counter.get(); doubled.set(value * 2); format!("{value}") }).action(action("Bump", bump)) };
    )
}

#[test]
fn runtime_saves_and_starts_from_bytes() {
    let (show, shown) = channel();
    let runtime = Runtime::start(|| runtime_app(None), move |batch| drop(show.send(batch)));
    let first = shown.recv_timeout(PATIENCE).expect("a first batch");
    let id = action_id(&first);
    runtime.dispatch(Event::Activated { id });
    let bytes = runtime.save().expect("the core is alive");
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

fn restored_value(bytes: &[u8]) -> u32 {
    let seen = Cell::new(0);
    restored!(bytes, seen.set(kept("runtime-shared", 0_u32).get()););
    seen.get()
}

#[test]
fn two_runtimes_do_not_see_each_other() {
    let b = Runtime::start(|| app!(kept("runtime-shared", 0_u32).set(22);), |_| {});
    let other = b.clone();
    let (said, heard) = channel();
    let a = Runtime::start(
        || app!(kept("runtime-shared", 0_u32).set(11);),
        move |_| drop(said.send(other.save())),
    );
    let from_a = a.save().expect("a is alive");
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
            let message = caught!(runtime.save().expect("a panic"));
            let _ = said_tx.send(message);
            app!()
        },
        |_| {},
    );
    runtime_tx.send(runtime.clone()).expect("the core thread");
    let message = said.recv_timeout(PATIENCE).expect("the sentence");
    assert!(message.contains("another thread"), "{message}");
}
