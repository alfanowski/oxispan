//! `ferrux dev`: runs an app's core on the computer and reloads it on save.

mod compile;
mod core;
mod cores;
mod depinfo;
mod frame;
mod hello;
mod ids;
mod message;
mod net;
mod renderer;
mod screen;
mod secret;
mod session;
mod splice;
mod view;
mod watch;

use std::path::Path;
use std::process::ExitCode;

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    if arguments.first().map(String::as_str) == Some("__core") {
        let Some(library) = arguments.get(1) else {
            eprintln!("ferrux dev: the core child needs a library path");
            return ExitCode::FAILURE;
        };
        return match ferrux_ffi::loader::run(Path::new(library)) {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("ferrux dev: the core child failed: {error}");
                ExitCode::FAILURE
            }
        };
    }
    match arguments.as_slice() {
        [app] if !app.starts_with('-') => match session::run(app.clone()) {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("ferrux dev: {error}");
                ExitCode::FAILURE
            }
        },
        _ => {
            eprintln!("usage: ferrux-dev <app>");
            ExitCode::FAILURE
        }
    }
}
