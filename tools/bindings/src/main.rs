//! Writes the bindings of the framework's own components:
//!
//! ```text
//! cargo run -p ferrux-bindings
//! ```

use std::path::Path;
use std::process::ExitCode;

use ferrux::custom::Component;
use ferrux_bindings::{Bindings, Owner};
use ferrux_chart::Chart;

fn main() -> ExitCode {
    let platforms = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../platforms");
    Bindings {
        contracts: &[Chart::CONTRACT],
        owner: Owner::Library {
            module: "CFerruxChart",
        },
        command: "cargo run -p ferrux-bindings",
        header: &platforms.join("ios/Sources/CFerruxChart/Chart.h"),
        swift: &platforms.join("ios/Sources/FerruxChart/Chart.swift"),
        kotlin: &platforms.join("android/chart/src/main/kotlin/dev/ferrux/custom/Chart.kt"),
    }
    .main()
}
