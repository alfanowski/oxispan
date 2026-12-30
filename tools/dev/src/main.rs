//! `ferrux dev`: runs an app's core on the computer and reloads it on save.

mod android;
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
    let result = match arguments.as_slice() {
        [app] if !app.starts_with('-') => session::run(app.clone()),
        [app, flag, package]
            if !app.starts_with('-') && flag == "--android" && !package.starts_with('-') =>
        {
            android::run(app, package)
        }
        _ => {
            eprintln!("usage: ferrux-dev <app> [--android <package>]");
            return ExitCode::FAILURE;
        }
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("ferrux dev: {error}");
            ExitCode::FAILURE
        }
    }
}
