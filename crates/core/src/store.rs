//! Values that outlive the core: named signals written to bytes and read back.
//!
//! A kept signal belongs to the store from its first call, not to the page that
//! asked for it. The bytes are versioned, checked and never trusted: damaged
//! input leaves the initial value in place for that name and nothing else.

use std::any::{Any, type_name};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

use crate::Signal;

/// What every saved message starts with.
const MAGIC: &[u8; 4] = b"FRXK";
/// The version of the bytes this build writes and understands.
const VERSION: u8 = 1;
/// A length from untrusted bytes cannot make a decoder allocate or loop past
/// this; an app state larger than a million elements is not a mobile state.
const MAX_ITEMS: usize = 1 << 20;

/// A value that can be written to saved bytes and read back.
///
/// Implemented for `bool`, every integer, `f64`, `String`, `()`, `Option`,
/// `Vec` and tuples up to twelve, and for the app's own structs and enums with
/// `kept!`.
pub trait Kept: Sized + 'static {
    /// The fewest bytes an encoded value of this type can take.
    const MIN_BYTES: usize = 0;

    /// Writes the value at the end of `out`.
    fn write(&self, out: &mut Vec<u8>);

    /// Reads a value from `input`, leaving the rest for what comes after it.
    fn read(input: &mut CodecInput<'_>) -> Option<Self>;
}

/// The cursor [`Kept::read`] consumes.
pub struct CodecInput<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl<'a> CodecInput<'a> {
    fn new(bytes: &'a [u8]) -> Self {
        Self { bytes, at: 0 }
    }

    fn remaining(&self) -> usize {
        self.bytes.len() - self.at
    }

    fn is_empty(&self) -> bool {
        self.at == self.bytes.len()
    }

    fn read_u8(&mut self) -> Option<u8> {
        let byte = *self.bytes.get(self.at)?;
        self.at += 1;
        Some(byte)
    }

    fn take(&mut self, length: usize) -> Option<&'a [u8]> {
        let end = self.at.checked_add(length)?;
        let bytes = self.bytes.get(self.at..end)?;
        self.at = end;
        Some(bytes)
    }

    fn read_len(&mut self) -> Option<usize> {
        let mut result = 0_u64;
        let mut shift = 0_u32;
        loop {
            let byte = self.read_u8()?;
            let bits = u64::from(byte & 0x7f);
            if shift == 63 && bits > 1 {
                return None;
            }
            result |= bits << shift;
            if byte & 0x80 == 0 {
                return usize::try_from(result).ok();
            }
            if shift == 63 {
                return None;
            }
            shift += 7;
        }
    }

    fn read_bytes(&mut self) -> Option<&'a [u8]> {
        let length = self.read_len()?;
        self.take(length)
    }
}

/// Writes a length as a base-128 varint.
#[doc(hidden)]
pub fn write_len(out: &mut Vec<u8>, mut length: usize) {
    loop {
        let byte = u8::try_from(length & 0x7f).expect("seven bits fit in a byte");
        length >>= 7;
        if length == 0 {
            out.push(byte);
            return;
        }
        out.push(byte | 0x80);
    }
}

/// A string with its length in front, read from `input`.
#[doc(hidden)]
pub fn read_string(input: &mut CodecInput<'_>) -> Option<String> {
    let bytes = input.read_bytes()?;
    std::str::from_utf8(bytes).ok().map(str::to_owned)
}

macro_rules! integers {
    ($($type:ty),+ $(,)?) => {$(
        impl Kept for $type {
            const MIN_BYTES: usize = size_of::<$type>();

            fn write(&self, out: &mut Vec<u8>) {
                out.extend_from_slice(&self.to_le_bytes());
            }

            fn read(input: &mut CodecInput<'_>) -> Option<Self> {
                let mut buffer = [0_u8; size_of::<$type>()];
                buffer.copy_from_slice(input.take(size_of::<$type>())?);
                Some(<$type>::from_le_bytes(buffer))
            }
        }
    )+};
}

integers!(u8, u16, u32, u64, u128, i8, i16, i32, i64, i128);

impl Kept for usize {
    const MIN_BYTES: usize = 8;

    fn write(&self, out: &mut Vec<u8>) {
        out.extend_from_slice(&u64::try_from(*self).unwrap_or(u64::MAX).to_le_bytes());
    }

    fn read(input: &mut CodecInput<'_>) -> Option<Self> {
        let mut buffer = [0_u8; 8];
        buffer.copy_from_slice(input.take(8)?);
        usize::try_from(u64::from_le_bytes(buffer)).ok()
    }
}

impl Kept for isize {
    const MIN_BYTES: usize = 8;

    fn write(&self, out: &mut Vec<u8>) {
        out.extend_from_slice(&(*self as i64).to_le_bytes());
    }

    fn read(input: &mut CodecInput<'_>) -> Option<Self> {
        let mut buffer = [0_u8; 8];
        buffer.copy_from_slice(input.take(8)?);
        isize::try_from(i64::from_le_bytes(buffer)).ok()
    }
}

impl Kept for bool {
    const MIN_BYTES: usize = 1;

    fn write(&self, out: &mut Vec<u8>) {
        out.push(u8::from(*self));
    }

    fn read(input: &mut CodecInput<'_>) -> Option<Self> {
        match input.read_u8()? {
            0 => Some(false),
            1 => Some(true),
            _ => None,
        }
    }
}

impl Kept for f64 {
    const MIN_BYTES: usize = 8;

    fn write(&self, out: &mut Vec<u8>) {
        out.extend_from_slice(&self.to_bits().to_le_bytes());
    }

    fn read(input: &mut CodecInput<'_>) -> Option<Self> {
        let mut bytes = [0_u8; 8];
        bytes.copy_from_slice(input.take(8)?);
        Some(Self::from_bits(u64::from_le_bytes(bytes)))
    }
}

impl Kept for String {
    const MIN_BYTES: usize = 1;

    fn write(&self, out: &mut Vec<u8>) {
        write_len(out, self.len());
        out.extend_from_slice(self.as_bytes());
    }

    fn read(input: &mut CodecInput<'_>) -> Option<Self> {
        read_string(input)
    }
}

impl Kept for () {
    const MIN_BYTES: usize = 0;

    fn write(&self, _out: &mut Vec<u8>) {}

    fn read(_input: &mut CodecInput<'_>) -> Option<Self> {
        Some(())
    }
}

impl<T: Kept> Kept for Option<T> {
    const MIN_BYTES: usize = 1;

    fn write(&self, out: &mut Vec<u8>) {
        match self {
            None => out.push(0),
            Some(value) => {
                out.push(1);
                value.write(out);
            }
        }
    }

    fn read(input: &mut CodecInput<'_>) -> Option<Self> {
        match input.read_u8()? {
            0 => Some(None),
            1 => T::read(input).map(Some),
            _ => None,
        }
    }
}

impl<T: Kept> Kept for Vec<T> {
    const MIN_BYTES: usize = 1;

    fn write(&self, out: &mut Vec<u8>) {
        write_len(out, self.len());
        for value in self {
            value.write(out);
        }
    }

    fn read(input: &mut CodecInput<'_>) -> Option<Self> {
        let length = input.read_len()?;
        if length > MAX_ITEMS {
            return None;
        }
        if T::MIN_BYTES > 0 && length > input.remaining() / T::MIN_BYTES {
            return None;
        }
        let mut values = Vec::with_capacity(length);
        for _ in 0..length {
            values.push(T::read(input)?);
        }
        Some(values)
    }
}

macro_rules! tuple {
    ($($name:ident : $index:tt),+) => {
        impl<$($name: Kept),+> Kept for ($($name,)+) {
            const MIN_BYTES: usize = 0 $(+ <$name as Kept>::MIN_BYTES)+;

            fn write(&self, out: &mut Vec<u8>) {
                $( self.$index.write(out); )+
            }

            fn read(input: &mut CodecInput<'_>) -> Option<Self> {
                Some(($(<$name as Kept>::read(input)?,)+))
            }
        }
    };
}

tuple!(A:0);
tuple!(A:0, B:1);
tuple!(A:0, B:1, C:2);
tuple!(A:0, B:1, C:2, D:3);
tuple!(A:0, B:1, C:2, D:3, E:4);
tuple!(A:0, B:1, C:2, D:3, E:4, F:5);
tuple!(A:0, B:1, C:2, D:3, E:4, F:5, G:6);
tuple!(A:0, B:1, C:2, D:3, E:4, F:5, G:6, H:7);
tuple!(A:0, B:1, C:2, D:3, E:4, F:5, G:6, H:7, I:8);
tuple!(A:0, B:1, C:2, D:3, E:4, F:5, G:6, H:7, I:8, J:9);
tuple!(A:0, B:1, C:2, D:3, E:4, F:5, G:6, H:7, I:8, J:9, K:10);
tuple!(A:0, B:1, C:2, D:3, E:4, F:5, G:6, H:7, I:8, J:9, K:10, L:11);

type Writer = Box<dyn Fn(&mut Vec<u8>)>;

struct Entry {
    type_name: &'static str,
    handle: Rc<dyn Any>,
    write: Writer,
}

impl Entry {
    fn new<T: Kept>(signal: Signal<T>) -> Self {
        let write = {
            let signal = signal.clone();
            move |out: &mut Vec<u8>| signal.with(|value| value.write(out))
        };
        Self {
            type_name: type_name::<T>(),
            handle: Rc::new(signal),
            write: Box::new(write),
        }
    }

    fn signal<T: Kept>(&self) -> Option<Signal<T>> {
        self.handle.downcast_ref::<Signal<T>>().cloned()
    }
}

struct RawEntry {
    type_name: String,
    value: Vec<u8>,
}

#[derive(Default)]
struct Store {
    entries: BTreeMap<String, Entry>,
    pending: BTreeMap<String, RawEntry>,
}

thread_local! {
    static STORE: RefCell<Store> = RefCell::new(Store::default());
}

/// The signal named `name`, created with `initial` the first time it is asked
/// for and shared by every later caller with the same type.
///
/// The store owns the signal: dismissing the page that asked does not lose the
/// value, and asking again gives the same signal back. A name that repeats per
/// item includes the item's key, for example `format!("note/{id}/draft")`.
///
/// # Panics
///
/// When `name` was already asked for with another type. The message names the
/// name and both types.
pub fn kept<T: Kept>(name: &str, initial: T) -> Signal<T> {
    STORE.with_borrow_mut(|store| {
        if let Some(entry) = store.entries.get(name) {
            if let Some(signal) = entry.signal::<T>() {
                return signal;
            }
            let first = entry.type_name;
            let second = type_name::<T>();
            panic!("kept({name:?}) was first asked for as {first} and now as {second}");
        }
        let mut value = initial;
        if let Some(raw) = store.pending.remove(name)
            && raw.type_name == type_name::<T>()
        {
            let mut input = CodecInput::new(&raw.value);
            if let Some(decoded) = T::read(&mut input)
                && input.is_empty()
            {
                value = decoded;
            }
        }
        let signal = Signal::new(value);
        let entry = Entry::new(signal.clone());
        store.entries.insert(name.to_owned(), entry);
        signal
    })
}

/// Lets a name go: it is no longer saved, and the next [`kept`] with that name
/// starts again from its initial value.
///
/// Signals already handed out stay usable, but are no longer kept.
pub fn forget(name: &str) {
    STORE.with_borrow_mut(|store| {
        store.entries.remove(name);
        store.pending.remove(name);
    });
}

/// Replaces the store with the entries in `bytes`, for a core starting from a
/// saved state. Unknown, damaged and stale entries are ignored as they are
/// asked for, and are not written again.
#[doc(hidden)]
pub fn restore(bytes: &[u8]) {
    let pending = decode_envelope(bytes);
    STORE.with_borrow_mut(|store| {
        store.entries.clear();
        store.pending = pending;
    });
}

/// Writes every name asked for in this core, and only those.
#[doc(hidden)]
pub fn snapshot() -> Vec<u8> {
    STORE.with_borrow(|store| encode_envelope(&store.entries))
}

fn encode_envelope(entries: &BTreeMap<String, Entry>) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(MAGIC);
    out.push(VERSION);
    write_len(&mut out, entries.len());
    for (name, entry) in entries {
        let mut value = Vec::new();
        (entry.write)(&mut value);
        let mut body = Vec::new();
        write_len(&mut body, name.len());
        body.extend_from_slice(name.as_bytes());
        write_len(&mut body, entry.type_name.len());
        body.extend_from_slice(entry.type_name.as_bytes());
        write_len(&mut body, value.len());
        body.extend_from_slice(&value);
        write_len(&mut out, body.len());
        out.extend_from_slice(&body);
    }
    out
}

fn decode_envelope(bytes: &[u8]) -> BTreeMap<String, RawEntry> {
    let mut pending = BTreeMap::new();
    let Some(rest) = bytes.strip_prefix(MAGIC) else {
        return pending;
    };
    let mut input = CodecInput::new(rest);
    if input.read_u8() != Some(VERSION) {
        return pending;
    }
    let Some(count) = input.read_len() else {
        return pending;
    };
    if count > MAX_ITEMS || count > input.remaining() {
        return pending;
    }
    for _ in 0..count {
        let Some(body) = input.read_bytes() else {
            break;
        };
        let mut entry = CodecInput::new(body);
        let (Some(name), Some(type_name), Some(value)) = (
            read_string(&mut entry),
            read_string(&mut entry),
            entry.read_bytes(),
        ) else {
            continue;
        };
        if entry.is_empty() {
            pending.insert(
                name,
                RawEntry {
                    type_name,
                    value: value.to_owned(),
                },
            );
        }
    }
    pending
}

#[cfg(test)]
mod tests {
    use super::{MAGIC, VERSION, kept, restore, snapshot};

    #[test]
    fn a_name_belongs_to_the_store_after_its_handle_is_dropped() {
        let first = kept("kept-dropped", String::new());
        first.set("half written".into());
        drop(first);
        let second = kept("kept-dropped", String::new());
        assert_eq!(second.get(), "half written");
        second.set("finished".into());
        restore(&snapshot());
        let third = kept("kept-dropped", String::new());
        assert_eq!(third.get(), "finished");
        restore(&[]);
    }

    #[test]
    fn every_primitive_and_composite_survives() {
        kept("kept-bool", false).set(true);
        kept("kept-u8", 0_u8).set(u8::MAX);
        kept("kept-i128", 0_i128).set(i128::MIN);
        kept("kept-f64", 0.0).update(|value| *value = -0.0);
        kept("kept-string", String::new()).set("ciao, 世界".into());
        kept("kept-option-some", None::<u32>).set(Some(7));
        kept("kept-option-none", Some(7_u32)).set(None);
        kept("kept-vec", Vec::<u16>::new()).set(vec![1, 2, 65_535]);
        kept("kept-tuple", (0_u8, String::new())).set((9, "nine".into()));
        let bytes = snapshot();
        restore(&bytes);
        assert!(kept("kept-bool", false).get());
        assert_eq!(kept("kept-u8", 0_u8).get(), u8::MAX);
        assert_eq!(kept("kept-i128", 0_i128).get(), i128::MIN);
        assert_eq!(kept("kept-f64", 0.0).get().to_bits(), (-0.0_f64).to_bits());
        assert_eq!(kept("kept-string", String::new()).get(), "ciao, 世界");
        assert_eq!(kept("kept-option-some", None::<u32>).get(), Some(7));
        assert_eq!(kept("kept-option-none", Some(7_u32)).get(), None);
        assert_eq!(kept("kept-vec", Vec::<u16>::new()).get(), [1, 2, 65_535]);
        assert_eq!(
            kept("kept-tuple", (0_u8, String::new())).get(),
            (9, "nine".into())
        );
        restore(&[]);
    }

    #[test]
    fn nan_survives_without_panicking() {
        let nan = f64::from_bits(0x7ff8_0000_0000_1234);
        let signal = kept("kept-nan", 0.0_f64);
        signal.set(nan);
        let bytes = snapshot();
        restore(&bytes);
        let restored = kept("kept-nan", 0.0_f64);
        assert_eq!(restored.get().to_bits(), nan.to_bits());
        restore(&[]);
    }

    #[test]
    fn a_changed_type_uses_the_initial_value_only_for_that_name() {
        kept("kept-changed", 7_u32);
        kept("kept-intact", "here".to_owned());
        let bytes = snapshot();
        restore(&bytes);
        let changed = kept("kept-changed", "fallback".to_owned());
        let intact = kept("kept-intact", String::new());
        assert_eq!(changed.get(), "fallback");
        assert_eq!(intact.get(), "here");
        let rewritten = snapshot();
        restore(&rewritten);
        assert_eq!(kept("kept-changed", String::new()).get(), "fallback");
        restore(&[]);
    }

    #[test]
    fn a_name_nobody_asks_for_is_not_saved_again() {
        kept("kept-old", 1_u32);
        let bytes = snapshot();
        restore(&bytes);
        kept("kept-new", 2_u32);
        let rewritten = snapshot();
        restore(&rewritten);
        assert_eq!(kept("kept-old", 99_u32).get(), 99);
        assert_eq!(kept("kept-new", 0_u32).get(), 2);
        restore(&[]);
    }

    #[test]
    fn damaged_and_truncated_bytes_never_panic() {
        kept("kept-whole", "whole".to_owned());
        kept("kept-damaged", "value".to_owned());
        let bytes = snapshot();
        for length in 0..=bytes.len() {
            restore(&bytes[..length]);
            let whole = kept("kept-whole", "initial".to_owned()).get();
            let damaged = kept("kept-damaged", "damaged-initial".to_owned()).get();
            assert!(whole == "whole" || whole == "initial", "{length}: {whole}");
            assert!(
                damaged == "value" || damaged == "damaged-initial",
                "{length}: {damaged}"
            );
        }
        for seed in [0_u8, 0xff, 0x80, 0x7f] {
            restore(&[seed; 64]);
            assert_eq!(kept("kept-whole", "initial".to_owned()).get(), "initial");
        }
        restore(&[]);
    }

    #[test]
    fn every_changed_byte_is_harmless_and_leaves_other_names_where_it_can() {
        kept("kept-a", String::new()).set("AAAAAAAAAAAAAAAA".into());
        kept("kept-b", String::new()).set("BBBBBBBBBBBBBBBB".into());
        kept("kept-c", String::new()).set("CCCCCCCCCCCCCCCC".into());
        let bytes = snapshot();
        let at = bytes
            .windows(16)
            .position(|window| window == [b'A'; 16])
            .expect("the value is in the bytes");
        let end = at + 16;
        for index in 0..bytes.len() {
            let mut changed = bytes.clone();
            changed[index] ^= 0xff;
            restore(&changed);
            let a = kept("kept-a", "a-initial".to_owned());
            let b = kept("kept-b", "b-initial".to_owned());
            let c = kept("kept-c", "c-initial".to_owned());
            assert!(
                ["AAAAAAAAAAAAAAAA", "a-initial"].contains(&a.get().as_str()),
                "byte {index}: {:?}",
                a.get()
            );
            if (at..end).contains(&index) {
                assert_eq!(b.get(), "BBBBBBBBBBBBBBBB", "byte {index}");
                assert_eq!(c.get(), "CCCCCCCCCCCCCCCC", "byte {index}");
            }
        }
        restore(&[]);
    }

    #[test]
    fn every_integer_type_survives_its_extremes() {
        kept("int-u8", 1_u8).set(u8::MAX);
        kept("int-u16", 1_u16).set(u16::MAX);
        kept("int-u32", 1_u32).set(u32::MAX);
        kept("int-u64", 1_u64).set(u64::MAX);
        kept("int-u128", 1_u128).set(u128::MAX);
        kept("int-usize", 1_usize).set(usize::MAX);
        kept("int-i8", 1_i8).set(i8::MIN);
        kept("int-i16", 1_i16).set(i16::MAX);
        kept("int-i32", 1_i32).set(i32::MIN);
        kept("int-i64", 1_i64).set(i64::MAX);
        kept("int-i128", 1_i128).set(i128::MIN);
        kept("int-isize", 1_isize).set(isize::MIN);
        let bytes = snapshot();
        restore(&bytes);
        assert_eq!(kept("int-u8", 0_u8).get(), u8::MAX);
        assert_eq!(kept("int-u16", 0_u16).get(), u16::MAX);
        assert_eq!(kept("int-u32", 0_u32).get(), u32::MAX);
        assert_eq!(kept("int-u64", 0_u64).get(), u64::MAX);
        assert_eq!(kept("int-u128", 0_u128).get(), u128::MAX);
        assert_eq!(kept("int-usize", 0_usize).get(), usize::MAX);
        assert_eq!(kept("int-i8", 0_i8).get(), i8::MIN);
        assert_eq!(kept("int-i16", 0_i16).get(), i16::MAX);
        assert_eq!(kept("int-i32", 0_i32).get(), i32::MIN);
        assert_eq!(kept("int-i64", 0_i64).get(), i64::MAX);
        assert_eq!(kept("int-i128", 0_i128).get(), i128::MIN);
        assert_eq!(kept("int-isize", 0_isize).get(), isize::MIN);
        restore(&[]);
    }

    #[test]
    fn arbitrary_bytes_never_panic() {
        let mut state = 0x9e37_79b9_7f4a_7c15_u64;
        for _ in 0..300 {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            let length = usize::try_from(state % 128).expect("small");
            let mut bytes = Vec::with_capacity(length);
            for _ in 0..length {
                state ^= state << 13;
                state ^= state >> 7;
                state ^= state << 17;
                bytes.push(u8::try_from(state & 0xff).expect("a byte"));
            }
            restore(&bytes);
            let _ = kept("fuzz-bool", false).get();
            let _ = kept("fuzz-string", String::new()).get();
            let _ = kept("fuzz-vec", Vec::<u64>::new()).get();
            let _ = kept("fuzz-option", None::<(u8, String)>).get();
        }
        restore(&[]);
    }

    #[test]
    fn the_documents_warn_that_saved_bytes_are_clear_text() {
        let spec = include_str!("../../../docs/spec/state-and-threads.md");
        let readme = include_str!("../../../README.md");
        for text in [spec, readme] {
            assert!(text.contains("in the clear"));
            assert!(text.contains("credential store"));
        }
    }

    #[test]
    fn a_message_from_another_version_is_ignored() {
        kept("versioned", 7_u32);
        let mut bytes = snapshot();
        bytes[4] = VERSION + 1;
        restore(&bytes);
        assert_eq!(kept("versioned", 0_u32).get(), 0);
        restore(&[]);
    }

    #[test]
    fn a_message_carries_its_magic_and_version() {
        let bytes = snapshot();
        assert_eq!(&bytes[..4], MAGIC);
        assert_eq!(bytes[4], VERSION);
    }

    #[test]
    fn forgetting_lets_a_name_start_over() {
        let signal = kept("kept-forgotten", 1_u32);
        signal.set(10);
        super::forget("kept-forgotten");
        drop(signal);
        assert_eq!(kept("kept-forgotten", 1_u32).get(), 1);
        restore(&[]);
    }

    #[test]
    fn a_signal_can_be_handed_back_as_the_same_handle() {
        let first = kept("kept-same", 1_u32);
        let second = kept("kept-same", 999_u32);
        second.set(5);
        assert_eq!(first.get(), 5);
        restore(&[]);
    }

    #[test]
    fn two_types_for_one_name_name_both_types() {
        let _ = kept("kept-two-types", 1_u8);
        let panic = std::panic::catch_unwind(|| kept("kept-two-types", String::new()))
            .expect_err("the second type panics");
        let message = panic.downcast_ref::<String>().map_or("", String::as_str);
        assert!(message.contains("kept-two-types"), "{message}");
        assert!(
            message.contains("u8") && message.contains("String"),
            "{message}"
        );
        restore(&[]);
    }
}
