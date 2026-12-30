//! The whole computer side, with no window: a real tool, copies of the apps
//! and the headless renderer over the real socket.

mod common;

use std::fs;
use std::io::Write as _;
use std::os::unix::fs::PermissionsExt;
use std::time::{Duration, Instant};

use ferrux_protocol::{Event, Kind, WIRE_VERSION};

use common::{
    Client, FRAME_LIMIT, Screen, Tool, Workspace, has_page, kill_pid, secret_bytes, stop_pid,
    wrong_secret_hex,
};

const WAIT: Duration = Duration::from_secs(60);

fn refusal(client: &mut Client, timeout: Duration) -> String {
    let bytes = client.read_frame(timeout).expect("a refusal");
    assert_eq!(
        bytes.first().copied(),
        Some(1),
        "a refusal starts with tag 1"
    );
    String::from_utf8(bytes[1..].to_vec()).expect("the refusal sentence")
}

fn hello_refusals(port: u16, secret: &str) {
    {
        let mut wrong = Client::connect(port);
        wrong.send_bytes(&secret_bytes(&wrong_secret_hex()));
        wrong.expect_closed(Duration::from_secs(1));
    }
    {
        let mut old_version = Client::connect(port);
        old_version.send_hello(secret, WIRE_VERSION + 1, &[]);
        let sentence = refusal(&mut old_version, Duration::from_secs(2));
        assert!(sentence.contains("wire version"), "{sentence}");
        assert!(sentence.contains("Android Studio"), "{sentence}");
        assert!(sentence.contains("Xcode"), "{sentence}");
        old_version.expect_closed(Duration::from_secs(2));
    }
    {
        let mut wrong_contract = Client::connect(port);
        wrong_contract.send_hello(secret, WIRE_VERSION, &[("Missing", 7)]);
        let sentence = refusal(&mut wrong_contract, Duration::from_secs(2));
        assert!(sentence.contains("Missing"), "{sentence}");
        assert!(
            sentence.contains("cargo run -p notes --bin bindings"),
            "{sentence}"
        );
        assert!(sentence.contains("Android Studio"), "{sentence}");
        wrong_contract.expect_closed(Duration::from_secs(2));
    }
}

fn wait_reload(tool: &mut Tool, screen: &mut Screen, title: &str) {
    tool.logs.wait_for("ferrux dev: built in ", WAIT);
    tool.logs
        .wait_for("ferrux dev: core ready in ", Duration::from_secs(30));
    screen.wait_for("the reloaded title", Duration::from_secs(10), |tree| {
        has_page(tree, title)
    });
}

#[test]
#[ignore = "builds notes in a temporary workspace; run with cargo test -p ferrux-dev -- --ignored"]
fn the_computer_side_reloads_a_running_app() {
    let mut tool = Tool::launch("loop");
    let (port, secret) = (tool.port, tool.secret.clone());

    hello_refusals(port, &secret);

    let mut screen = Screen::connect(port, &secret);
    screen.wait_for("the notes", WAIT, |tree| {
        tree.find(Kind::Row, "Shopping list").is_some()
    });

    let add = screen.tree.find(Kind::Action, "Add").expect("Add");
    screen.send_event(&Event::Activated { id: add });
    screen.wait_for("the sheet", Duration::from_secs(5), |tree| {
        tree.find(Kind::Sheet, "").is_some()
    });
    let field = screen.tree.find(Kind::Field, "Name").expect("Name");
    let edit = screen.tree.type_text(field, "Half");
    screen.send_event(&edit);

    // Give the tool time to hand the keystroke to the core before the save.
    std::thread::sleep(Duration::from_millis(150));
    assert!(screen.tree.find(Kind::Sheet, "").is_some());

    let path = "examples/notes/src/pages.rs";
    let original = tool.work.read(path);
    assert!(original.contains("page(\"Notes\")"));
    let titled = original.replace("page(\"Notes\")", "page(\"Errands\")");
    tool.work.write(path, &titled);
    wait_reload(&mut tool, &mut screen, "Errands");
    assert!(screen.tree.find(Kind::Page, "Notes").is_none());
    let field = screen.tree.find(Kind::Field, "Name").expect("Name");
    assert_eq!(screen.tree.view(field).expect("the field").text(), "Half");
    assert!(screen.tree.find(Kind::Sheet, "").is_some());
    screen.wait_for("the reloaded notes", Duration::from_secs(10), |tree| {
        tree.find(Kind::Row, "Shopping list").is_some()
    });

    let broken = format!("{titled}\nfn broken( {{\n");
    tool.work.write(path, &broken);
    tool.logs.wait_for("ferrux dev: change noticed", WAIT);
    tool.logs.wait_for("build failed", WAIT);
    assert!(
        tool.logs
            .lines
            .iter()
            .any(|line| line.text.starts_with("error")),
        "cargo's message is on the terminal:\n{}",
        tool.logs.tail()
    );

    // The old core still answers: open a note's page and go back.
    let row = screen
        .tree
        .find(Kind::Row, "Shopping list")
        .expect("the row");
    screen.send_event(&Event::Activated { id: row });
    let _ = screen.read_batch_ok(Duration::from_secs(5));
    let opened = screen
        .tree
        .find(Kind::Page, "Shopping list")
        .expect("the note page opened");
    screen.send_event(&Event::Left { id: opened });
    let _ = screen.read_batch_ok(Duration::from_secs(5));
    assert!(screen.tree.find(Kind::Page, "Shopping list").is_none());
    assert!(screen.tree.find(Kind::Sheet, "").is_some());

    let mended = titled.replace("page(\"Errands\")", "page(\"Fixed\")");
    tool.work.write(path, &mended);
    wait_reload(&mut tool, &mut screen, "Fixed");
    let field = screen.tree.find(Kind::Field, "Name").expect("Name");
    assert_eq!(screen.tree.view(field).expect("the field").text(), "Half");
    assert!(screen.tree.find(Kind::Sheet, "").is_some());

    let core = tool.core_pid();
    kill_pid(core);
    let died = tool
        .logs
        .wait_for("the core stopped", Duration::from_secs(5));
    assert!(
        died.text.contains("SIGKILL") || died.text.contains("signal"),
        "{}",
        died.text
    );

    let after_kill = mended.replace("page(\"Fixed\")", "page(\"After kill\")");
    tool.work.write(path, &after_kill);
    wait_reload(&mut tool, &mut screen, "After kill");
    let field = screen.tree.find(Kind::Field, "Name").expect("Name");
    assert_eq!(screen.tree.view(field).expect("the field").text(), "Half");
    assert!(screen.tree.find(Kind::Sheet, "").is_some());

    screen
        .client
        .stream
        .write_all(&u32::try_from(FRAME_LIMIT + 1).expect("fits").to_le_bytes())
        .expect("writes a bad length");
    tool.logs.wait_for("over the limit", Duration::from_secs(5));
    screen.client.expect_closed(Duration::from_secs(5));
}

fn read_until<F: Fn(&ferrux_headless::Headless) -> bool>(
    screen: &mut Screen,
    what: &str,
    timeout: Duration,
    ready: F,
) -> usize {
    let deadline = Instant::now() + timeout;
    let mut count = 0;
    loop {
        if ready(&screen.tree) {
            return count;
        }
        let remaining = deadline.saturating_duration_since(Instant::now());
        assert!(!remaining.is_zero(), "no {what}; tree:\n{}", screen.tree);
        match screen.read_batch(remaining) {
            Ok(_) => count += 1,
            Err(error) => panic!("no {what}: {error}\n{}", screen.tree),
        }
    }
}

fn open_sheet_half(screen: &mut Screen) {
    let add = screen.tree.find(Kind::Action, "Add").expect("Add");
    screen.send_event(&Event::Activated { id: add });
    read_until(screen, "the sheet", Duration::from_secs(5), |tree| {
        tree.find(Kind::Sheet, "").is_some()
    });
    let field = screen.tree.find(Kind::Field, "Name").expect("Name");
    let edit = screen.tree.type_text(field, "Half");
    screen.send_event(&edit);
    let mut read = false;
    loop {
        let timeout = if read {
            Duration::from_millis(150)
        } else {
            Duration::from_secs(5)
        };
        match screen.read_batch(timeout) {
            Ok(_) => read = true,
            Err(error)
                if read
                    && matches!(
                        error.kind(),
                        std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                    ) =>
            {
                break;
            }
            Err(error) => panic!("no answer to the half name: {error}\n{}", screen.tree),
        }
    }
    assert!(half_is_there(&screen.tree), "{}", screen.tree);
}

fn half_is_there(tree: &ferrux_headless::Headless) -> bool {
    tree.find(Kind::Row, "Shopping list").is_some()
        && tree.find(Kind::Sheet, "").is_some()
        && tree
            .find(Kind::Field, "Name")
            .is_some_and(|id| tree.view(id).expect("the field").text() == "Half")
}

fn theatre_contracts(work: &Workspace) -> Vec<(String, u64)> {
    let text = work.read("examples/theatre/ios/App/Bindings.swift");
    let mut name = String::new();
    let mut contracts = Vec::new();
    for line in text.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("public static let name = \"")
            && let Some(end) = rest.find('"')
        {
            rest[..end].clone_into(&mut name);
        }
        if let Some(rest) = trimmed.split("Origin(bindings: 0x").nth(1)
            && let Some(end) = rest.find(',')
        {
            let fingerprint = u64::from_str_radix(&rest[..end], 16).expect("a fingerprint");
            contracts.push((name.clone(), fingerprint));
        }
    }
    assert_eq!(contracts.len(), 2, "two theatre contracts");
    contracts
}

#[test]
#[ignore = "builds the app in a temporary workspace; run with --ignored"]
fn the_real_contracts_of_theatre_are_asked_before_a_core_starts() {
    let tool = Tool::launch_app("theatre-contracts", "theatre");
    let contracts = theatre_contracts(&tool.work);
    let port = tool.port;
    let secret = tool.secret.clone();
    let refs: Vec<(&str, u64)> = contracts
        .iter()
        .map(|(name, fingerprint)| (name.as_str(), *fingerprint))
        .collect();

    let mut wrong = Client::connect(port);
    let bad: Vec<(&str, u64)> = vec![(refs[0].0, refs[0].1 ^ 1), (refs[1].0, refs[1].1)];
    wrong.send_hello(&secret, ferrux_protocol::WIRE_VERSION, &bad);
    let sentence = refusal(&mut wrong, Duration::from_secs(5));
    assert!(sentence.contains("SeatingPlan"), "{sentence}");
    assert!(
        sentence.contains("cargo run -p theatre --bin bindings"),
        "{sentence}"
    );
    wrong.expect_closed(Duration::from_secs(2));

    let mut screen = Screen::connect_contracts(port, &secret, &refs);
    screen.wait_for("the theatre", WAIT, |tree| {
        has_page(tree, "Tonight") && tree.find(Kind::Custom, "Seats").is_some()
    });
}

#[test]
#[ignore = "builds the app in a temporary workspace; run with --ignored"]
fn an_app_that_prints_does_not_enter_the_frame_stream() {
    let mut tool = Tool::launch_with("prints", "notes", |work| {
        let path = "examples/notes/src/lib.rs";
        let source = work.read(path);
        let with_print = source.replace(
            "pub fn launch() -> App {\n",
            "pub fn launch() -> App {\n    println!(\"ferrux-dev-print-marker\");\n",
        );
        assert_ne!(with_print, source);
        work.write(path, &with_print);
        Vec::new()
    });
    let secret = tool.secret.clone();
    let mut screen = Screen::connect(tool.port, &secret);
    screen.wait_for("the notes", WAIT, |tree| {
        tree.find(Kind::Row, "Shopping list").is_some()
    });
    let line = tool
        .logs
        .wait_for("ferrux-dev-print-marker", Duration::from_secs(5));
    assert!(line.text.contains("ferrux-dev-print-marker"));
}

#[test]
#[ignore = "builds the app in a temporary workspace; run with --ignored"]
fn a_renderer_that_leaves_comes_back_to_the_sheet_and_half_name_in_the_first_batches() {
    let mut tool = Tool::launch("reconnect");
    let (port, secret) = (tool.port, tool.secret.clone());
    let mut first = Screen::connect(port, &secret);
    let first_batches = read_until(&mut first, "the notes", WAIT, |tree| {
        tree.find(Kind::Row, "Shopping list").is_some()
    });
    open_sheet_half(&mut first);
    drop(first);
    let left = tool.logs.wait_for("the renderer disconnected", WAIT);
    assert!(left.text.contains("disconnected"), "{}", left.text);

    let mut second = Screen::connect(port, &secret);
    let second_batches = read_until(
        &mut second,
        "the kept sheet",
        Duration::from_secs(15),
        half_is_there,
    );
    assert_eq!(
        second_batches, first_batches,
        "a fresh core shows the kept state in as many batches as a fresh launch"
    );
    assert_eq!(
        second
            .tree
            .view(second.tree.find(Kind::Field, "Name").expect("Name"))
            .expect("the field")
            .text(),
        "Half"
    );
}

#[test]
#[ignore = "builds the app in a temporary workspace; run with --ignored"]
fn a_newer_renderer_with_the_right_secret_takes_the_place_of_the_old_one() {
    let tool = Tool::launch("takeover");
    let (port, secret) = (tool.port, tool.secret.clone());
    let mut first = Screen::connect(port, &secret);
    first.wait_for("the notes", WAIT, |tree| {
        tree.find(Kind::Row, "Shopping list").is_some()
    });
    open_sheet_half(&mut first);

    let mut wrong = Client::connect(port);
    wrong.send_bytes(&secret_bytes(&wrong_secret_hex()));
    wrong.expect_closed(Duration::from_secs(2));
    let _silent = Client::connect(port);

    let mut second = Screen::connect(port, &secret);
    read_until(
        &mut second,
        "the taken place",
        Duration::from_secs(15),
        half_is_there,
    );
    first.client.expect_closed(Duration::from_secs(5));
}

#[test]
#[ignore = "builds the app in a temporary workspace; run with --ignored"]
fn a_library_that_does_not_load_leaves_the_old_app_running() {
    let mut tool = Tool::launch("load-fail");
    let (port, secret) = (tool.port, tool.secret.clone());
    let mut screen = Screen::connect(port, &secret);
    screen.wait_for("the notes", WAIT, |tree| {
        tree.find(Kind::Row, "Shopping list").is_some()
    });
    let path = "examples/notes/src/lib.rs";
    let original = tool.work.read(path);
    let broken = original.replace("ferrux_ffi::export!(launch);\n", "");
    assert_ne!(broken, original);
    tool.work.write(path, &broken);
    let failed = tool.logs.wait_for("the new library did not load", WAIT);
    assert!(
        failed.text.contains("the old app is still running"),
        "{}",
        failed.text
    );

    let row = screen
        .tree
        .find(Kind::Row, "Shopping list")
        .expect("the row");
    screen.send_event(&Event::Activated { id: row });
    read_until(
        &mut screen,
        "the old core's page",
        Duration::from_secs(5),
        |tree| tree.find(Kind::Page, "Shopping list").is_some(),
    );

    tool.work.write(path, &original);
    tool.logs.wait_for("ferrux dev: core ready in ", WAIT);
}

const STUCK: &str = r#"use std::time::Duration;

use ferrux::{App, Signal, action, kept, page, stack};

fn launch() -> App {
    App::launch(|| {
        let taps = kept("taps", 0_u32);
        let bump = {
            let taps = taps.clone();
            move || taps.update(|value| *value += 1)
        };
        let hang = {
            let taps = taps.clone();
            move || {
                taps.update(|value| *value += 100);
                std::thread::sleep(Duration::from_secs(30));
            }
        };
        let title = {
            let taps = taps.clone();
            move || format!("{} taps", taps.get())
        };
        let nowhere = Signal::new(Vec::<()>::new());
        stack(
            page(title)
                .action(action("Bump", bump))
                .action(action("Hang", hang)),
            &nowhere,
            |()| page(""),
        )
    })
}

ferrux_ffi::export!(launch);
"#;

#[test]
#[ignore = "builds the app in a temporary workspace; run with --ignored"]
fn a_core_that_does_not_answer_a_save_starts_the_next_core_from_the_last_bytes() {
    let mut tool = Tool::launch_with("save-timeout", "stuck", |work| {
        work.add_app("stuck", STUCK);
        Vec::new()
    });
    let (port, secret) = (tool.port, tool.secret.clone());
    let mut screen = Screen::connect(port, &secret);
    read_until(&mut screen, "the first page", WAIT, |tree| {
        has_page(tree, "0 taps")
    });
    let bump = screen.tree.find(Kind::Action, "Bump").expect("Bump");
    screen.send_event(&Event::Activated { id: bump });
    read_until(&mut screen, "the bump", Duration::from_secs(5), |tree| {
        has_page(tree, "1 taps")
    });

    let path = "examples/stuck/src/lib.rs";
    tool.work
        .write(path, &format!("{STUCK}\n// first reload\n"));
    tool.logs.wait_for("ferrux dev: built in ", WAIT);
    tool.logs
        .wait_for("ferrux dev: core ready in ", Duration::from_secs(30));
    let _ = screen.read_batch_ok(Duration::from_secs(5));
    assert!(has_page(&screen.tree, "1 taps"), "{}", screen.tree);

    let hang = screen.tree.find(Kind::Action, "Hang").expect("Hang");
    screen.send_event(&Event::Activated { id: hang });
    std::thread::sleep(Duration::from_millis(100));
    tool.work
        .write(path, &format!("{STUCK}\n// second reload\n"));
    tool.logs
        .wait_for("did not answer a save", Duration::from_secs(10));
    tool.logs.wait_for("ferrux dev: built in ", WAIT);
    tool.logs
        .wait_for("ferrux dev: core ready in ", Duration::from_secs(30));
    let _ = screen.read_batch_ok(Duration::from_secs(5));
    assert!(has_page(&screen.tree, "1 taps"), "{}", screen.tree);
    assert!(!has_page(&screen.tree, "101 taps"), "{}", screen.tree);
}

#[test]
#[ignore = "builds the app in a temporary workspace; run with --ignored"]
fn a_build_that_is_already_old_is_not_shown() {
    let mut env_setup = None;
    let mut tool = Tool::launch_with("stale-build", "notes", |work| {
        let wrapper = work.root.join("rustc-wrapper.sh");
        let marker = work.root.join("slow-marker");
        let done = work.root.join("rustc-done");
        let script = format!(
            "#!/bin/sh\n\"$@\"\nstatus=$?\nif [ -f \"{}\" ]; then\n  touch \"{}\"\n  sleep 1\nfi\nexit $status\n",
            marker.display(),
            done.display()
        );
        fs::write(&wrapper, script).expect("the wrapper");
        let mut permissions = fs::metadata(&wrapper).expect("the wrapper").permissions();
        permissions.set_mode(0o755);
        fs::set_permissions(&wrapper, permissions).expect("an executable wrapper");
        env_setup = Some((marker, done));
        vec![(
            "RUSTC_WRAPPER".to_owned(),
            wrapper.to_string_lossy().into_owned(),
        )]
    });
    let (marker, done) = env_setup.expect("the wrapper paths");
    let (port, secret) = (tool.port, tool.secret.clone());
    let mut screen = Screen::connect(port, &secret);
    screen.wait_for("the notes", WAIT, |tree| {
        tree.find(Kind::Row, "Shopping list").is_some()
    });

    fs::write(&marker, "").expect("the marker");
    let path = "examples/notes/src/pages.rs";
    let original = tool.work.read(path);
    let endless = original.replace(
        "pub(crate) fn root(state: &State) -> Tabs {",
        "pub(crate) fn root(state: &State) -> Tabs {\n    loop {}",
    );
    assert_ne!(endless, original);
    tool.work.write(path, &endless);
    tool.logs.wait_for("ferrux dev: change noticed", WAIT);
    let deadline = Instant::now() + Duration::from_secs(30);
    while !done.exists() {
        assert!(
            Instant::now() < deadline,
            "rustc never finished the first save"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
    let mended = original.replace("page(\"Notes\")", "page(\"Mended\")");
    tool.work.write(path, &mended);
    let stale = tool
        .logs
        .wait_for("source changed while building", Duration::from_secs(15));
    assert!(stale.text.contains("building again"), "{}", stale.text);
    screen.wait_for("the mended title", WAIT, |tree| has_page(tree, "Mended"));
    assert!(screen.tree.find(Kind::Page, "Notes").is_none());
}

const BIG: &str = r#"use ferrux::{App, Signal, action, page, section, stack};

const MARK: &str = "One";

fn launch() -> App {
    App::launch(|| {
        let count = Signal::new(0_u64);
        let huge = {
            let count = count.clone();
            move || {
                let n = count.get();
                format!("{MARK} {n} {}", "x".repeat(2 * 1024 * 1024))
            }
        };
        let grow = {
            let count = count.clone();
            move || count.update(|n| *n += 1)
        };
        let title = {
            let count = count.clone();
            move || format!("{MARK} {}", count.get())
        };
        let nowhere = Signal::new(Vec::<()>::new());
        stack(
            page(title)
                .action(action("Grow", grow))
                .content(section().detail(huge)),
            &nowhere,
            |()| page(""),
        )
    })
}

ferrux_ffi::export!(launch);
"#;

#[test]
#[ignore = "builds the app in a temporary workspace; run with --ignored"]
fn a_late_renderer_is_disconnected_and_the_tool_keeps_noticing_saves() {
    let mut tool = Tool::launch_with("late", "big", |work| {
        work.add_app("big", BIG);
        Vec::new()
    });
    let (port, secret) = (tool.port, tool.secret.clone());
    let mut screen = Screen::connect(port, &secret);
    read_until(&mut screen, "the big page", WAIT, |tree| {
        has_page(tree, "One 0")
    });
    let grow = screen.tree.find(Kind::Action, "Grow").expect("Grow");
    for _ in 0..5 {
        screen.send_event(&Event::Activated { id: grow });
    }
    let late = tool
        .logs
        .wait_for("did not read within", Duration::from_secs(10));
    assert!(late.text.contains("disconnected"), "{}", late.text);

    let path = "examples/big/src/lib.rs";
    let original = tool.work.read(path);
    let next = original.replace("const MARK: &str = \"One\";", "const MARK: &str = \"Two\";");
    tool.work.write(path, &next);
    tool.logs.wait_for("ferrux dev: change noticed", WAIT);
    tool.logs.wait_for("ferrux dev: built in ", WAIT);

    let mut fresh = Screen::connect(port, &secret);
    fresh.wait_for("the new library", WAIT, |tree| has_page(tree, "Two 0"));
}

#[test]
#[ignore = "builds the app in a temporary workspace; run with --ignored"]
fn a_core_that_does_not_read_its_input_does_not_stop_the_tool() {
    let mut tool = Tool::launch("stopped-core");
    let (port, secret) = (tool.port, tool.secret.clone());
    let mut screen = Screen::connect(port, &secret);
    screen.wait_for("the notes", WAIT, |tree| {
        tree.find(Kind::Row, "Shopping list").is_some()
    });
    open_sheet_half(&mut screen);
    let field = screen.tree.find(Kind::Field, "Name").expect("Name");
    let core = tool.core_pid();
    stop_pid(core);
    let huge = Event::TextEdited {
        id: field,
        text: "x".repeat(10 * 1024 * 1024),
        revision: 999,
    };
    screen.client.send(&huge.encode());

    let path = "examples/notes/src/pages.rs";
    let original = tool.work.read(path);
    let changed = original.replace("page(\"Notes\")", "page(\"Recovered\")");
    assert_ne!(changed, original);
    tool.work.write(path, &changed);
    tool.logs.wait_for("ferrux dev: change noticed", WAIT);
    tool.logs.wait_for("ferrux dev: built in ", WAIT);
    tool.logs
        .wait_for("ferrux dev: core ready in ", Duration::from_secs(15));
    screen.wait_for("the recovered title", Duration::from_secs(10), |tree| {
        has_page(tree, "Recovered")
    });
}
