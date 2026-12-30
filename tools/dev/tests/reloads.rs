//! Measures twenty edits of an app's title from save to the headless renderer,
//! and the gap from the old core's last answer to the new core's first batch.

mod common;

use std::time::{Duration, Instant};

use oxispan_protocol::{Event, Kind};

use common::{Screen, Tool, has_page};

const WAIT: Duration = Duration::from_secs(60);

const PING: &str = r#"use oxispan::{App, Signal, action, page, stack};

const TITLE: &str = "Title 0";

fn launch() -> App {
    App::launch(|| {
        let count = Signal::new(0_u32);
        let ping = {
            let count = count.clone();
            move || count.update(|value| *value += 1)
        };
        let title = {
            let count = count.clone();
            move || format!("{} {}", TITLE, count.get())
        };
        let nowhere = Signal::new(Vec::<()>::new());
        stack(
            page(title).action(action("Ping", ping)),
            &nowhere,
            |()| page(""),
        )
    })
}

oxispan_ffi::export!(launch);
"#;

fn millis(text: &str, marker: &str) -> f64 {
    text.split(marker)
        .nth(1)
        .and_then(|rest| rest.split(" ms").next())
        .and_then(|number| number.trim().parse().ok())
        .unwrap_or_else(|| panic!("no milliseconds in {text:?} after {marker:?}"))
}

fn median(values: &[f64]) -> f64 {
    let mut sorted = values.to_vec();
    sorted.sort_by(f64::total_cmp);
    let middle = sorted.len() / 2;
    if sorted.len().is_multiple_of(2) {
        f64::midpoint(sorted[middle - 1], sorted[middle])
    } else {
        sorted[middle]
    }
}

fn worst(values: &[f64]) -> f64 {
    values.iter().copied().fold(f64::NEG_INFINITY, f64::max)
}

#[test]
#[ignore = "builds the app twenty times in a temporary workspace; run with cargo test -p oxispan-dev --test reloads -- --ignored --nocapture"]
fn twenty_reloads_from_save_to_applied_batch() {
    let mut tool = Tool::launch_with("reloads", "ping", |work| {
        work.add_app("ping", PING);
        Vec::new()
    });
    let secret = tool.secret.clone();
    let mut screen = Screen::connect(tool.port, &secret);
    screen.wait_for("the app", WAIT, |tree| has_page(tree, "Title 0 0"));
    let path = "examples/ping/src/lib.rs";
    let mut source = tool.work.read(path);
    let mut title = "Title 0".to_owned();

    let mut totals = Vec::new();
    let mut gaps = Vec::new();
    let mut notice_samples = Vec::new();
    let mut build_samples = Vec::new();
    let mut core_samples = Vec::new();

    for round in 1..=20 {
        let next = format!("Title {round}");
        let swapped = source.replace(
            &format!("const TITLE: &str = \"{title}\""),
            &format!("const TITLE: &str = \"{next}\""),
        );
        assert_ne!(swapped, source, "the title was in the source");
        source = swapped;
        let saved = Instant::now();
        tool.work.write(path, &source);
        let mut last_old = saved;
        let (gap, total) = loop {
            let ping = screen.tree.find(Kind::Action, "Ping").expect("Ping");
            screen.send_event(&Event::Activated { id: ping });
            let _ = screen.read_batch(Duration::from_secs(10)).expect("a batch");
            let answered = Instant::now();
            if has_page(&screen.tree, &format!("{next} 0")) {
                break (
                    (answered - last_old).as_secs_f64() * 1000.0,
                    (answered - saved).as_secs_f64() * 1000.0,
                );
            }
            last_old = answered;
        };
        let sensed = tool.logs.wait_for("oxispan dev: change noticed", WAIT);
        let built = tool.logs.wait_for("oxispan dev: built in ", WAIT);
        let core = tool
            .logs
            .wait_for("oxispan dev: core ready in ", Duration::from_secs(30));
        totals.push(total);
        gaps.push(gap);
        notice_samples.push(sensed.at.duration_since(saved).as_secs_f64() * 1000.0);
        build_samples.push(millis(&built.text, "built in "));
        core_samples.push(millis(&core.text, "core ready in "));
        title = next;
    }

    println!(
        "20 reloads (ms): save to applied median {:.1} worst {:.1}; gap old answer to new first batch median {:.1} worst {:.1}; notice median {:.1} worst {:.1}; build median {:.1} worst {:.1}; core median {:.1} worst {:.1}",
        median(&totals),
        worst(&totals),
        median(&gaps),
        worst(&gaps),
        median(&notice_samples),
        worst(&notice_samples),
        median(&build_samples),
        worst(&build_samples),
        median(&core_samples),
        worst(&core_samples)
    );
    println!(
        "totals: {}",
        totals
            .iter()
            .map(|value| format!("{value:.0}"))
            .collect::<Vec<_>>()
            .join(", ")
    );
    println!(
        "gaps: {}",
        gaps.iter()
            .map(|value| format!("{value:.1}"))
            .collect::<Vec<_>>()
            .join(", ")
    );
}

#[test]
#[ignore = "builds notes twenty times in a temporary workspace; run with cargo test -p oxispan-dev --test reloads -- --ignored --nocapture"]
fn twenty_reloads_of_notes_from_save_to_applied() {
    let mut tool = Tool::launch("notes-reloads");
    let mut screen = tool.connect();
    screen.wait_notes();
    let path = "examples/notes/src/pages.rs";
    let mut source = tool.work.read(path);
    let mut title = "Notes".to_owned();
    let mut totals = Vec::new();
    let mut notice_samples = Vec::new();
    let mut build_samples = Vec::new();
    let mut core_samples = Vec::new();

    for round in 1..=20 {
        let next = format!("Notes {round}");
        let swapped = source.replace(&format!("page(\"{title}\")"), &format!("page(\"{next}\")"));
        assert_ne!(swapped, source, "the page title was in the source");
        source = swapped;
        let saved = Instant::now();
        tool.work.write(path, &source);
        let deadline = saved + WAIT;
        let applied = loop {
            let remaining = deadline.saturating_duration_since(Instant::now());
            assert!(
                !remaining.is_zero(),
                "no reloaded title; tree:\n{}",
                screen.tree
            );
            let _ = screen.read_batch(remaining).expect("a batch");
            if has_page(&screen.tree, &next) {
                break Instant::now();
            }
        };
        let sensed = tool.logs.wait_for("oxispan dev: change noticed", WAIT);
        let built = tool.logs.wait_for("oxispan dev: built in ", WAIT);
        let core = tool
            .logs
            .wait_for("oxispan dev: core ready in ", Duration::from_secs(30));
        totals.push((applied - saved).as_secs_f64() * 1000.0);
        notice_samples.push(sensed.at.duration_since(saved).as_secs_f64() * 1000.0);
        build_samples.push(millis(&built.text, "built in "));
        core_samples.push(millis(&core.text, "core ready in "));
        title = next;
    }

    println!(
        "20 notes reloads (ms): save to applied median {:.1} worst {:.1}; notice median {:.1} worst {:.1}; build median {:.1} worst {:.1}; core median {:.1} worst {:.1}",
        median(&totals),
        worst(&totals),
        median(&notice_samples),
        worst(&notice_samples),
        median(&build_samples),
        worst(&build_samples),
        median(&core_samples),
        worst(&core_samples)
    );
    println!(
        "notes totals: {}",
        totals
            .iter()
            .map(|value| format!("{value:.0}"))
            .collect::<Vec<_>>()
            .join(", ")
    );
}
