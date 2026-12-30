//! `oxispan dev`: runs an app's core on the computer and reloads it on save.

macro_rules! say {
    ($($arg:tt)*) => {
        eprintln!("oxispan dev: {}", format_args!($($arg)*))
    };
}

mod compile;
mod core;
mod depinfo;
mod frame;
mod hello;
mod ids;
mod net;
mod renderer;
mod secret;
mod session;
mod view;
mod watch;

use std::path::Path;
use std::process::ExitCode;

fn finish<E: std::fmt::Display>(result: Result<(), E>, context: &str) -> ExitCode {
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            say!("{context}{error}");
            ExitCode::FAILURE
        }
    }
}

fn usage() -> ExitCode {
    eprintln!("usage: oxispan-dev <app>");
    ExitCode::FAILURE
}

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    if arguments.first().map(String::as_str) == Some("__core") {
        let Some(library) = arguments.get(1) else {
            say!("the core child needs a library path");
            return ExitCode::FAILURE;
        };
        return finish(
            oxispan_ffi::loader::run(Path::new(library)),
            "the core child failed: ",
        );
    }
    let [app] = arguments.as_slice() else {
        return usage();
    };
    if app.starts_with('-') {
        return usage();
    }
    finish(session::run(app.clone()), "")
}
