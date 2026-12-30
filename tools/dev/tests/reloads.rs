//! Measures twenty edits of notes' title from save to the headless renderer.

mod common;

use std::time::{Duration, Instant};

use ferrux_protocol::Kind;

use common::{Screen, Tool, has_page};

const WAIT: Duration = Duration::from_secs(60);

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
#[ignore = "builds notes twenty times in a temporary workspace; run with cargo test -p ferrux-dev --test reloads -- --ignored --nocapture"]
fn twenty_reloads_from_save_to_applied_batch() {
    let mut tool = Tool::launch("reloads");
    let secret = tool.secret.clone();
    let mut screen = Screen::connect(tool.port, &secret);
    screen.wait_for("the notes", WAIT, |tree| {
        tree.find(Kind::Row, "Shopping list").is_some()
    });
    let path = "examples/notes/src/pages.rs";
    let original = tool.work.read(path);
    let mut source = original.clone();
    let mut title = "Notes".to_owned();

    let mut totals = Vec::new();
    let mut notice_samples = Vec::new();
    let mut build_samples = Vec::new();
    let mut core_samples = Vec::new();
    let mut apply_samples = Vec::new();

    for round in 1..=20 {
        let next = format!("Title {round}");
        let swapped = source.replace(&format!("page(\"{title}\")"), &format!("page(\"{next}\")"));
        assert_ne!(swapped, source, "the title was in the source");
        source = swapped;
        let saved = Instant::now();
        tool.work.write(path, &source);
        let sensed = tool.logs.wait_for("ferrux dev: change noticed", WAIT);
        let built = tool.logs.wait_for("ferrux dev: built in ", WAIT);
        let core = tool
            .logs
            .wait_for("ferrux dev: core ready in ", Duration::from_secs(30));
        screen.wait_for("the reloaded title", Duration::from_secs(10), |tree| {
            has_page(tree, &next)
        });
        let applied = Instant::now();
        assert!(
            core.at >= saved,
            "stale core line on round {round}: core {:?} saved {:?}",
            core.at.duration_since(saved),
            applied.duration_since(saved)
        );
        totals.push(applied.duration_since(saved).as_secs_f64() * 1000.0);
        notice_samples.push(sensed.at.duration_since(saved).as_secs_f64() * 1000.0);
        build_samples.push(millis(&built.text, "built in "));
        core_samples.push(millis(&core.text, "core ready in "));
        apply_samples.push(applied.duration_since(core.at).as_secs_f64() * 1000.0);
        // Let the new core finish loading the notes before the next save, so
        // every round measures one reload and not a background turn.
        screen.wait_for("the reloaded notes", Duration::from_secs(10), |tree| {
            tree.find(Kind::Row, "Shopping list").is_some()
        });
        title = next;
    }

    println!(
        "20 reloads (ms): total median {:.1} worst {:.1}; notice median {:.1} worst {:.1}; build median {:.1} worst {:.1}; core median {:.1} worst {:.1}; apply median {:.1} worst {:.1}",
        median(&totals),
        worst(&totals),
        median(&notice_samples),
        worst(&notice_samples),
        median(&build_samples),
        worst(&build_samples),
        median(&core_samples),
        worst(&core_samples),
        median(&apply_samples),
        worst(&apply_samples)
    );
    println!(
        "totals: {}",
        totals
            .iter()
            .map(|value| format!("{value:.0}"))
            .collect::<Vec<_>>()
            .join(", ")
    );
}
