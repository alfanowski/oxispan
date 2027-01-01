//! `oxispan dev`: runs an app's core on the computer and reloads it on save.

macro_rules! say {
    ($($arg:tt)*) => {
        eprintln!("oxispan dev: {}", format_args!($($arg)*))
    };
}

mod android;
mod compile;
mod core;
mod depinfo;
mod endpoint;
#[cfg(test)]
mod fake;
mod frame;
mod hello;
mod ids;
mod ios;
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
    eprintln!("usage: oxispan-dev <app> [--android <package> | --ios <bundle>]");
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
    let result = match arguments.as_slice() {
        [app] if !app.starts_with('-') => session::run(app.clone(), |_, _| Ok(())),
        [app, flag, package] if !app.starts_with('-') && !package.starts_with('-') => {
            let join: fn(&str, u16, &str) -> Result<(), String> = match flag.as_str() {
                "--android" => android::join,
                "--ios" => ios::join,
                _ => return usage(),
            };
            session::run(app.clone(), |port, secret| join(package, port, secret))
        }
        _ => return usage(),
    };
    finish(result, "")
}
