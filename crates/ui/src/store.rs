//! Named signals that outlive the core, and the bytes that carry them.
//!
//! The bytes are the app's private state, handed back by the system that kept
//! them. One seal covers the whole message: if it is wrong, nothing is restored.

use std::any::{Any, type_name};
use std::cell::RefCell;
use std::collections::BTreeMap;

use oxispan_core::{Signal, untracked};

use crate::codec::{Failure, Input, Kept, Out, Shape, read_str};
use crate::fingerprint::Hash;

const MAGIC: &[u8; 4] = b"FRXK";
const VERSION: u8 = 2;
/// The largest sealed message the store writes: 256 KiB.
const LIMIT: usize = 256 * 1024;
/// Where a debug build starts warning about the size of one entry's message.
#[cfg(debug_assertions)]
const WARN: usize = 50 * 1024;
/// The seal that ends every message.
const SEAL: usize = 8;
/// The most body bytes the sealed message can hold.
const BODY_LIMIT: usize = LIMIT - SEAL;

trait Entry: Any {
    fn write(&self, out: &mut Out<'_>);
    fn as_any(&self) -> &dyn Any;
}

impl<T: Kept> Entry for Signal<T> {
    fn write(&self, out: &mut Out<'_>) {
        untracked(|| self.with(|value| <T as Kept>::write(value, out)));
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

struct Stored {
    shape: u64,
    type_name: &'static str,
    signal: Box<dyn Entry>,
}

struct RawEntry {
    shape: u64,
    value: Vec<u8>,
}

enum Value {
    Live(Stored),
    Waiting(RawEntry),
}

enum State {
    Idle,
    Live,
    Closing,
}

struct Store {
    state: State,
    /// Which app the store serves: it changes when one closes.
    session: u64,
    values: BTreeMap<String, Value>,
}

thread_local! {
    static STORE: RefCell<Store> = const { RefCell::new(Store {
        state: State::Idle,
        session: 0,
        values: BTreeMap::new(),
    }) };
    static RESTORE: RefCell<Option<Vec<u8>>> = const { RefCell::new(None) };
}

/// Leaves bytes for the next [`Guard::start`] on this thread.
pub(crate) fn restore_next(bytes: Vec<u8>) {
    RESTORE.with_borrow_mut(|slot| *slot = Some(bytes));
}

/// Owns the store for the life of one [`App`](crate::App).
pub(crate) struct Guard;

struct Reopen;

impl Drop for Reopen {
    fn drop(&mut self) {
        STORE.with_borrow_mut(|store| store.state = State::Idle);
    }
}

impl Guard {
    pub(crate) fn start(bytes: Option<&[u8]>) -> Self {
        let from_runtime = RESTORE.with_borrow_mut(Option::take);
        let bytes = bytes.or(from_runtime.as_deref());
        STORE.with_borrow_mut(|store| {
            if !matches!(store.state, State::Idle) {
                std::panic::panic_any(
                    "an App is already running on this thread; drop it before launching another"
                        .to_owned(),
                );
            }
            if !store.values.is_empty() {
                std::panic::panic_any(
                    "kept was asked before the App started: ask for it inside the builder passed to App::launch or App::launch_from"
                        .to_owned(),
                );
            }
            store.state = State::Live;
        });
        if let Some(bytes) = bytes {
            let values = decode(bytes).unwrap_or_default();
            let old = STORE.with_borrow_mut(|store| std::mem::replace(&mut store.values, values));
            drop(old);
        }
        Self
    }
}

impl Drop for Guard {
    fn drop(&mut self) {
        close();
        let old = STORE.with_borrow_mut(|store| std::mem::take(&mut store.values));
        let _reopen = Reopen;
        drop(old);
    }
}

fn shape_of<T: Kept>() -> u64 {
    let mut shape = Shape::new();
    T::shape(&mut shape);
    shape.hash()
}

/// The signal named `name`, created with `initial` the first time it is asked
/// for and shared by every later caller with the same type.
///
/// # Security
///
/// These bytes sit on disk in the clear. Do not keep passwords, tokens or other
/// secrets with `kept`.
///
/// # Panics
///
/// When `name` was already asked for with another type. The message names the
/// name and both types.
pub fn kept<T: Kept>(name: &str, initial: T) -> Signal<T> {
    if STORE.with_borrow(|store| matches!(store.state, State::Closing)) {
        return Signal::new(initial);
    }
    if let Some(signal) = live(name) {
        return signal;
    }
    let shape = shape_of::<T>();
    let (session, waiting) =
        STORE.with_borrow_mut(|store| (store.session, store.values.remove(name)));
    let restored = match waiting {
        Some(Value::Waiting(raw)) if raw.shape == shape => {
            let mut input = Input::new(&raw.value);
            T::read(&mut input).filter(|_| input.is_empty())
        }
        Some(_) => {
            #[cfg(debug_assertions)]
            eprintln!("kept({name:?}) was dropped: its shape changed");
            None
        }
        None => None,
    };
    // A value that does not read to its end is dropped, which runs the app's
    // code: that may have closed this app, or asked for this very name.
    if STORE.with_borrow(|store| store.session != session) {
        return Signal::new(initial);
    }
    if let Some(signal) = live(name) {
        return signal;
    }
    let (value, _unused) = match restored {
        Some(value) => (value, Some(initial)),
        None => (initial, None),
    };
    let signal = Signal::new(value);
    let entry = Value::Live(Stored {
        shape,
        type_name: type_name::<T>(),
        signal: Box::new(signal.clone()),
    });
    // Nothing can be there: only the app's code puts names in, and none ran.
    STORE.with_borrow_mut(|store| store.values.insert(name.to_owned(), entry));
    signal
}

/// The signal already handed out under `name`.
fn live<T: Kept>(name: &str) -> Option<Signal<T>> {
    STORE.with_borrow(|store| {
        let Some(Value::Live(entry)) = store.values.get(name) else {
            return None;
        };
        let signal = entry.signal.as_any().downcast_ref::<Signal<T>>();
        Some(signal.cloned().unwrap_or_else(|| {
            panic!(
                "kept({name:?}) was first asked for as {} and now as {}",
                entry.type_name,
                type_name::<T>()
            )
        }))
    })
}

/// From here on nothing is read or kept, until the [`Guard`] is gone.
pub(crate) fn close() {
    STORE.with_borrow_mut(|store| {
        store.state = State::Closing;
        store.session += 1;
    });
}

/// Lets a name go: it is no longer restored or saved.
pub fn forget(name: &str) {
    let removed = STORE.with_borrow_mut(|store| store.values.remove(name));
    drop(removed);
}

fn begin_entry(out: &mut Out<'_>, name: &str, shape: u64) -> (usize, usize) {
    out.write_len(name.len());
    out.extend(name.as_bytes());
    out.extend(&shape.to_le_bytes());
    let length_at = out.len();
    out.extend(&0_u64.to_le_bytes());
    (length_at, out.len())
}

fn finish_entry(out: &mut [u8], length_at: usize, value_start: usize) {
    let length = u64::try_from(out.len() - value_start).expect("a value fits in 64 bits");
    out[length_at..length_at + 8].copy_from_slice(&length.to_le_bytes());
}

#[derive(Clone, Copy)]
enum OverLimit {
    /// A debug build stops at once, naming the entry and the size.
    Stop,
    /// A release build leaves the entry out and goes on.
    LeaveOut,
}

/// Writes every live and waiting value, sealed as one message.
///
/// Entries are taken in name order, and one that does not fit in the room left
/// takes no more of it. Writing stops there, so however large the entry is, the
/// output never grows past twice [`LIMIT`].
fn snapshot_with(over_limit: OverLimit) -> Vec<u8> {
    STORE.with_borrow(|store| {
        let mut out = Vec::from(MAGIC.as_slice());
        out.push(VERSION);
        #[cfg(debug_assertions)]
        let mut warned = false;
        for (name, entry) in &store.values {
            let shape = match entry {
                Value::Live(stored) => stored.shape,
                Value::Waiting(raw) => raw.shape,
            };
            let start = out.len();
            let (length_at, value_start, failure) = {
                let mut writer = Out::new(&mut out, BODY_LIMIT);
                let (length_at, value_start) = begin_entry(&mut writer, name, shape);
                match entry {
                    Value::Live(stored) => stored.signal.write(&mut writer),
                    Value::Waiting(raw) => writer.extend(&raw.value),
                }
                (length_at, value_start, writer.failure())
            };
            match failure {
                Some(Failure::Deep) => {
                    out.truncate(start);
                    #[cfg(debug_assertions)]
                    eprintln!(
                        "kept({name:?}) was not saved: it is nested deeper than {}",
                        crate::codec::MAX_DEPTH
                    );
                    continue;
                }
                Some(Failure::Big) => match over_limit {
                    OverLimit::Stop => panic!(
                        "kept({name:?}) would take the saved state over {LIMIT} bytes; put large documents in the app's own files"
                    ),
                    OverLimit::LeaveOut => {
                        out.truncate(start);
                        eprintln!("kept({name:?}) was not saved: over the size limit");
                        continue;
                    }
                },
                None => {}
            }
            finish_entry(&mut out, length_at, value_start);
            #[cfg(debug_assertions)]
            {
                let total = out.len() + SEAL;
                if !warned && total > WARN {
                    warned = true;
                    eprintln!(
                        "kept({name:?}) took the saved state to {total} bytes, over {WARN}; put large documents in the app's own files"
                    );
                }
            }
        }
        let seal = Hash::NEW.bytes(&out).finish();
        out.extend_from_slice(&seal.to_le_bytes());
        out
    })
}

pub(crate) fn snapshot() -> Vec<u8> {
    snapshot_with(if cfg!(debug_assertions) {
        OverLimit::Stop
    } else {
        OverLimit::LeaveOut
    })
}

fn decode(bytes: &[u8]) -> Option<BTreeMap<String, Value>> {
    let body_end = bytes.len().checked_sub(8)?;
    let given = u64::from_le_bytes(bytes[body_end..].try_into().ok()?);
    if given != Hash::NEW.bytes(&bytes[..body_end]).finish() {
        return None;
    }
    let mut input = Input::new(&bytes[..body_end]);
    if input.take(MAGIC.len())? != MAGIC.as_slice() || input.read_u8()? != VERSION {
        return None;
    }
    let mut entries = BTreeMap::new();
    while !input.is_empty() {
        let name = read_str(&mut input)?.to_owned();
        let shape = u64::from_le_bytes(input.take(8)?.try_into().ok()?);
        let length = usize::try_from(u64::from_le_bytes(input.take(8)?.try_into().ok()?)).ok()?;
        let value = input.take(length)?.to_vec();
        entries.insert(name, Value::Waiting(RawEntry { shape, value }));
    }
    Some(entries)
}

#[cfg(test)]
mod tests {
    use std::fmt::Debug;

    use oxispan_protocol::{Coordinate, Date, Moment, Time};

    use super::*;
    use crate::codec::MAX_DEPTH;

    crate::kept! {
        #[derive(Clone, Debug, PartialEq)]
        enum Deep {
            End,
            More(Vec<Deep>),
        }
    }

    crate::kept! {
        #[derive(Clone, Debug, PartialEq)]
        struct Reentry(u8);
    }

    thread_local! {
        static ASKED: RefCell<Option<Signal<Vec<Reentry>>>> = const { RefCell::new(None) };
        static RUNNING: RefCell<Option<Guard>> = const { RefCell::new(None) };
    }

    impl Drop for Reentry {
        fn drop(&mut self) {
            if self.0 == 1 {
                let asked = kept("x", vec![Reentry(2)]);
                ASKED.with_borrow_mut(|slot| *slot = Some(asked));
            }
            if self.0 == 4 {
                // One app goes and another starts, with a value of its own.
                drop(RUNNING.with_borrow_mut(Option::take));
                let body = entry_body("x", shape_of::<Vec<Reentry>>(), &[1, 5]);
                let next = Guard::start(Some(&sealed_body(&body)));
                RUNNING.with_borrow_mut(|slot| *slot = Some(next));
            }
        }
    }

    fn deep(levels: usize) -> Vec<u8> {
        let mut bytes = Vec::from(&b"\x03End"[..]);
        for _ in 0..levels {
            let mut next = Vec::from(&b"\x04More\x01"[..]);
            next.extend_from_slice(&bytes);
            bytes = next;
        }
        bytes
    }

    #[test]
    fn reading_stops_at_the_depth_limit() {
        assert!(Deep::read(&mut Input::new(&deep(MAX_DEPTH))).is_some());
        assert!(Deep::read(&mut Input::new(&deep(MAX_DEPTH + 1))).is_none());
    }

    fn sealed(prefix: &[u8], body: &[u8]) -> Vec<u8> {
        let mut out = prefix.to_vec();
        out.extend_from_slice(body);
        let seal = Hash::NEW.bytes(&out).finish();
        out.extend_from_slice(&seal.to_le_bytes());
        out
    }

    fn sealed_body(body: &[u8]) -> Vec<u8> {
        sealed(b"FRXK\x02", body)
    }

    fn entry_body(name: &str, shape: u64, value: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        let (length_at, value_start) = {
            let mut writer = Out::new(&mut out, usize::MAX);
            let places = begin_entry(&mut writer, name, shape);
            writer.extend(value);
            places
        };
        finish_entry(&mut out, length_at, value_start);
        out
    }

    fn restore<T: Kept + Clone + Debug + PartialEq>(
        name: &str,
        shape: u64,
        value: &[u8],
        initial: T,
    ) -> T {
        let bytes = sealed_body(&entry_body(name, shape, value));
        let guard = Guard::start(Some(&bytes));
        let got = kept(name, initial).get();
        drop(guard);
        got
    }

    fn fallback<T: Kept + Clone + Debug + PartialEq>(name: &str, value: &[u8], initial: T) -> T {
        restore(name, shape_of::<T>(), value, initial)
    }

    fn saved_with(over: OverLimit, build: impl FnOnce()) -> Vec<u8> {
        let guard = Guard::start(None);
        build();
        let bytes = snapshot_with(over);
        drop(guard);
        bytes
    }

    fn restored(bytes: &[u8], run: impl FnOnce()) {
        let guard = Guard::start(Some(bytes));
        run();
        drop(guard);
    }

    fn panic_message(run: impl FnOnce()) -> String {
        let payload =
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(run)).expect_err("the panic");
        if let Some(message) = payload.downcast_ref::<String>() {
            message.clone()
        } else if let Some(message) = payload.downcast_ref::<&str>() {
            (*message).to_owned()
        } else {
            panic!("a panic with text")
        }
    }

    #[test]
    fn an_entry_at_the_exact_limit_is_saved() {
        // 5 header + 2 name + 8 shape + 8 length + 3 string length + 8 seal = 34.
        let text = "x".repeat(LIMIT - 34);
        let bytes = saved_with(OverLimit::Stop, || {
            kept("x", String::new()).set(text.clone());
        });
        assert_eq!(bytes.len(), LIMIT);
        restored(&bytes, || {
            assert_eq!(kept("x", String::new()).get().len(), LIMIT - 34);
        });
    }

    #[test]
    fn one_byte_over_the_limit_stops_in_debug_and_is_left_out_in_release() {
        let text = "x".repeat(LIMIT - 34 + 1);
        let message = panic_message(|| {
            let _ = saved_with(OverLimit::Stop, || {
                kept("x", String::new()).set(text.clone());
            });
        });
        assert!(message.contains("\"x\""), "{message}");
        assert!(message.contains(&LIMIT.to_string()), "{message}");
        let bytes = saved_with(OverLimit::LeaveOut, || {
            kept("x", String::new()).set(text);
        });
        assert_eq!(bytes.len(), MAGIC.len() + 1 + SEAL);
        restored(&bytes, || {
            assert_eq!(kept("x", String::new()).get(), "");
        });
    }

    #[test]
    fn an_entry_after_one_over_the_limit_is_still_saved_in_release() {
        let big = "x".repeat(LIMIT - 34 + 1);
        let bytes = saved_with(OverLimit::LeaveOut, || {
            kept("a", String::new()).set(big);
            kept("b", String::new()).set("small".into());
        });
        assert!(bytes.len() <= LIMIT);
        restored(&bytes, || {
            assert_eq!(kept("a", String::new()).get(), "");
            assert_eq!(kept("b", String::new()).get(), "small");
        });
    }

    #[test]
    fn the_limit_is_for_all_the_entries_together() {
        let names = |bytes: &[u8]| {
            let entries = decode(bytes).expect("a whole message");
            entries.into_keys().collect::<Vec<_>>()
        };
        let bytes = saved_with(OverLimit::LeaveOut, || {
            kept("c", String::new()).set("small".into());
            kept("b", String::new()).set("x".repeat(100 * 1024));
            kept("a", String::new()).set("x".repeat(200 * 1024));
        });
        assert_eq!(names(&bytes), ["a", "c"]);

        // The same with `b` restored and not asked for yet.
        let waiting = saved_with(OverLimit::LeaveOut, || {
            kept("b", String::new()).set("x".repeat(100 * 1024));
        });
        let guard = Guard::start(Some(&waiting));
        kept("c", String::new()).set("small".into());
        assert_eq!(names(&snapshot_with(OverLimit::LeaveOut)), ["b", "c"]);
        kept("a", String::new()).set("x".repeat(200 * 1024));
        assert_eq!(names(&snapshot_with(OverLimit::LeaveOut)), ["a", "c"]);
        drop(guard);
    }

    /// Counts how many of its kind have been written.
    #[derive(Clone, PartialEq)]
    struct Visited(std::rc::Rc<std::cell::Cell<usize>>);

    impl Kept for Visited {
        fn write(&self, out: &mut Out<'_>) {
            self.0.set(self.0.get() + 1);
            out.extend(&[0; 1024]);
        }

        fn read(_: &mut Input<'_>) -> Option<Self> {
            None
        }

        fn shape(shape: &mut Shape) {
            u8::shape(shape);
        }
    }

    #[test]
    fn writing_stops_where_the_room_ends() {
        let visits = std::rc::Rc::new(std::cell::Cell::new(0));
        let bytes = saved_with(OverLimit::LeaveOut, || {
            kept("a", vec![Visited(visits.clone()); 100_000]);
            kept("b", String::new()).set("small".into());
        });
        assert_eq!(visits.get(), LIMIT / 1024);
        assert!(bytes.capacity() <= 2 * LIMIT, "{}", bytes.capacity());
        restored(&bytes, || {
            assert_eq!(kept("b", String::new()).get(), "small");
        });
    }

    #[test]
    fn a_message_that_breaks_the_header_is_refused() {
        let body = entry_body("x", shape_of::<u8>(), &[7]);
        assert!(decode(&sealed_body(&[])).is_some());
        assert!(decode(&sealed(b"FRXL\x02", &body)).is_none());
        assert!(decode(&sealed(b"FRXK\x03", &body)).is_none());
        assert!(decode(&sealed(b"FRX", &body)).is_none());
        let mut bad_value = sealed_body(&body);
        let inside = bad_value.len() - 9;
        bad_value[inside] ^= 1;
        assert!(decode(&bad_value).is_none());
        let mut short_seal = sealed_body(&body);
        short_seal.pop();
        assert!(decode(&short_seal).is_none());
    }

    #[test]
    fn an_entry_with_a_cut_length_is_refused() {
        assert!(decode(&sealed_body(&[5, b'a'])).is_none());
        let mut bad_name = vec![1, 0xff];
        bad_name.extend_from_slice(&shape_of::<u8>().to_le_bytes());
        bad_name.extend_from_slice(&0_u64.to_le_bytes());
        assert!(decode(&sealed_body(&bad_name)).is_none());
        let mut shape_cut = vec![1, b'x', 1, 2, 3];
        assert!(decode(&sealed_body(&shape_cut)).is_none());
        shape_cut.extend_from_slice(&[0; 5]);
        shape_cut.extend_from_slice(&[1, 2, 3]);
        assert!(decode(&sealed_body(&shape_cut)).is_none());
        let mut value_cut = entry_body("x", shape_of::<u8>(), &[7]);
        value_cut.truncate(value_cut.len() - 1);
        assert!(decode(&sealed_body(&value_cut)).is_none());
        let mut declared_too_long = vec![1];
        declared_too_long.push(b'x');
        declared_too_long.extend_from_slice(&shape_of::<u8>().to_le_bytes());
        declared_too_long.extend_from_slice(&5_u64.to_le_bytes());
        declared_too_long.extend_from_slice(&[1, 2]);
        assert!(decode(&sealed_body(&declared_too_long)).is_none());
    }

    #[test]
    fn a_length_that_overflows_is_refused() {
        let mut too_wide = vec![0x80; 9];
        too_wide.push(0x02);
        too_wide.extend_from_slice(&0_u64.to_le_bytes());
        too_wide.extend_from_slice(&0_u64.to_le_bytes());
        assert!(decode(&sealed_body(&too_wide)).is_none());
        let mut endless = vec![0x80; 9];
        endless.push(0x80);
        endless.push(0x00);
        assert!(decode(&sealed_body(&endless)).is_none());
        assert_eq!(fallback("varint", &endless, "init".to_owned()), "init");
    }

    #[test]
    fn a_value_that_does_not_read_falls_back() {
        let date = Date::new(2000, 1, 1).unwrap();
        let time = Time::new(1, 2).unwrap();
        let moment = Moment::Time(time);
        let place = Coordinate::new(0.0, 0.0).unwrap();
        assert_eq!(fallback("str", &[1, 0xff], "init".to_owned()), "init");
        assert_eq!(fallback("str-cut", &[5, b'a'], String::new()), "");
        assert_eq!(fallback("u32-short", &[1, 2, 3], 7_u32), 7);
        assert!(!fallback("bool-bad", &[2], false));
        assert_eq!(fallback("opt-bad", &[2], Some(9_u8)), Some(9));
        assert_eq!(fallback("opt-cut", &[1], Some(9_u8)), Some(9));
        assert_eq!(fallback("vec-short", &[3, 1, 2], vec![9_u8]), vec![9_u8]);
        assert_eq!(fallback("trailing", &[7, 8], 9_u8), 9);
        assert_eq!(fallback("vec-trailing", &[1, 7, 0], vec![9_u8]), vec![9_u8]);
        assert_eq!(fallback("moment-bad", &[2], moment), moment);
        assert_eq!(fallback("moment-time", &[1, 24, 0], moment), moment);
        let mut bad_date = Vec::new();
        bad_date.extend_from_slice(&2026_u16.to_le_bytes());
        bad_date.extend_from_slice(&[2, 30]);
        assert_eq!(fallback("date", &bad_date, date), date);
        assert_eq!(fallback("time", &[24, 0], time), time);
        let mut bad_place = Vec::new();
        bad_place.extend_from_slice(&91.0_f64.to_le_bytes());
        bad_place.extend_from_slice(&0.0_f64.to_le_bytes());
        assert_eq!(fallback("place", &bad_place, place), place);
        assert_eq!(
            fallback("vec-huge", &[0xff, 0xff, 0xff, 0xff, 0x0f], vec![9_u8]),
            vec![9_u8]
        );
        let wrong_shape = restore("shape", shape_of::<u8>() ^ 1, &[7], 9_u8);
        assert_eq!(wrong_shape, 9);
    }

    #[test]
    fn a_name_asked_for_while_it_is_read_is_one_signal() {
        let body = entry_body("x", shape_of::<Vec<Reentry>>(), &[2, 1]);
        let guard = Guard::start(Some(&sealed_body(&body)));
        let outer = kept("x", Vec::<Reentry>::new());
        let inner = ASKED
            .with_borrow_mut(Option::take)
            .expect("asked while reading");
        assert_eq!(outer.get(), [Reentry(2)]);
        inner.set(vec![Reentry(3)]);
        assert_eq!(outer.get(), [Reentry(3)]);
        let bytes = snapshot();
        drop(guard);
        let _guard = Guard::start(Some(&bytes));
        assert_eq!(kept("x", Vec::<Reentry>::new()).get(), [Reentry(3)]);
    }

    #[test]
    fn a_value_read_while_its_app_closes_does_not_reach_the_next_one() {
        let body = entry_body("x", shape_of::<Vec<Reentry>>(), &[2, 4]);
        let guard = Guard::start(Some(&sealed_body(&body)));
        RUNNING.with_borrow_mut(|slot| *slot = Some(guard));
        let orphan = kept("x", vec![Reentry(6)]);
        assert_eq!(orphan.get(), [Reentry(6)]);
        assert_eq!(kept("x", Vec::<Reentry>::new()).get(), [Reentry(5)]);
        drop(RUNNING.with_borrow_mut(Option::take));
    }

    #[test]
    fn random_values_behind_the_seal_never_panic() {
        let mut state = 0x9e37_79b9_7f4a_7c15_u64;
        for _ in 0..1000 {
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1);
            let first = usize::try_from((state >> 33) % 48).expect("small");
            let mut value = Vec::new();
            for _ in 0..first {
                state = state
                    .wrapping_mul(6_364_136_223_846_793_005)
                    .wrapping_add(1);
                value.push(u8::try_from((state >> 33) & 0xff).expect("a byte"));
            }
            let body = entry_body("fuzz-bool", shape_of::<bool>(), &value);
            let bytes = sealed_body(&body);
            let guard = Guard::start(Some(&bytes));
            let _ = kept("fuzz-bool", false).get();
            drop(guard);

            let body = entry_body("fuzz-string", shape_of::<String>(), &value);
            let bytes = sealed_body(&body);
            let guard = Guard::start(Some(&bytes));
            let _ = kept("fuzz-string", String::new()).get();
            drop(guard);

            let body = entry_body("fuzz-vec", shape_of::<Vec<u64>>(), &value);
            let bytes = sealed_body(&body);
            let guard = Guard::start(Some(&bytes));
            let _ = kept("fuzz-vec", Vec::<u64>::new()).get();
            drop(guard);

            let body = entry_body("fuzz-option", shape_of::<Option<(u8, String)>>(), &value);
            let bytes = sealed_body(&body);
            let guard = Guard::start(Some(&bytes));
            let _ = kept("fuzz-option", None::<(u8, String)>).get();
            drop(guard);
        }
    }
}
