//! An app started, spoken to and stopped the way a renderer does it.

use std::ffi::c_void;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;

use oxispan::{App, Page, Signal, action, page, stack};
use oxispan_headless::Headless;
use oxispan_protocol::{Batch, Event, Kind, Op, Prop};

const PATIENCE: Duration = Duration::from_secs(10);

/// What `show` was given: the bytes, or `None` for the call that has none.
type Shown = Option<Vec<u8>>;

fn launch() -> App {
    let count = Signal::new(0);
    let title = {
        let count = count.clone();
        move || format!("{} taps", count.get())
    };
    App::launch(|| {
        stack(
            page(title).action(action("Tap", move || count.update(|count| *count += 1))),
            &Signal::new(Vec::<()>::new()),
            |()| -> Page<oxispan::Blank> { unreachable!("nothing is pushed") },
        )
    })
}

/// Keeps what it is given, and gives its context back with the last call.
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

fn start() -> (*mut oxispan_ffi::Handle, Receiver<Shown>) {
    let (shown, seen) = channel::<Shown>();
    let context = Box::into_raw(Box::new(shown)).cast();
    // SAFETY: a sender may be used from another thread, and lives until the last call.
    (
        unsafe { oxispan_ffi::start(launch, context, show, std::ptr::null(), 0) },
        seen,
    )
}

fn batch(seen: &Receiver<Shown>) -> Batch {
    let bytes = seen.recv_timeout(PATIENCE).expect("a call to show");
    Batch::decode(&bytes.expect("a batch, not the last call")).expect("a batch that reads")
}

#[test]
fn an_app_answers_until_it_is_stopped_and_then_says_so_once() {
    let (runtime, seen) = start();
    let mut screen = Headless::new();
    screen.apply(&batch(&seen)).expect("a first tree");
    let tap = Event::Activated {
        id: screen.find(Kind::Action, "Tap").expect("the action"),
    }
    .encode();

    // SAFETY: the runtime was not stopped, and the bytes are there for the call.
    unsafe { oxispan_ffi::dispatch(runtime, tap.as_ptr(), tap.len()) };
    assert_eq!(
        batch(&seen).ops,
        [Op::Set {
            id: screen.find(Kind::Page, "0 taps").expect("the page"),
            prop: Prop::Title("1 taps".into()),
        }]
    );

    // SAFETY: the runtime is not used again.
    unsafe { oxispan_ffi::stop(runtime) };
    assert_eq!(seen.recv_timeout(PATIENCE), Ok(None), "the last call");
    assert!(
        seen.recv_timeout(PATIENCE).is_err(),
        "the context was given back, so nothing can follow"
    );
}

#[test]
fn stopping_at_any_moment_ends_with_one_last_call() {
    // Miri reads every step, and is a thousand times slower.
    for taps in 0..if cfg!(miri) { 5 } else { 50 } {
        let (runtime, seen) = start();
        // The first action of the first tree: its id does not depend on the run.
        let mut screen = Headless::new();
        screen.apply(&batch(&seen)).expect("a first tree");
        let tap = Event::Activated {
            id: screen.find(Kind::Action, "Tap").expect("the action"),
        }
        .encode();
        for _ in 0..taps {
            // SAFETY: as in the test above.
            unsafe { oxispan_ffi::dispatch(runtime, tap.as_ptr(), tap.len()) };
        }
        // SAFETY: as in the test above.
        unsafe { oxispan_ffi::stop(runtime) };

        let calls: Vec<Shown> = std::iter::from_fn(|| seen.recv_timeout(PATIENCE).ok()).collect();
        let (last, batches) = calls.split_last().expect("the last call");
        assert_eq!(*last, None);
        assert!(batches.iter().all(Option::is_some));
    }
}
