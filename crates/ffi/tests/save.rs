//! Kept bytes crossing the boundary, and the callback that receives them.

use std::ffi::c_void;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread::{self, ThreadId};
use std::time::Duration;

use ferrux::{App, Signal, action, kept, page, stack};
use ferrux_headless::Headless;
use ferrux_protocol::{Batch, Event, Kind};

const PATIENCE: Duration = Duration::from_secs(10);

fn launch() -> App {
    App::launch(|| {
        let draft = kept("draft", 0_u32);
        let bump = {
            let draft = draft.clone();
            move || draft.update(|value| *value += 1)
        };
        let title = {
            let draft = draft.clone();
            move || format!("{} taps", draft.get())
        };
        stack(
            page(title).action(action("Bump", bump)),
            &Signal::new(Vec::<()>::new()),
            |()| page(""),
        )
    })
}

ferrux_ffi::export!(launch);

type Shown = Option<Vec<u8>>;

unsafe extern "C" fn show(context: *mut c_void, bytes: *const u8, length: usize) {
    if bytes.is_null() {
        assert_eq!(length, 0);
        // SAFETY: `start` leaked this sender, and the last call is the last use.
        let shown = unsafe { Box::from_raw(context.cast::<Sender<Shown>>()) };
        let _ = shown.send(None);
    } else {
        // SAFETY: the sender lives until the last call, and the bytes until this one returns.
        let (shown, bytes) = unsafe {
            (
                &*context.cast::<Sender<Shown>>(),
                std::slice::from_raw_parts(bytes, length),
            )
        };
        let _ = shown.send(Some(bytes.to_vec()));
    }
}

fn start(kept: *const u8, length: usize) -> (*mut ferrux_ffi::Handle, Receiver<Shown>) {
    let (shown, seen) = channel::<Shown>();
    let context = Box::into_raw(Box::new(shown)).cast();
    // SAFETY: a sender may be used from another thread, and lives until the last call.
    let runtime = unsafe { ferrux_start(context, show, kept, length) };
    (runtime, seen)
}

fn batch(seen: &Receiver<Shown>) -> Batch {
    let bytes = seen.recv_timeout(PATIENCE).expect("a call to show");
    Batch::decode(&bytes.expect("a batch, not the last call")).expect("a batch that reads")
}

fn first_screen(seen: &Receiver<Shown>) -> Headless {
    let mut screen = Headless::new();
    screen.apply(&batch(seen)).expect("a first tree");
    screen
}

fn expect_title(seen: &Receiver<Shown>, expected: &str) {
    let screen = first_screen(seen);
    assert!(
        screen.find(Kind::Page, expected).is_some(),
        "expected the page {expected:?}"
    );
}

struct Captured {
    calls: AtomicUsize,
    thread: ThreadId,
    bytes: Vec<u8>,
}

unsafe extern "C" fn take(context: *mut c_void, bytes: *const u8, length: usize) {
    // SAFETY: the test's context lives through the call, and the bytes are readable during it.
    let captured = unsafe { &mut *context.cast::<Captured>() };
    captured.calls.fetch_add(1, Ordering::SeqCst);
    assert_eq!(thread::current().id(), captured.thread);
    // SAFETY: the boundary promises `bytes` is readable for `length` during this call.
    captured.bytes = unsafe { std::slice::from_raw_parts(bytes, length) }.to_vec();
}

#[test]
fn an_app_starts_fresh_from_null_empty_or_damaged_bytes() {
    // SAFETY: the runtime is live, and bytes are received before it is stopped.
    let (runtime, seen) = start(std::ptr::null(), 0);
    expect_title(&seen, "0 taps");
    // SAFETY: the runtime is not used again.
    unsafe { ferrux_stop(runtime) };

    let empty: [u8; 0] = [];
    let (runtime, seen) = start(empty.as_ptr(), 0);
    expect_title(&seen, "0 taps");
    // SAFETY: the runtime is not used again.
    unsafe { ferrux_stop(runtime) };

    // A null pointer with a length is still no bytes, never a read.
    let (runtime, seen) = start(std::ptr::null(), 17);
    expect_title(&seen, "0 taps");
    // SAFETY: the runtime is not used again.
    unsafe { ferrux_stop(runtime) };

    let damaged = [b'F', b'R', b'X', b'K', 2, 0];
    let (runtime, seen) = start(damaged.as_ptr(), damaged.len());
    expect_title(&seen, "0 taps");
    // SAFETY: the runtime is not used again.
    unsafe { ferrux_stop(runtime) };
}

#[test]
fn kept_bytes_come_back_though_the_source_is_overwritten_at_once() {
    let (runtime, seen) = start(std::ptr::null(), 0);
    let mut screen = first_screen(&seen);
    assert!(screen.find(Kind::Page, "0 taps").is_some());
    let bump = Event::Activated {
        id: screen.find(Kind::Action, "Bump").expect("the action"),
    }
    .encode();
    // SAFETY: the runtime is live, and the bytes are there for the call.
    unsafe { ferrux_dispatch(runtime, bump.as_ptr(), bump.len()) };
    screen.apply(&batch(&seen)).expect("the next tree");
    assert!(screen.find(Kind::Page, "1 taps").is_some());

    let mut captured = Captured {
        calls: AtomicUsize::new(0),
        thread: thread::current().id(),
        bytes: Vec::new(),
    };
    // SAFETY: the runtime is live, and the context lives through the call.
    unsafe {
        ferrux_save(runtime, (&raw mut captured).cast::<c_void>(), Some(take));
    }
    assert_eq!(captured.calls.load(Ordering::SeqCst), 1);
    assert!(!captured.bytes.is_empty());
    // SAFETY: the runtime is not used again.
    unsafe { ferrux_stop(runtime) };

    let mut source = captured.bytes;
    let pointer = source.as_ptr();
    let length = source.len();
    let (runtime, seen) = start(pointer, length);
    // The source belongs to the caller: overwrite it as soon as start returns.
    source.fill(0);
    drop(source);
    expect_title(&seen, "1 taps");
    // SAFETY: the runtime is not used again.
    unsafe { ferrux_stop(runtime) };
}

struct Counting {
    calls: AtomicUsize,
    thread: ThreadId,
}

unsafe extern "C" fn take_counted(context: *mut c_void, _bytes: *const u8, length: usize) {
    assert!(length > 0);
    // SAFETY: the test's context lives through the call.
    let calls = unsafe { &*context.cast::<Counting>() };
    assert_eq!(thread::current().id(), calls.thread);
    calls.calls.fetch_add(1, Ordering::SeqCst);
}

#[test]
fn take_may_be_null_and_runs_once_on_the_calling_thread() {
    let (runtime, seen) = start(std::ptr::null(), 0);
    let _ = first_screen(&seen);
    let mut calls = Counting {
        calls: AtomicUsize::new(0),
        thread: thread::current().id(),
    };
    let context = (&raw mut calls).cast::<c_void>();
    // SAFETY: the runtime is live, and a null take is allowed.
    unsafe { ferrux_save(runtime, std::ptr::null_mut(), None) };
    assert_eq!(calls.calls.load(Ordering::SeqCst), 0);
    // SAFETY: the runtime is live and the context lives through both calls.
    unsafe { ferrux_save(runtime, context, Some(take_counted)) };
    assert_eq!(calls.calls.load(Ordering::SeqCst), 1);
    // SAFETY: as above.
    unsafe { ferrux_save(runtime, context, Some(take_counted)) };
    assert_eq!(calls.calls.load(Ordering::SeqCst), 2);
    // SAFETY: the runtime is not used again.
    unsafe { ferrux_stop(runtime) };
}

struct Blocking {
    shown: Sender<Shown>,
    first: AtomicBool,
    gate: Mutex<Receiver<()>>,
}

unsafe extern "C" fn show_blocking(context: *mut c_void, bytes: *const u8, length: usize) {
    if bytes.is_null() {
        // SAFETY: the last call; `start` leaked this box and it is owned here now.
        let blocking = unsafe { Box::from_raw(context.cast::<Blocking>()) };
        let _ = blocking.shown.send(None);
        return;
    }
    // SAFETY: the context lives until the last call, and the bytes during this call.
    let blocking = unsafe { &*context.cast::<Blocking>() };
    // SAFETY: the bytes are readable for `length` during this call.
    let bytes = unsafe { std::slice::from_raw_parts(bytes, length) }.to_vec();
    let _ = blocking.shown.send(Some(bytes));
    if blocking.first.swap(false, Ordering::SeqCst) {
        let gate = blocking.gate.lock().expect("the gate");
        let _ = gate.recv();
    }
}

#[test]
fn a_late_save_never_calls_take_and_the_next_one_does() {
    let (shown, seen) = channel::<Shown>();
    let (release, gate) = channel::<()>();
    let context = Box::into_raw(Box::new(Blocking {
        shown,
        first: AtomicBool::new(true),
        gate: Mutex::new(gate),
    }))
    .cast();
    // SAFETY: the context lives for the whole test, and the sender until the last call.
    let runtime = unsafe { ferrux_start(context, show_blocking, std::ptr::null(), 0) };
    let screen = first_screen(&seen);
    let bump = Event::Activated {
        id: screen.find(Kind::Action, "Bump").expect("the action"),
    }
    .encode();
    let mut captured = Captured {
        calls: AtomicUsize::new(0),
        thread: thread::current().id(),
        bytes: Vec::new(),
    };
    // SAFETY: the runtime is live, and the context lives through the call.
    unsafe {
        ferrux_save(runtime, (&raw mut captured).cast::<c_void>(), Some(take));
    }
    assert_eq!(captured.calls.load(Ordering::SeqCst), 0);
    release.send(()).expect("the show returns");
    // SAFETY: the runtime is live, and the bytes are there for the call.
    unsafe { ferrux_dispatch(runtime, bump.as_ptr(), bump.len()) };
    // SAFETY: the runtime is live, and the context lives through the call.
    unsafe {
        ferrux_save(runtime, (&raw mut captured).cast::<c_void>(), Some(take));
    }
    assert_eq!(captured.calls.load(Ordering::SeqCst), 1);
    let restored = App::launch_from(&captured.bytes, || {
        assert_eq!(kept("draft", 0_u32).get(), 1);
        stack(page("R"), &Signal::new(Vec::<()>::new()), |()| page(""))
    });
    drop(restored);
    // SAFETY: the runtime is not used again.
    unsafe { ferrux_stop(runtime) };
    loop {
        match seen.recv_timeout(PATIENCE).expect("the last call") {
            Some(_) => {}
            None => break,
        }
    }
}
