//! The core thread, with real threads around it.

use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;

use ferrux::{App, Batch, Event, Runtime, Signal, action, page, spawn, stack};
use ferrux_protocol::{Kind, NodeId, Op, Prop};

const PATIENCE: Duration = Duration::from_secs(10);

/// An app whose action appends, off the core thread, to its own page's title.
fn start() -> (Runtime, Receiver<Batch>) {
    let (show, shown) = channel();
    let runtime = Runtime::start(
        || {
            let title = Signal::new("Ready".to_owned());
            let work = {
                let title = title.clone();
                move || {
                    let (title, before) = (title.clone(), title.get());
                    spawn(move || before + ", done", move |after| title.set(after));
                }
            };
            let page = page(move || title.get()).action(action("Work", work));
            App::launch(&stack(
                page,
                &Signal::new(Vec::<()>::new()),
                |()| -> ferrux::Page<ferrux::Blank> { unreachable!("nothing is pushed") },
            ))
        },
        move |batch| {
            let _ = show.send(batch);
        },
    );
    (runtime, shown)
}

fn action_in(batch: &Batch) -> NodeId {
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
        .expect("the page has an action")
}

#[test]
fn work_comes_back_to_the_core_thread() {
    let (runtime, shown) = start();
    let first = shown.recv_timeout(PATIENCE).expect("a first batch");
    runtime.dispatch(Event::Activated {
        id: action_in(&first),
    });
    let second = shown.recv_timeout(PATIENCE).expect("the work's batch");
    assert!(matches!(
        second.ops.as_slice(),
        [Op::Set { prop: Prop::Title(title), .. }] if title == "Ready, done"
    ));
}

#[test]
fn the_thread_stops_with_its_last_handle() {
    let (runtime, shown) = start();
    shown.recv_timeout(PATIENCE).expect("a first batch");
    let other = runtime.clone();
    drop(runtime);
    assert!(shown.recv_timeout(Duration::from_millis(50)).is_err());
    drop(other);
    // The channel closes only when the thread lets go of `show`.
    assert_eq!(
        shown.recv_timeout(PATIENCE),
        Err(std::sync::mpsc::RecvTimeoutError::Disconnected)
    );
}
