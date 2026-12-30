//! The core thread, with real threads around it.

use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use oxispan::{App, Batch, Event, Runtime, Signal, action, ask, page, pick_media, spawn, stack};
use oxispan_headless::Headless;
use oxispan_protocol::{Answer, File, Kind, NodeId, Op, Prop};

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
            App::launch(|| {
                stack(
                    page,
                    &Signal::new(Vec::<()>::new()),
                    |()| -> oxispan::Page<oxispan::Blank> { unreachable!("nothing is pushed") },
                )
            })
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

struct Trigger {
    runtime: Runtime,
    path: Signal<Vec<u8>>,
    ask: Arc<Mutex<Option<NodeId>>>,
    file: File,
}

/// An app whose Work action does `build`, on a page that answers an ask.
fn trigger_app(
    file: &File,
    seen: &Arc<AtomicUsize>,
    build: impl FnOnce(Trigger) -> Box<dyn Fn() + 'static> + Send + 'static,
) -> (Runtime, Receiver<Batch>, NodeId) {
    let (show, shown) = channel();
    let (runtime_tx, runtime_rx) = channel::<Runtime>();
    let ask_slot = Arc::new(Mutex::new(None));
    let app_ask = Arc::clone(&ask_slot);
    let app_seen = Arc::clone(seen);
    let app_file = file.clone();
    let runtime = Runtime::start(
        move || {
            let runtime = runtime_rx.recv().expect("the runtime handle");
            let path = Signal::new(vec![1_u8]);
            let work = build(Trigger {
                runtime,
                path: path.clone(),
                ask: Arc::clone(&app_ask),
                file: app_file,
            });
            let work: std::rc::Rc<dyn Fn()> = std::rc::Rc::from(work);
            let seen = Arc::clone(&app_seen);
            let ask_page = move |_: &u8| {
                let work = std::rc::Rc::clone(&work);
                let seen = Arc::clone(&seen);
                page("Ask")
                    .action(ask("Pick", pick_media(1), move |_| {
                        seen.fetch_add(1, Ordering::SeqCst);
                    }))
                    .action(action("Work", move || work()))
            };
            App::launch(|| stack(page("Home"), &path, ask_page))
        },
        move |batch| {
            let _ = show.send(batch);
        },
    );
    runtime_tx.send(runtime.clone()).expect("the core thread");
    let first = shown.recv_timeout(PATIENCE).expect("a first batch");
    let mut screen = Headless::new();
    screen.apply(&first).expect("the first batch is valid");
    let work = screen.find(Kind::Action, "Work").expect("the Work action");
    let pick = screen.find(Kind::Action, "Pick").expect("the Pick action");
    let ask_node = screen
        .view(pick)
        .unwrap()
        .children()
        .iter()
        .copied()
        .find(|id| screen.view(*id).unwrap().kind() == Kind::Ask)
        .expect("an ask under Pick");
    *ask_slot.lock().unwrap() = Some(ask_node);
    (runtime, shown, work)
}

fn scratch(name: &str) -> File {
    let directory =
        std::env::temp_dir().join(format!("oxispan-runtime-{}-{name}", std::process::id()));
    std::fs::create_dir_all(&directory).expect("a scratch directory");
    let path = directory.join(name);
    std::fs::write(&path, "hello").expect("a scratch file");
    File {
        path: path.to_string_lossy().into_owned(),
        content_type: "text/plain".into(),
        name: name.into(),
    }
}

fn clean_up(file: &File) {
    let _ = std::fs::remove_file(&file.path);
    if let Some(directory) = Path::new(&file.path).parent() {
        let _ = std::fs::remove_dir(directory);
    }
}

#[test]
fn an_answer_after_an_event_removed_the_page_is_discarded() {
    let file = scratch("event.txt");
    let seen = Arc::new(AtomicUsize::new(0));
    let (runtime, shown, work) = trigger_app(&file, &seen, |trigger| {
        Box::new(move || {
            let ask = trigger.ask.lock().unwrap().expect("the ask id");
            trigger.path.set(Vec::new());
            trigger.runtime.dispatch(Event::Answered {
                id: ask,
                answer: Answer::Files(vec![trigger.file.clone()]),
            });
        })
    });
    runtime.dispatch(Event::Activated { id: work });
    shown.recv_timeout(PATIENCE).expect("the turn after Work");
    assert_eq!(seen.load(Ordering::SeqCst), 0, "the callback must not run");
    assert!(
        !Path::new(&file.path).exists(),
        "the answer's file is deleted"
    );
    clean_up(&file);
}

#[test]
fn an_answer_after_spawn_removed_the_page_is_discarded() {
    let file = scratch("done.txt");
    let seen = Arc::new(AtomicUsize::new(0));
    let (runtime, shown, work) = trigger_app(&file, &seen, |trigger| {
        Box::new(move || {
            let (path, runtime, ask, file) = (
                trigger.path.clone(),
                trigger.runtime.clone(),
                Arc::clone(&trigger.ask),
                trigger.file.clone(),
            );
            spawn(
                move || (),
                move |()| {
                    let ask = ask.lock().unwrap().expect("the ask id");
                    path.set(Vec::new());
                    runtime.dispatch(Event::Answered {
                        id: ask,
                        answer: Answer::Files(vec![file.clone()]),
                    });
                },
            );
        })
    });
    runtime.dispatch(Event::Activated { id: work });
    shown
        .recv_timeout(PATIENCE)
        .expect("the turn after the work");
    assert_eq!(seen.load(Ordering::SeqCst), 0, "the callback must not run");
    assert!(
        !Path::new(&file.path).exists(),
        "the answer's file is deleted"
    );
    clean_up(&file);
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

/// Runs one test of this file again in a process of its own, where `CRASH` is
/// set, and says how that process ended.
fn crash(test: &str) -> std::process::Output {
    std::process::Command::new(std::env::current_exe().expect("this program"))
        .args([test, "--exact", "--nocapture"])
        .env("CRASH", "yes")
        .output()
        .expect("this program runs")
}

#[test]
fn a_late_save_says_so_in_the_log() {
    if std::env::var_os("LATE_LOG").is_some() {
        let (release, gate) = channel::<()>();
        let first = std::sync::atomic::AtomicBool::new(true);
        let runtime = Runtime::start(
            || App::launch(|| stack(page("Page"), &Signal::new(Vec::<()>::new()), |()| page(""))),
            move |_| {
                if first.swap(false, Ordering::SeqCst) {
                    let _ = gate.recv();
                }
            },
        );
        assert!(runtime.save(Duration::from_millis(20)).is_none());
        release.send(()).expect("the show returns");
        return;
    }
    let ended = std::process::Command::new(std::env::current_exe().expect("this program"))
        .args(["a_late_save_says_so_in_the_log", "--exact", "--nocapture"])
        .env("LATE_LOG", "yes")
        .output()
        .expect("this program runs");
    assert!(ended.status.success());
    let said = String::from_utf8_lossy(&ended.stderr);
    assert!(said.contains("did not answer a save"), "{said}");
}

#[test]
fn a_panic_on_the_core_thread_ends_the_process() {
    if std::env::var_os("CRASH").is_some() {
        let (show, shown) = channel();
        let runtime = Runtime::start(
            || {
                App::launch(|| {
                    stack(
                        page("Page").action(action("Break", || panic!("the app is broken"))),
                        &Signal::new(Vec::<()>::new()),
                        |()| -> oxispan::Page<oxispan::Blank> { unreachable!("nothing is pushed") },
                    )
                })
            },
            move |batch| {
                let _ = show.send(batch);
            },
        );
        let id = action_in(&shown.recv_timeout(PATIENCE).expect("a first tree"));
        runtime.dispatch(Event::Activated { id });
        // The core thread is gone when this ends, and the process should be too.
        let _ = shown.recv_timeout(PATIENCE);
        println!("the process lives on");
        return;
    }

    let ended = crash("a_panic_on_the_core_thread_ends_the_process");
    let (said, printed) = (
        String::from_utf8_lossy(&ended.stderr),
        String::from_utf8_lossy(&ended.stdout),
    );
    assert!(!ended.status.success());
    assert!(said.contains("the app is broken"), "{said}");
    assert!(!printed.contains("the process lives on"), "{printed}");
}
