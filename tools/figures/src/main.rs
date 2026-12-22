//! Draws every figure of the documentation, in light and dark.
//!
//! ```text
//! cargo run -p figures            # write them to docs/figures
//! cargo run -p figures -- --check # fail if one is out of date
//! ```
//!
//! Nothing in them is typed in by hand if the code knows it: the sizes come
//! from real batches, the components from the protocol.

#![expect(clippy::cast_precision_loss, reason = "coordinates are far below 2^52")]

mod chart;
mod components;
mod field;
mod measure;
mod platforms;
mod svg;
mod theme;
mod turn;
mod wordmark;

use std::path::PathBuf;
use std::process::ExitCode;
use std::{env, fs, io};

use theme::Theme;

type Draw = fn(&Theme) -> String;

const FIGURES: [(&str, Draw); 6] = [
    ("hero", field::hero),
    ("mark", field::mark),
    ("platforms", platforms::draw),
    ("turn", turn::draw),
    ("change", chart::draw),
    ("components", components::draw),
];

fn main() -> io::Result<ExitCode> {
    let check = env::args().any(|argument| argument == "--check");
    let directory = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../docs/figures");
    let mut outdated = false;
    for (name, draw) in FIGURES {
        for theme in [Theme::LIGHT, Theme::DARK] {
            let path = directory.join(format!("{name}-{}.svg", theme.name));
            let figure = draw(&theme);
            if !check {
                fs::write(path, figure)?;
            } else if fs::read_to_string(&path).ok().as_ref() != Some(&figure) {
                eprintln!("{name}-{}.svg is out of date", theme.name);
                outdated = true;
            }
        }
    }
    if outdated {
        eprintln!("Run `cargo run -p figures`.");
        return Ok(ExitCode::FAILURE);
    }
    Ok(ExitCode::SUCCESS)
}
