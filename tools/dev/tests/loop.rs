//! The whole computer side, with no window: a real tool, a copy of notes and
//! the headless renderer over the real socket.

mod common;

use std::io::Write as _;
use std::time::Duration;

use ferrux_protocol::{Event, Kind, WIRE_VERSION};

use common::{Client, FRAME_LIMIT, Screen, Tool, has_page, kill_pid, wrong_secret_hex};

const WAIT: Duration = Duration::from_secs(60);

fn hello_refusals(port: u16, secret: &str) {
    {
        let mut wrong = Client::connect(port);
        wrong.send_hello(&wrong_secret_hex(), WIRE_VERSION, &[]);
        wrong.expect_closed(Duration::from_secs(2));
    }
    {
        let mut old_version = Client::connect(port);
        old_version.send_hello(secret, WIRE_VERSION + 1, &[]);
        let sentence = String::from_utf8(
            old_version
                .read_frame(Duration::from_secs(2))
                .expect("a refusal"),
        )
        .expect("text");
        assert!(sentence.contains("wire version"), "{sentence}");
        assert!(sentence.contains("cargo build"), "{sentence}");
        old_version.expect_closed(Duration::from_secs(2));
    }
    {
        let mut wrong_contract = Client::connect(port);
        wrong_contract.send_hello(secret, WIRE_VERSION, &[("Missing", 7)]);
        let sentence = String::from_utf8(
            wrong_contract
                .read_frame(Duration::from_secs(2))
                .expect("a refusal"),
        )
        .expect("text");
        assert!(sentence.contains("Missing"), "{sentence}");
        assert!(
            sentence.contains("cargo run -p notes --bin bindings"),
            "{sentence}"
        );
        wrong_contract.expect_closed(Duration::from_secs(2));
    }
}

#[test]
#[ignore = "builds notes in a temporary workspace; run with cargo test -p ferrux-dev -- --ignored"]
fn the_computer_side_reloads_a_running_app() {
    let mut tool = Tool::launch("loop");
    let (port, secret) = (tool.port, tool.secret.clone());

    hello_refusals(port, &secret);
    std::thread::sleep(Duration::from_millis(50));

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
    tool.logs.wait_for("ferrux dev: built in ", WAIT);
    tool.logs
        .wait_for("ferrux dev: core ready in ", Duration::from_secs(30));
    screen.wait_for("the new title", Duration::from_secs(10), |tree| {
        has_page(tree, "Errands")
    });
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
    tool.logs.wait_for("ferrux dev: built in ", WAIT);
    tool.logs
        .wait_for("ferrux dev: core ready in ", Duration::from_secs(30));
    screen.wait_for("the mended title", Duration::from_secs(10), |tree| {
        has_page(tree, "Fixed")
    });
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
    tool.logs.wait_for("ferrux dev: built in ", WAIT);
    tool.logs
        .wait_for("ferrux dev: core ready in ", Duration::from_secs(30));
    screen.wait_for(
        "the app after a dead core",
        Duration::from_secs(10),
        |tree| has_page(tree, "After kill"),
    );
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
