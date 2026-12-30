//! The core thread, and how work done elsewhere comes back to it.

use std::any::Any;
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread::{self, ThreadId};
use std::time::Duration;

use oxispan_core::flush;
use oxispan_protocol::{Batch, Event};

use crate::App;

/// What reaches the core thread from the others.
enum Message {
    Event(Event),
    /// The work with this number is done, and this came of it.
    Done(u64, Box<dyn Any + Send>),
    /// The work with this number panicked, so there is no result.
    Lost(u64),
    /// Asks the core thread for the bytes of the kept values.
    Save(Sender<Option<Vec<u8>>>),
    /// Nobody holds the runtime any more.
    Stop,
}

type Continuation = Box<dyn FnOnce(Box<dyn Any + Send>)>;

/// The core thread's own things.
struct Local {
    outbox: Sender<Message>,
    next: u64,
    waiting: HashMap<u64, Continuation>,
}

thread_local! {
    static LOCAL: RefCell<Option<Local>> = const { RefCell::new(None) };
}

/// An application on a thread of its own.
///
/// Clones speak to the same one. When the last is dropped, the thread deals
/// with what it has already received, then stops. The result of any work still
/// under way is lost.
#[derive(Clone)]
pub struct Runtime(Arc<Handle>);

struct Handle {
    outbox: Sender<Message>,
    core: ThreadId,
}

impl Drop for Handle {
    fn drop(&mut self) {
        // Fails only if the core thread is gone already.
        let _ = self.outbox.send(Message::Stop);
    }
}

impl Runtime {
    /// Starts the core thread, where `launch` builds the application and
    /// everything it holds.
    ///
    /// `show` receives each batch, on the core thread: a renderer hands it
    /// over to its own and returns.
    ///
    /// A panic on the core thread ends the process, once the panic hook has
    /// spoken: a screen that answers nothing would be worse.
    ///
    /// # Panics
    ///
    /// When the system cannot start a thread.
    pub fn start(
        launch: impl FnOnce() -> App + Send + 'static,
        show: impl Fn(Batch) + Send + 'static,
    ) -> Self {
        Self::start_with(None, launch, show)
    }

    /// Starts the core thread from saved bytes, before `launch` builds the
    /// application, so every [`kept`](crate::kept()) it asks for is restored.
    pub fn start_from(
        bytes: impl Into<Vec<u8>>,
        launch: impl FnOnce() -> App + Send + 'static,
        show: impl Fn(Batch) + Send + 'static,
    ) -> Self {
        Self::start_with(Some(bytes.into()), launch, show)
    }

    fn start_with(
        bytes: Option<Vec<u8>>,
        launch: impl FnOnce() -> App + Send + 'static,
        show: impl Fn(Batch) + Send + 'static,
    ) -> Self {
        let (outbox, inbox) = channel();
        let results = outbox.clone();
        let spawned = thread::Builder::new()
            .name("oxispan".into())
            .spawn(move || {
                if let Some(bytes) = bytes {
                    crate::store::restore_next(bytes);
                }
                LOCAL.set(Some(Local {
                    outbox: results,
                    next: 0,
                    waiting: HashMap::new(),
                }));
                run(launch, &inbox, show);
            })
            .expect("the system can start a thread");
        let core = spawned.thread().id();
        Self(Arc::new(Handle { outbox, core }))
    }

    /// Hands over something the user did, and returns at once.
    pub fn dispatch(&self, event: Event) {
        // Fails only if the core thread is gone: the answer's files, if any,
        // have nobody to reach and are deleted here.
        if let Err(error) = self.0.outbox.send(Message::Event(event)) {
            match error.0 {
                Message::Event(event) => crate::ask::discard_event(&event),
                Message::Done(..) | Message::Lost(_) | Message::Stop | Message::Save(_) => {}
            }
        }
    }

    /// What [`App::save`] returns, or `None` when the core thread is gone or
    /// does not answer within `patience`.
    ///
    /// Ask from outside: the request goes through the queue. A save ends the
    /// turn it meets: what came before is settled and shown, then the snapshot
    /// is taken, then the queue goes on. A late answer reaches nobody, and
    /// the next save works.
    ///
    /// # Panics
    ///
    /// When called on this runtime's own core thread — inside `show` or the
    /// continuation of [`spawn`]. Ask from another thread.
    pub fn save(&self, patience: Duration) -> Option<Vec<u8>> {
        if thread::current().id() == self.0.core {
            std::panic::panic_any(
                "Runtime::save was called on its own core thread; ask for it from another thread"
                    .to_owned(),
            );
        }
        let (answer, bytes) = channel();
        self.0.outbox.send(Message::Save(answer)).ok()?;
        match bytes.recv_timeout(patience) {
            Ok(answer) => answer,
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                eprintln!("oxispan: the core did not answer a save within {patience:?}");
                None
            }
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => None,
        }
    }
}

/// Ends the process when the core thread panics.
///
/// Without the core the screen stays up and answers nothing. A crash is seen,
/// reported by the system, and starts the app again.
struct Vital;

impl Drop for Vital {
    fn drop(&mut self) {
        if thread::panicking() {
            std::process::abort();
        }
    }
}

fn run(launch: impl FnOnce() -> App, inbox: &Receiver<Message>, show: impl Fn(Batch)) {
    let _vital = Vital;
    let mut app = launch();
    loop {
        if let Some(batch) = app.turn() {
            show(batch);
        }
        let Ok(first) = inbox.recv() else { return };
        // What has piled up meanwhile belongs to the same turn.
        let mut queued = Some(first);
        while let Some(message) = queued.take().or_else(|| inbox.try_iter().next()) {
            match message {
                Message::Stop => return,
                Message::Event(event) => app.dispatch(&event),
                Message::Done(number, result) => {
                    if let Some(then) = take_waiting(number) {
                        // As in `App::dispatch`: what came before has settled.
                        flush();
                        then(result);
                    }
                }
                Message::Lost(number) => drop(take_waiting(number)),
                Message::Save(answer) => {
                    // Save ends the turn: what came before is shown, then taken.
                    if let Some(batch) = app.turn() {
                        show(batch);
                    }
                    let _ = answer.send(Some(app.save()));
                }
            }
        }
    }
}

fn take_waiting(number: u64) -> Option<Continuation> {
    LOCAL.with_borrow_mut(|local| local.as_mut()?.waiting.remove(&number))
}

/// Runs `work` on another thread, and `then` with its result back on the core
/// thread, where signals can be changed.
///
/// ```no_run
/// use oxispan::{Load, Signal, spawn};
///
/// fn load(names: &Signal<Load<Vec<String>>>) {
///     let names = names.clone();
///     spawn(
///         || std::fs::read_to_string("names.txt"),
///         move |file| {
///             names.set(match file {
///                 Ok(text) => Load::Ready(text.lines().map(str::to_owned).collect()),
///                 Err(_) => Load::Failed,
///             });
///         },
///     );
/// }
/// ```
///
/// If `work` panics, `then` never runs, and the panic unwinds its own thread.
///
/// # Panics
///
/// When it is not called on the core thread of a [`Runtime`], or when the
/// system cannot start a thread.
pub fn spawn<T: Send + 'static>(
    work: impl FnOnce() -> T + Send + 'static,
    then: impl FnOnce(T) + 'static,
) {
    let (outbox, number) = LOCAL.with_borrow_mut(|local| {
        let local = local
            .as_mut()
            .expect("spawn is called on the core thread of a runtime");
        let number = local.next;
        local.next += 1;
        local.waiting.insert(
            number,
            Box::new(move |result| {
                if let Ok(result) = result.downcast() {
                    then(*result);
                }
            }),
        );
        (local.outbox.clone(), number)
    });
    thread::Builder::new()
        .name("oxispan work".into())
        .spawn(
            move || match std::panic::catch_unwind(std::panic::AssertUnwindSafe(work)) {
                Ok(result) => {
                    let _ = outbox.send(Message::Done(number, Box::new(result)));
                }
                Err(payload) => {
                    let _ = outbox.send(Message::Lost(number));
                    std::panic::resume_unwind(payload);
                }
            },
        )
        .expect("the system can start a thread");
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use oxispan_protocol::Kind;

    use super::*;
    use crate::{Signal, action, kept, page, stack};

    const PATIENCE: Duration = Duration::from_secs(10);

    fn saved_app() -> App {
        App::launch(|| {
            let a = kept("save-a", 0_u32);
            let b = kept("save-b", 0_u32);
            let title = {
                let (a, b) = (a.clone(), b.clone());
                move || format!("{}:{}", a.get(), b.get())
            };
            let bump_a = {
                let a = a.clone();
                move || a.update(|value| *value += 1)
            };
            let bump_b = {
                let b = b.clone();
                move || b.update(|value| *value += 1)
            };
            let body = page(title)
                .action(action("A", bump_a))
                .action(action("B", bump_b));
            stack(body, &Signal::new(Vec::<()>::new()), |()| page(""))
        })
    }

    #[test]
    fn a_save_ends_the_turn_before_the_next_event() {
        let (outbox, inbox) = channel();
        let (shown_tx, shown) = channel();
        // The first turn stays on the screen until all three messages wait.
        let (release, queued) = channel::<()>();
        let worker = thread::spawn(move || {
            run(saved_app, &inbox, move |batch| {
                kept("save-shown", 0_u32).update(|turns| *turns += 1);
                let _ = shown_tx.send(batch);
                let _ = queued.recv();
            });
        });
        let initial = shown.recv_timeout(PATIENCE).expect("the first turn");
        let mut screen = oxispan_headless::Headless::new();
        screen.apply(&initial).expect("a valid batch");
        let a = screen.find(Kind::Action, "A").expect("A");
        let b = screen.find(Kind::Action, "B").expect("B");
        outbox
            .send(Message::Event(Event::Activated { id: a }))
            .expect("the queue");
        let (answer, saved) = channel();
        outbox.send(Message::Save(answer)).expect("the queue");
        outbox
            .send(Message::Event(Event::Activated { id: b }))
            .expect("the queue");
        drop(release);
        let after_a = shown.recv_timeout(PATIENCE).expect("A's turn");
        screen.apply(&after_a).expect("a valid batch");
        assert!(screen.find(Kind::Page, "1:0").is_some());
        let bytes = saved
            .recv_timeout(PATIENCE)
            .expect("the save answered")
            .expect("the app is alive");
        let after_b = shown.recv_timeout(PATIENCE).expect("B's turn");
        screen.apply(&after_b).expect("a valid batch");
        assert!(screen.find(Kind::Page, "1:1").is_some());
        let _ = outbox.send(Message::Stop);
        worker.join().expect("the loop ends");
        let restored = App::launch_from(&bytes, || {
            assert_eq!(kept("save-a", 0_u32).get(), 1);
            assert_eq!(kept("save-b", 0_u32).get(), 0);
            // The first turn and A's: what is saved has been shown.
            assert_eq!(kept("save-shown", 0_u32).get(), 2);
            stack(page("R"), &Signal::new(Vec::<()>::new()), |()| page(""))
        });
        drop(restored);
    }

    #[test]
    fn a_save_with_no_core_returns_none() {
        let (outbox, inbox) = channel();
        drop(inbox);
        let handle = thread::spawn(|| {});
        let core = handle.thread().id();
        handle.join().expect("the empty thread ends");
        let runtime = Runtime(Arc::new(Handle { outbox, core }));
        assert!(runtime.save(Duration::from_millis(1)).is_none());
    }

    #[test]
    fn a_save_whose_answer_is_dropped_returns_none() {
        let (outbox, inbox) = channel();
        let worker = thread::spawn(move || {
            let Ok(Message::Save(answer)) = inbox.recv() else {
                panic!("a save request");
            };
            drop(answer);
        });
        let core = worker.thread().id();
        let runtime = Runtime(Arc::new(Handle { outbox, core }));
        // Long enough that only the dropped answer can end the wait.
        assert!(runtime.save(Duration::from_secs(60)).is_none());
        worker.join().expect("the worker ends");
    }
}
