//! Values that outlive the core: named signals written to bytes and read back.
//!
//! A kept signal belongs to the store from its first call, not to the page that
//! asked for it. The bytes are versioned, checked and never trusted: damaged
//! input leaves the initial value in place for that name and nothing else.

use std::any::{Any, type_name};
use std::cell::RefCell;
use std::collections::BTreeMap;

use crate::Signal;

/// What every saved message starts with.
const MAGIC: &[u8; 4] = b"FRXK";
/// The version of the bytes this build writes and understands.
const VERSION: u8 = 1;
/// Starts every framed entry, so one damaged entry can be skipped.
const ENTRY: &[u8; 4] = b"FRXE";
/// A collection in untrusted bytes cannot hold more elements than this.
const MAX_ITEMS: usize = 1 << 20;
/// How many elements of a collection may consume no bytes at all. Without a
/// bound, a tiny message asking for a huge `Vec<()>` would loop long.
const MAX_FREE_ITEMS: usize = 1 << 12;

/// A value that can be written to saved bytes and read back.
///
/// Implemented for `bool`, every integer, `f64`, `String`, `()`, `Option`,
/// `Vec` and tuples up to twelve, and for the app's own structs and enums with
/// `kept!`. A type `kept!` cannot express may implement this trait by hand:
/// write and read its bytes with [`CodecInput`], and describe the same shape
/// with [`Shape`] as the type it replaces. The shape is part of the saved
/// bytes; changing it makes old bytes take the initial value.
pub trait Kept: Sized + 'static {
    /// Writes the value at the end of `out`.
    fn write(&self, out: &mut Vec<u8>);

    /// Reads a value from the front of `input`, or `None` if the bytes do not
    /// encode one.
    fn read(input: &mut CodecInput<'_>) -> Option<Self>;

    /// Describes this type's shape, so a changed layout is detected.
    ///
    /// A struct or enum calls [`Shape::user`] with its type name, its fields or
    /// variants in order, and the shape of every field. A type that contains
    /// itself ends inside [`Shape::user`], where it is written as its name only.
    fn shape(shape: &mut Shape);
}

/// The hash of a type's shape, as saved with each entry.
///
/// Built from tokens so no two different descriptions can hash the same stream
/// without also colliding on the 128-bit FNV-1a hash.
pub struct Shape {
    hash: u128,
    open: Vec<&'static str>,
}

const FNV_OFFSET: u128 = 0x6c62_272e_07bb_0142_62b8_2175_6295_c58d;
const FNV_PRIME: u128 = 0x0000_0000_0100_0000_0000_0000_0000_013b;

impl Shape {
    fn new() -> Self {
        Self {
            hash: FNV_OFFSET,
            open: Vec::new(),
        }
    }

    fn byte(&mut self, byte: u8) {
        self.hash ^= u128::from(byte);
        self.hash = self.hash.wrapping_mul(FNV_PRIME);
    }

    fn text(&mut self, tag: u8, text: &str) {
        self.byte(tag);
        for byte in u128::try_from(text.len())
            .expect("a length fits")
            .to_le_bytes()
        {
            self.byte(byte);
        }
        for &byte in text.as_bytes() {
            self.byte(byte);
        }
    }

    /// Describes a user-defined type with `name` and its body.
    ///
    /// If `name` is already being described, only its name is written, so a
    /// recursive type ends.
    pub fn user(&mut self, name: &'static str, body: impl FnOnce(&mut Shape)) {
        if self.open.contains(&name) {
            self.text(3, name);
            return;
        }
        self.text(1, name);
        self.open.push(name);
        body(self);
        self.open.pop();
        self.text(2, "");
    }

    /// Describes one named struct field or variant field.
    pub fn field(&mut self, name: &str) {
        self.text(4, name);
    }

    /// Describes one enum variant.
    pub fn variant(&mut self, name: &str) {
        self.text(5, name);
    }

    /// Describes a primitive or a container.
    pub fn leaf(&mut self, name: &str) {
        self.text(6, name);
    }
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

    /// Whether every byte has been consumed.
    pub fn is_empty(&self) -> bool {
        self.at == self.bytes.len()
    }

    /// Reads one byte, or `None` at the end.
    pub fn read_u8(&mut self) -> Option<u8> {
        let byte = *self.bytes.get(self.at)?;
        self.at += 1;
        Some(byte)
    }

    /// Consumes `length` bytes, or `None` if fewer remain.
    pub fn take(&mut self, length: usize) -> Option<&'a [u8]> {
        let end = self.at.checked_add(length)?;
        let bytes = self.bytes.get(self.at..end)?;
        self.at = end;
        Some(bytes)
    }

    /// Reads a base-128 varint length, rejecting overflow.
    pub fn read_len(&mut self) -> Option<usize> {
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

    /// Reads a length-prefixed slice of bytes.
    pub fn read_bytes(&mut self) -> Option<&'a [u8]> {
        let length = self.read_len()?;
        self.take(length)
    }

    /// Reads a length-prefixed UTF-8 string, borrowed from the input.
    pub fn read_str(&mut self) -> Option<&'a str> {
        std::str::from_utf8(self.read_bytes()?).ok()
    }

    /// Reads a length-prefixed UTF-8 string as an owned `String`.
    pub fn read_string(&mut self) -> Option<String> {
        self.read_str().map(str::to_owned)
    }
}

/// Writes a length as a base-128 varint.
pub fn write_len(out: &mut Vec<u8>, mut length: usize) {
    loop {
        let byte = length.to_le_bytes()[0] & 0x7f;
        length >>= 7;
        if length == 0 {
            out.push(byte);
            return;
        }
        out.push(byte | 0x80);
    }
}

/// Writes a string with its length in front.
pub fn write_str(out: &mut Vec<u8>, text: &str) {
    write_len(out, text.len());
    out.extend_from_slice(text.as_bytes());
}

macro_rules! integers {
    ($($type:ty),+ $(,)?) => {$(
        impl Kept for $type {
            fn write(&self, out: &mut Vec<u8>) {
                out.extend_from_slice(&self.to_le_bytes());
            }

            fn read(input: &mut CodecInput<'_>) -> Option<Self> {
                let mut buffer = [0_u8; size_of::<$type>()];
                buffer.copy_from_slice(input.take(size_of::<$type>())?);
                Some(<$type>::from_le_bytes(buffer))
            }

            fn shape(shape: &mut Shape) {
                shape.leaf(::core::stringify!($type));
            }
        }
    )+};
}

integers!(u8, u16, u32, u64, u128, i8, i16, i32, i64, i128);

impl Kept for usize {
    fn write(&self, out: &mut Vec<u8>) {
        out.extend_from_slice(&u64::try_from(*self).unwrap_or(u64::MAX).to_le_bytes());
    }

    fn read(input: &mut CodecInput<'_>) -> Option<Self> {
        let mut buffer = [0_u8; 8];
        buffer.copy_from_slice(input.take(8)?);
        usize::try_from(u64::from_le_bytes(buffer)).ok()
    }

    fn shape(shape: &mut Shape) {
        shape.leaf("usize");
    }
}

impl Kept for isize {
    fn write(&self, out: &mut Vec<u8>) {
        out.extend_from_slice(&(*self as i64).to_le_bytes());
    }

    fn read(input: &mut CodecInput<'_>) -> Option<Self> {
        let mut buffer = [0_u8; 8];
        buffer.copy_from_slice(input.take(8)?);
        isize::try_from(i64::from_le_bytes(buffer)).ok()
    }

    fn shape(shape: &mut Shape) {
        shape.leaf("isize");
    }
}

impl Kept for bool {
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

    fn shape(shape: &mut Shape) {
        shape.leaf("bool");
    }
}

impl Kept for f64 {
    fn write(&self, out: &mut Vec<u8>) {
        out.extend_from_slice(&self.to_bits().to_le_bytes());
    }

    fn read(input: &mut CodecInput<'_>) -> Option<Self> {
        let mut bytes = [0_u8; 8];
        bytes.copy_from_slice(input.take(8)?);
        Some(Self::from_bits(u64::from_le_bytes(bytes)))
    }

    fn shape(shape: &mut Shape) {
        shape.leaf("f64");
    }
}

impl Kept for String {
    fn write(&self, out: &mut Vec<u8>) {
        write_str(out, self);
    }

    fn read(input: &mut CodecInput<'_>) -> Option<Self> {
        input.read_string()
    }

    fn shape(shape: &mut Shape) {
        shape.leaf("String");
    }
}

impl Kept for () {
    fn write(&self, _out: &mut Vec<u8>) {}

    fn read(_input: &mut CodecInput<'_>) -> Option<Self> {
        Some(())
    }

    fn shape(shape: &mut Shape) {
        shape.leaf("()");
    }
}

impl<T: Kept> Kept for Option<T> {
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

    fn shape(shape: &mut Shape) {
        shape.leaf("Option");
        T::shape(shape);
    }
}

impl<T: Kept> Kept for Vec<T> {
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
        let mut values = Vec::new();
        let mut free = 0;
        for _ in 0..length {
            let before = input.at;
            values.push(T::read(input)?);
            if input.at == before {
                free += 1;
                if free > MAX_FREE_ITEMS {
                    return None;
                }
            }
        }
        Some(values)
    }

    fn shape(shape: &mut Shape) {
        shape.leaf("Vec");
        T::shape(shape);
    }
}

macro_rules! tuple {
    ($arity:literal; $($name:ident : $index:tt),+) => {
        impl<$($name: Kept),+> Kept for ($($name,)+) {
            fn write(&self, out: &mut Vec<u8>) {
                $( self.$index.write(out); )+
            }

            fn read(input: &mut CodecInput<'_>) -> Option<Self> {
                Some(($(<$name as Kept>::read(input)?,)+))
            }

            fn shape(shape: &mut Shape) {
                shape.leaf(::core::concat!("tuple", $arity));
                $( <$name as Kept>::shape(shape); )+
            }
        }
    };
}

tuple!(1; A:0);
tuple!(2; A:0, B:1);
tuple!(3; A:0, B:1, C:2);
tuple!(4; A:0, B:1, C:2, D:3);
tuple!(5; A:0, B:1, C:2, D:3, E:4);
tuple!(6; A:0, B:1, C:2, D:3, E:4, F:5);
tuple!(7; A:0, B:1, C:2, D:3, E:4, F:5, G:6);
tuple!(8; A:0, B:1, C:2, D:3, E:4, F:5, G:6, H:7);
tuple!(9; A:0, B:1, C:2, D:3, E:4, F:5, G:6, H:7, I:8);
tuple!(10; A:0, B:1, C:2, D:3, E:4, F:5, G:6, H:7, I:8, J:9);
tuple!(11; A:0, B:1, C:2, D:3, E:4, F:5, G:6, H:7, I:8, J:9, K:10);
tuple!(12; A:0, B:1, C:2, D:3, E:4, F:5, G:6, H:7, I:8, J:9, K:10, L:11);

trait Entry: Any {
    fn write(&self, out: &mut Vec<u8>);
    fn as_any(&self) -> &dyn Any;
}

impl<T: Kept> Entry for Signal<T> {
    fn write(&self, out: &mut Vec<u8>) {
        self.with(|value| value.write(out));
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

struct Stored {
    shape: u128,
    type_name: &'static str,
    signal: Box<dyn Entry>,
}

struct RawEntry {
    shape: u128,
    value: Vec<u8>,
}

#[derive(Default)]
struct Store {
    entries: BTreeMap<String, Stored>,
    pending: BTreeMap<String, RawEntry>,
}

thread_local! {
    static STORE: RefCell<Store> = RefCell::new(Store::default());
}

fn shape_of<T: Kept>() -> u128 {
    let mut shape = Shape::new();
    T::shape(&mut shape);
    shape.hash
}

/// The signal named `name`, created with `initial` the first time it is asked
/// for and shared by every later caller with the same type.
///
/// The store owns the signal: dismissing the page that asked does not lose the
/// value, and asking again gives the same signal back. A name that repeats per
/// item includes the item's key, for example `format!("note/{id}/draft")`.
///
/// # Security
///
/// These bytes sit on disk in the clear. Do not keep passwords, tokens or other
/// secrets with `kept`: they belong in the system credential store, not in app
/// state.
///
/// # Panics
///
/// When `name` was already asked for with another type. The message names the
/// name and both types.
pub fn kept<T: Kept>(name: &str, initial: T) -> Signal<T> {
    STORE.with_borrow_mut(|store| {
        if let Some(entry) = store.entries.get(name) {
            if let Some(signal) = entry.signal.as_any().downcast_ref::<Signal<T>>() {
                return signal.clone();
            }
            panic!(
                "kept({name:?}) was first asked for as {} and now as {}",
                entry.type_name,
                type_name::<T>()
            );
        }
        let shape = shape_of::<T>();
        let mut value = initial;
        if let Some(raw) = store.pending.remove(name)
            && raw.shape == shape
        {
            let mut input = CodecInput::new(&raw.value);
            if let Some(decoded) = T::read(&mut input)
                && input.is_empty()
            {
                value = decoded;
            }
        }
        let signal = Signal::new(value);
        store.entries.insert(
            name.to_owned(),
            Stored {
                shape,
                type_name: type_name::<T>(),
                signal: Box::new(signal.clone()),
            },
        );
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

fn encode_envelope(entries: &BTreeMap<String, Stored>) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(MAGIC);
    out.push(VERSION);
    write_len(&mut out, entries.len());
    for (name, entry) in entries {
        let mut value = Vec::new();
        entry.signal.write(&mut value);
        let mut body = Vec::new();
        write_str(&mut body, name);
        body.extend_from_slice(&entry.shape.to_le_bytes());
        write_len(&mut body, value.len());
        body.extend_from_slice(&value);
        out.extend_from_slice(ENTRY);
        write_len(&mut out, body.len());
        out.extend_from_slice(&body);
    }
    out
}

struct NamedRaw {
    name: String,
    shape: u128,
    value: Vec<u8>,
}

fn decode_body(body: &[u8]) -> Option<NamedRaw> {
    let mut entry = CodecInput::new(body);
    let name = entry.read_string()?;
    let shape = u128::from_le_bytes(entry.take(16)?.try_into().ok()?);
    let value = entry.read_bytes()?;
    entry.is_empty().then(|| NamedRaw {
        name,
        shape,
        value: value.to_owned(),
    })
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
    if count > MAX_ITEMS || count > input.bytes.len() - input.at {
        return pending;
    }
    let mut rest = &rest[input.at..];
    for _ in 0..count {
        let Some(start) = rest.windows(ENTRY.len()).position(|window| window == ENTRY) else {
            break;
        };
        rest = &rest[start + ENTRY.len()..];
        let mut frame = CodecInput::new(rest);
        let Some(body_length) = frame.read_len() else {
            continue;
        };
        let Some(body) = frame.take(body_length) else {
            continue;
        };
        let Some(raw) = decode_body(body) else {
            continue;
        };
        pending.insert(
            raw.name,
            RawEntry {
                shape: raw.shape,
                value: raw.value,
            },
        );
        rest = &rest[frame.at..];
    }
    pending
}

#[cfg(test)]
mod tests {
    use super::{
        CodecInput, Kept, MAGIC, MAX_FREE_ITEMS, Shape, VERSION, kept, restore, shape_of, snapshot,
        write_len, write_str,
    };

    macro_rules! schema {
        ($name:ident, $user:literal, $($field:ident : $type:ty),*) => {
            #[derive(Clone, Debug, PartialEq)]
            struct $name { $($field: $type),* }

            impl Kept for $name {
                fn write(&self, out: &mut Vec<u8>) {
                    $(<$type as Kept>::write(&self.$field, out);)*
                }

                fn read(input: &mut CodecInput<'_>) -> Option<Self> {
                    Some(Self { $($field: <$type as Kept>::read(input)?),* })
                }

                fn shape(shape: &mut Shape) {
                    shape.user($user, |shape| {
                        $(shape.field(stringify!($field));
                          <$type as Kept>::shape(shape);)*
                    });
                }
            }
        };
    }

    schema!(Original, "app::Score", a: u32);
    schema!(RenamedField, "app::Score", x: u32);
    schema!(Added, "app::Score", a: u32, b: u32);
    schema!(ChangedType, "app::Score", a: i32);
    schema!(ChangedNested, "app::Score", a: Vec<u32>);
    schema!(ChangedNestedType, "app::Score", a: Vec<i32>);
    schema!(Ordered, "app::Score", a: u32, b: u32);
    schema!(Reordered, "app::Score", b: u32, a: u32);
    schema!(RenamedType, "app::Other", a: u32);

    macro_rules! variants {
        ($name:ident, $user:literal, $($variant:ident),+) => {
            #[derive(Clone, Debug, PartialEq)]
            enum $name { $($variant),+ }

            impl Kept for $name {
                fn write(&self, out: &mut Vec<u8>) {
                    match self { $(Self::$variant => write_str(out, stringify!($variant))),+ }
                }

                fn read(input: &mut CodecInput<'_>) -> Option<Self> {
                    let tag = input.read_str()?;
                    $(if tag == stringify!($variant) { return Some(Self::$variant); })+
                    None
                }

                fn shape(shape: &mut Shape) {
                    shape.user($user, |shape| {
                        $(shape.variant(stringify!($variant));)+
                    });
                }
            }
        };
    }

    variants!(EnumAB, "app::Mode", A, B);
    variants!(EnumBA, "app::Mode", B, A);
    variants!(EnumAC, "app::Mode", A, C);

    #[test]
    fn a_recursive_shape_ends() {
        schema!(TreeA, "app::Tree", children: Vec<TreeA>);
        let mut leaf = Shape::new();
        leaf.leaf("app::Tree");
        assert_ne!(shape_of::<TreeA>(), leaf.hash);
    }

    #[test]
    fn a_changed_shape_takes_the_initial_value_only_for_that_name() {
        assert_ne!(shape_of::<Original>(), shape_of::<RenamedField>());
        assert_ne!(shape_of::<Original>(), shape_of::<Added>());
        assert_ne!(shape_of::<Original>(), shape_of::<ChangedType>());
        assert_ne!(shape_of::<ChangedNested>(), shape_of::<ChangedNestedType>());
        assert_ne!(shape_of::<Ordered>(), shape_of::<Reordered>());
        assert_ne!(shape_of::<Original>(), shape_of::<RenamedType>());
        assert_ne!(shape_of::<EnumAB>(), shape_of::<EnumBA>());
        assert_ne!(shape_of::<EnumAB>(), shape_of::<EnumAC>());
        assert_eq!(shape_of::<Original>(), shape_of::<Original>());

        macro_rules! changed {
            ($name:literal, $before:expr, $after:expr) => {{
                kept($name, $before);
                kept("score-intact", "here".to_owned());
                let bytes = snapshot();
                restore(&bytes);
                assert_eq!(kept($name, $after).get(), $after);
                assert_eq!(kept("score-intact", String::new()).get(), "here");
                restore(&[]);
            }};
        }
        changed!("score-rename", Original { a: 7 }, RenamedField { x: 0 });
        changed!("score-add", Original { a: 7 }, Added { a: 0, b: 0 });
        changed!("score-type", Original { a: 7 }, ChangedType { a: 0 });
        changed!(
            "score-nested",
            ChangedNested { a: vec![7] },
            ChangedNestedType { a: vec![0] }
        );
        changed!(
            "score-order",
            Ordered { a: 7, b: 8 },
            Reordered { a: 0, b: 0 }
        );
        changed!("score-renamed", Original { a: 7 }, RenamedType { a: 0 });
        changed!("mode-reordered", EnumAB::A, EnumBA::A);
        changed!("mode-added", EnumAB::A, EnumAC::A);
    }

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

    macro_rules! same {
        ($name:literal, $initial:expr, $value:expr) => {{
            kept($name, $initial).set($value);
            let bytes = snapshot();
            restore(&bytes);
            assert_eq!(kept($name, $initial).get(), $value);
            restore(&[]);
        }};
    }

    #[test]
    fn every_primitive_and_composite_survives() {
        same!("kept-bool", false, true);
        same!("kept-u8", 0_u8, u8::MAX);
        same!("kept-i128", 0_i128, i128::MIN);
        same!("kept-string", String::new(), "ciao, 世界".to_owned());
        same!("kept-option-some", None::<u32>, Some(7));
        same!("kept-option-none", Some(7_u32), None);
        same!("kept-vec", Vec::<u16>::new(), vec![1, 2, 65_535]);
        same!("kept-tuple", (0_u8, String::new()), (9, "nine".to_owned()));
        kept("kept-f64", 0.0).update(|value| *value = -0.0);
        let bytes = snapshot();
        restore(&bytes);
        assert_eq!(kept("kept-f64", 0.0).get().to_bits(), (-0.0_f64).to_bits());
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
    fn every_changed_byte_is_harmless_and_leaves_other_entries_intact() {
        kept("kept-a", String::new()).set("AAAAAAAAAAAAAAAA".into());
        kept("kept-b", String::new()).set("BBBBBBBBBBBBBBBB".into());
        kept("kept-c", String::new()).set("CCCCCCCCCCCCCCCC".into());
        let bytes = snapshot();
        let mut starts: Vec<usize> = (0..bytes.len())
            .filter(|&at| bytes[at..].starts_with(super::ENTRY))
            .collect();
        assert_eq!(starts.len(), 3);
        starts.push(bytes.len());
        let names = ["kept-a", "kept-b", "kept-c"];
        let originals = ["AAAAAAAAAAAAAAAA", "BBBBBBBBBBBBBBBB", "CCCCCCCCCCCCCCCC"];
        for index in 0..bytes.len() {
            let mut changed = bytes.clone();
            changed[index] ^= 0xff;
            restore(&changed);
            let owner = (0..3).find(|&entry| (starts[entry]..starts[entry + 1]).contains(&index));
            for (which, (name, original)) in names.iter().zip(originals).enumerate() {
                let value = kept(name, "initial".to_owned()).get();
                assert!(
                    value == original || value == "initial",
                    "byte {index}: {name} became {value:?}"
                );
                if owner.is_some_and(|owner| owner != which) {
                    assert_eq!(value, original, "byte {index} changed {name}");
                }
            }
            for name in names {
                super::forget(name);
            }
        }
        restore(&[]);
    }

    fn prefixed(noise: &[u8]) -> Vec<u8> {
        let mut bytes = Vec::with_capacity(5 + noise.len());
        bytes.extend_from_slice(MAGIC);
        bytes.push(VERSION);
        bytes.extend_from_slice(noise);
        bytes
    }

    #[test]
    fn arbitrary_bytes_with_magic_and_version_never_panic() {
        let mut state = 0x9e37_79b9_7f4a_7c15_u64;
        let mut next = || {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            state
        };
        for round in 0..300 {
            let mut noise = Vec::new();
            if round % 2 == 0 {
                noise.push(u8::try_from(1 + next() % 4).expect("a count"));
            }
            for _ in 0..next() % 128 {
                noise.push(u8::try_from(next() & 0xff).expect("a byte"));
            }
            restore(&prefixed(&noise));
            let _ = kept("fuzz-bool", false).get();
            let _ = kept("fuzz-string", String::new()).get();
            let _ = kept("fuzz-vec", Vec::<u64>::new()).get();
            let _ = kept("fuzz-option", None::<(u8, String)>).get();
            let _ = kept("fuzz-free", Vec::<()>::new()).get();
        }
        for noise in [
            vec![0xff; 10],
            {
                let mut bytes = vec![1];
                bytes.extend_from_slice(super::ENTRY);
                write_len(&mut bytes, usize::MAX);
                bytes
            },
            {
                let mut bytes = vec![1];
                bytes.extend_from_slice(super::ENTRY);
                write_len(&mut bytes, 3);
                bytes.extend_from_slice(&[0xff, 0xff, 0xff]);
                bytes
            },
        ] {
            restore(&prefixed(&noise));
            assert_eq!(kept("fuzz-free", Vec::<()>::new()).get(), []);
        }
        restore(&[]);
    }

    fn forged<T: Kept>(name: &str, value: &[u8]) -> Vec<u8> {
        let mut body = Vec::new();
        write_str(&mut body, name);
        body.extend_from_slice(&shape_of::<T>().to_le_bytes());
        write_len(&mut body, value.len());
        body.extend_from_slice(value);
        let mut bytes = Vec::new();
        bytes.extend_from_slice(MAGIC);
        bytes.push(VERSION);
        write_len(&mut bytes, 1);
        bytes.extend_from_slice(super::ENTRY);
        write_len(&mut bytes, body.len());
        bytes.extend_from_slice(&body);
        bytes
    }

    #[test]
    fn a_count_never_allocates_or_loops_without_bytes() {
        let mut count = Vec::new();
        write_len(&mut count, MAX_FREE_ITEMS + 1);
        restore(&forged::<Vec<()>>("free", &count));
        assert_eq!(kept("free", Vec::<()>::new()).get(), Vec::<()>::new());
        restore(&[]);

        let mut value = Vec::new();
        write_len(&mut value, 1_000_000);
        restore(&forged::<Vec<u128>>("big", &value));
        assert_eq!(kept("big", Vec::<u128>::new()).get(), Vec::<u128>::new());
        restore(&[]);

        let mut value = Vec::new();
        write_len(&mut value, 3);
        restore(&forged::<Vec<()>>("three", &value));
        assert_eq!(kept("three", Vec::<()>::new()).get(), vec![(), (), ()]);
        restore(&[]);
    }

    #[test]
    fn every_integer_type_survives_its_extremes() {
        same!("int-u8", 0_u8, u8::MAX);
        same!("int-u16", 0_u16, u16::MAX);
        same!("int-u32", 0_u32, u32::MAX);
        same!("int-u64", 0_u64, u64::MAX);
        same!("int-u128", 0_u128, u128::MAX);
        same!("int-usize", 0_usize, usize::MAX);
        same!("int-i8", 0_i8, i8::MIN);
        same!("int-i16", 0_i16, i16::MAX);
        same!("int-i32", 0_i32, i32::MIN);
        same!("int-i64", 0_i64, i64::MAX);
        same!("int-i128", 0_i128, i128::MIN);
        same!("int-isize", 0_isize, isize::MIN);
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
        kept("magic-check", 1_u8);
        let bytes = snapshot();
        assert_eq!(&bytes[..4], MAGIC);
        assert_eq!(bytes[4], VERSION);
        restore(&[]);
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
