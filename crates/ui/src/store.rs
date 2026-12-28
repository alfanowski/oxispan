//! Named signals that outlive the core, and the bytes that carry them.
//!
//! The bytes are the app's private state, handed back by the system that kept
//! them. One seal covers the whole message: if it is wrong, nothing is restored.

use std::any::{Any, type_name};
use std::cell::RefCell;
use std::collections::BTreeMap;

use ferrux_core::{Signal, untracked};

use crate::codec::{Input, Kept, Out, Shape, read_str, write_len_bytes};
use crate::fingerprint::Hash;

const MAGIC: &[u8; 4] = b"FRXK";
const VERSION: u8 = 2;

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

struct Store {
    live: bool,
    values: BTreeMap<String, Value>,
}

thread_local! {
    static STORE: RefCell<Store> = const { RefCell::new(Store {
        live: false,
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

impl Guard {
    pub(crate) fn start(bytes: Option<&[u8]>) -> Self {
        let from_runtime = RESTORE.with_borrow_mut(Option::take);
        let bytes = bytes.map(<[u8]>::to_vec).or(from_runtime);
        STORE.with_borrow_mut(|store| {
            if store.live {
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
            store.values.clear();
            store.live = true;
        });
        if let Some(bytes) = bytes {
            let entries = decode(&bytes).unwrap_or_default();
            let old = STORE.with_borrow_mut(|store| {
                let values = entries
                    .into_iter()
                    .map(|(name, raw)| (name, Value::Waiting(raw)))
                    .collect();
                std::mem::replace(&mut store.values, values)
            });
            drop(old);
        }
        Self
    }
}

impl Drop for Guard {
    fn drop(&mut self) {
        let old = STORE.with_borrow_mut(|store| {
            store.live = false;
            std::mem::take(&mut store.values)
        });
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
    let existing = STORE.with_borrow(|store| match store.values.get(name) {
        Some(Value::Live(entry)) => Some(
            entry
                .signal
                .as_any()
                .downcast_ref::<Signal<T>>()
                .cloned()
                .unwrap_or_else(|| {
                    panic!(
                        "kept({name:?}) was first asked for as {} and now as {}",
                        entry.type_name,
                        type_name::<T>()
                    )
                }),
        ),
        _ => None,
    });
    if let Some(signal) = existing {
        return signal;
    }
    let waiting = STORE.with_borrow_mut(|store| {
        if !matches!(store.values.get(name), Some(Value::Waiting(_))) {
            return None;
        }
        match store.values.remove(name) {
            Some(Value::Waiting(raw)) => Some(raw),
            _ => None,
        }
    });
    let shape = shape_of::<T>();
    let mut value = initial;
    if let Some(raw) = waiting {
        if raw.shape == shape {
            let mut input = Input::new(&raw.value);
            if let Some(decoded) = T::read(&mut input)
                && input.is_empty()
            {
                value = decoded;
            }
        } else {
            #[cfg(debug_assertions)]
            eprintln!("kept({name:?}) was dropped: its shape changed");
        }
    }
    let signal = Signal::new(value);
    STORE.with_borrow_mut(|store| {
        store.values.insert(
            name.to_owned(),
            Value::Live(Stored {
                shape,
                type_name: type_name::<T>(),
                signal: Box::new(signal.clone()),
            }),
        );
    });
    signal
}

/// Lets a name go: it is no longer restored or saved.
pub fn forget(name: &str) {
    let removed = STORE.with_borrow_mut(|store| store.values.remove(name));
    drop(removed);
}

fn write_entry(out: &mut Vec<u8>, name: &str, shape: u64, value: &[u8]) {
    write_len_bytes(out, name.len());
    out.extend_from_slice(name.as_bytes());
    out.extend_from_slice(&shape.to_le_bytes());
    let length = u64::try_from(value.len()).expect("a value fits in 64 bits");
    out.extend_from_slice(&length.to_le_bytes());
    out.extend_from_slice(value);
}

/// Writes every live and waiting value, sealed as one message.
pub(crate) fn snapshot() -> Vec<u8> {
    STORE.with_borrow(|store| {
        let mut out = Vec::from(MAGIC.as_slice());
        out.push(VERSION);
        for (name, entry) in &store.values {
            match entry {
                Value::Live(stored) => {
                    let start = out.len();
                    write_len_bytes(&mut out, name.len());
                    out.extend_from_slice(name.as_bytes());
                    out.extend_from_slice(&stored.shape.to_le_bytes());
                    let length_at = out.len();
                    out.extend_from_slice(&0_u64.to_le_bytes());
                    let value_start = out.len();
                    let failed = {
                        let mut writer = Out::new(&mut out);
                        stored.signal.write(&mut writer);
                        writer.failed
                    };
                    if failed {
                        out.truncate(start);
                        #[cfg(debug_assertions)]
                        eprintln!(
                            "kept({name:?}) was not saved: it is nested deeper than {}",
                            crate::codec::MAX_DEPTH
                        );
                        continue;
                    }
                    let length =
                        u64::try_from(out.len() - value_start).expect("a value fits in 64 bits");
                    out[length_at..length_at + 8].copy_from_slice(&length.to_le_bytes());
                }
                Value::Waiting(raw) => write_entry(&mut out, name, raw.shape, &raw.value),
            }
        }
        let seal = Hash::NEW.bytes(&out).finish();
        out.extend_from_slice(&seal.to_le_bytes());
        out
    })
}

fn decode(bytes: &[u8]) -> Option<BTreeMap<String, RawEntry>> {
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
        entries.insert(name, RawEntry { shape, value });
    }
    Some(entries)
}

#[cfg(test)]
#[rustfmt::skip]
mod tests {
    use super::*;
    use crate::codec::MAX_DEPTH;

    #[derive(Debug, PartialEq)]
    enum Deep { End, More(Vec<Deep>) }

    impl Kept for Deep {
        fn write(&self, out: &mut Out<'_>) { match self { Self::End => out.push(0), Self::More(items) => { out.push(1); items.write(out); } } }
        fn read(input: &mut Input<'_>) -> Option<Self> { Some(if input.read_u8()? == 0 { Self::End } else { Self::More(Vec::read(input)?) }) }
        fn shape(_: &mut Shape) {}
    }

    fn at_depth(levels: usize) -> Vec<u8> {
        (0..levels).fold(vec![0], |bytes, _| { let mut next = vec![1, 1]; next.extend(bytes); next })
    }

    #[test]
    fn reading_stops_at_the_depth_limit() {
        assert!(Deep::read(&mut Input::new(&at_depth(MAX_DEPTH))).is_some());
        assert!(Deep::read(&mut Input::new(&at_depth(MAX_DEPTH + 1))).is_none());
    }
}
