//! Work on another thread, and what comes back to the core thread.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::mpsc::{Sender, channel};
use std::time::Duration;

use oxispan::{App, Effect, Event, Page, Runtime, Signal, action, page, spawn, stack};
use oxispan_headless::Headless;
use oxispan_protocol::{Kind, Op, Prop};

const PATIENCE: Duration = Duration::from_secs(10);

struct OnDrop(Sender<()>);

impl Drop for OnDrop {
    fn drop(&mut self) {
        let _ = self.0.send(());
    }
}

#[test]
fn a_panicking_work_drops_its_continuation_and_the_runtime_lives() {
    let (dropped, dropped_rx) = channel();
    let (show, shown) = channel();
    let runtime = Runtime::start(
        move || {
            let title = Signal::new("Ready".to_owned());
            let ping = {
                let title = title.clone();
                move || title.set("Pong".to_owned())
            };
            let go = {
                let dropped = dropped.clone();
                move || {
                    let guard = OnDrop(dropped.clone());
                    spawn(
                        || panic!("boom"),
                        move |()| {
                            drop(guard);
                        },
                    );
                }
            };
            let display = {
                let title = title.clone();
                move || title.get()
            };
            App::launch(|| {
                stack(
                    page(display)
                        .action(action("Go", go))
                        .action(action("Ping", ping)),
                    &Signal::new(Vec::<()>::new()),
                    |()| -> Page<oxispan::Blank> { unreachable!("nothing is pushed") },
                )
            })
        },
        move |batch| {
            let _ = show.send(batch);
        },
    );
    let first = shown.recv_timeout(PATIENCE).expect("a first batch");
    let mut screen = Headless::new();
    screen.apply(&first).expect("the first batch is valid");
    let go = screen.find(Kind::Action, "Go").expect("the Go action");
    let ping = screen.find(Kind::Action, "Ping").expect("the Ping action");
    runtime.dispatch(Event::Activated { id: go });
    dropped_rx
        .recv_timeout(PATIENCE)
        .expect("the continuation was dropped");
    runtime.dispatch(Event::Activated { id: ping });
    let batch = shown
        .recv_timeout(PATIENCE)
        .expect("the runtime is still alive");
    assert_eq!(
        batch.ops,
        [Op::Set {
            id: screen.find(Kind::Page, "Ready").expect("the page"),
            prop: Prop::Title("Pong".into()),
        }]
    );
}

thread_local! {
    /// Speaks when its thread ends, so after the result of the work was sent.
    static ENDED: RefCell<Option<OnDrop>> = const { RefCell::new(None) };
}

#[test]
fn a_result_finds_the_effects_of_the_one_before_settled() {
    let (saw, seen) = channel();
    let (show, shown) = channel();
    let runtime = Runtime::start(
        move || {
            let source = Signal::new(1);
            let double = Signal::new(2);
            let keeps_double = Rc::new({
                let (source, double) = (source.clone(), double.clone());
                Effect::new(move || double.set(source.get() * 2))
            });
            let go = move || {
                let _alive = &keeps_double;
                let (first_ends, first_ended) = channel();
                let (second_ends, second_ended) = channel();
                let source = source.clone();
                spawn(
                    move || ENDED.set(Some(OnDrop(first_ends))),
                    move |()| source.set(5),
                );
                let (double, saw) = (double.clone(), saw.clone());
                spawn(
                    move || {
                        ENDED.set(Some(OnDrop(second_ends)));
                        first_ended
                            .recv_timeout(PATIENCE)
                            .expect("the first result is sent");
                    },
                    move |()| saw.send(double.get()).expect("the test is listening"),
                );
                // Both results now wait for the same turn, in this order.
                second_ended
                    .recv_timeout(PATIENCE)
                    .expect("the second result is sent");
            };
            App::launch(|| {
                stack(
                    page("Results").action(action("Go", go)),
                    &Signal::new(Vec::<()>::new()),
                    |()| -> Page<oxispan::Blank> { unreachable!("nothing is pushed") },
                )
            })
        },
        move |batch| {
            let _ = show.send(batch);
        },
    );
    let first = shown.recv_timeout(PATIENCE).expect("a first batch");
    let mut screen = Headless::new();
    screen.apply(&first).expect("the first batch is valid");
    runtime.dispatch(Event::Activated {
        id: screen.find(Kind::Action, "Go").expect("the Go action"),
    });

    assert_eq!(seen.recv_timeout(PATIENCE), Ok(10));
}
