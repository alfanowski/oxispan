//! Writes the Swift and Kotlin sides of the theatre's components. Xcode and
//! Gradle run it before they compile.

use std::path::Path;
use std::process::ExitCode;

use oxispan::custom::Component;
use oxispan_bindings::Bindings;
use theatre::{Chart, SeatingPlan};

fn main() -> ExitCode {
    let app = Path::new(env!("CARGO_MANIFEST_DIR"));
    Bindings {
        contracts: &[SeatingPlan::CONTRACT, Chart::CONTRACT],
        command: "cargo run -p theatre --bin bindings",
        header: &app.join("ios/App/Bindings.h"),
        swift: &app.join("ios/App/Bindings.swift"),
        kotlin: &app.join("android/src/main/kotlin/dev/oxispan/custom/Bindings.kt"),
    }
    .main()
}
