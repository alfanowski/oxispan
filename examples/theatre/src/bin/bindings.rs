//! Writes the Swift and Kotlin sides of the seating plan. Xcode and Gradle run
//! it before they compile.

use std::path::Path;
use std::process::ExitCode;

use ferrux::custom::Component;
use ferrux_bindings::{Bindings, Owner};
use ferrux_chart::Chart;
use theatre::SeatingPlan;

fn main() -> ExitCode {
    let app = Path::new(env!("CARGO_MANIFEST_DIR"));
    Bindings {
        contracts: &[SeatingPlan::CONTRACT],
        owner: Owner::App {
            libraries: &[("FerruxChart", Chart::CONTRACT)],
        },
        command: "cargo run -p theatre --bin bindings",
        header: &app.join("ios/App/Bindings.h"),
        swift: &app.join("ios/App/Bindings.swift"),
        kotlin: &app.join("android/src/main/kotlin/dev/ferrux/custom/Bindings.kt"),
    }
    .main()
}
