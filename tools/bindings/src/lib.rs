//! Writes the native side of custom components from their contracts.
//!
//! `ferrux_ffi::component!` leaves a [`Contract`] in the Rust code. From it
//! come three files: a C header with the geometry, and in Swift and in Kotlin
//! the data, the events and the interface that a drawing has to satisfy.
//!
//! An app has a small binary that calls [`Bindings::main`]. Its Xcode and
//! Gradle builds run it before they compile. If one does not, the renderer finds
//! out when it starts: the bindings hold the fingerprint of the contract.

#![allow(
    clippy::format_collect,
    reason = "a few kilobytes, written when a contract changes: what matters is that the text can be read here"
)]

mod header;
mod kotlin;
mod names;
mod swift;

use std::path::Path;
use std::process::ExitCode;
use std::{env, fs, io};

use ferrux::custom::{Contract, Record, Shape};

/// What to write, and where.
#[derive(Clone, Copy, Debug)]
pub struct Bindings<'a> {
    /// The components declared here.
    pub contracts: &'a [Contract],
    /// Who draws them.
    pub owner: Owner<'a>,
    /// What writes these files again, from the root of the repository. They
    /// say it, and so does a renderer that finds them out of date.
    pub command: &'a str,
    /// The C header.
    pub header: &'a Path,
    /// The Swift file.
    pub swift: &'a Path,
    /// The Kotlin file.
    pub kotlin: &'a Path,
}

/// Who draws some components.
#[derive(Clone, Copy, Debug)]
pub enum Owner<'a> {
    /// An app. It gets a list of every drawing it needs, its own and those of
    /// the `libraries` it uses, each with its Swift module: one that is
    /// missing does not compile. Its Swift sees the header as its bridging
    /// header.
    App {
        /// The components that come from elsewhere.
        libraries: &'a [(&'a str, Contract)],
    },
    /// A library, whose header is in the C module of this name.
    Library {
        /// The module.
        module: &'a str,
    },
}

impl Bindings<'_> {
    /// Writes the files that are out of date, or with `--check` only names
    /// them, and fails if there are any.
    pub fn main(&self) -> ExitCode {
        let check = env::args().any(|argument| argument == "--check");
        let mut code = ExitCode::SUCCESS;
        for (path, text) in self.files() {
            match refresh(path, &text, check) {
                Ok(false) => {}
                Ok(true) if check => {
                    eprintln!("{} is out of date", path.display());
                    code = ExitCode::FAILURE;
                }
                Ok(true) => println!("{}", path.display()),
                Err(error) => {
                    eprintln!("{}: {error}", path.display());
                    code = ExitCode::FAILURE;
                }
            }
        }
        code
    }

    /// Heads every file.
    fn notice(&self) -> String {
        format!(
            "// Written by `{}` from the Rust declaration. Change that, not this.\n",
            self.command
        )
    }

    fn files(&self) -> [(&Path, String); 3] {
        [
            (self.header, header::write(self)),
            (self.swift, swift::write(self)),
            (self.kotlin, kotlin::write(self)),
        ]
    }

    /// The records that the contracts hold, each once, before who holds it.
    ///
    /// # Panics
    ///
    /// When two different records have the same name: Swift and Kotlin would
    /// see both in the same place.
    fn records(&self) -> Vec<Record> {
        fn collect(shape: Shape, found: &mut Vec<Record>) {
            match shape {
                Shape::List(item) | Shape::Optional(item) => collect(*item, found),
                Shape::Record(record) => {
                    fields(record, found);
                    match found.iter().find(|known| known.name == record.name) {
                        None => found.push(record),
                        Some(known) => assert_eq!(
                            format!("{known:?}"),
                            format!("{record:?}"),
                            "two different records are called {}",
                            record.name
                        ),
                    }
                }
                Shape::Flag | Shape::Number | Shape::Index | Shape::Text => {}
            }
        }
        fn fields(record: Record, found: &mut Vec<Record>) {
            for field in record.fields {
                collect(field.shape, found);
            }
        }
        let mut found = Vec::new();
        for contract in self.contracts {
            fields(contract.data, &mut found);
            for event in contract.events {
                fields(*event, &mut found);
            }
        }
        found
    }
}

/// Whether the file at `path` is not `text`. Unless this is only a `check`,
/// then it becomes `text`; a file already right is left alone, so that nothing
/// is compiled again because of it.
fn refresh(path: &Path, text: &str, check: bool) -> io::Result<bool> {
    let current = match fs::read_to_string(path) {
        Ok(current) => Some(current),
        Err(error) if error.kind() == io::ErrorKind::NotFound => None,
        Err(error) => return Err(error),
    };
    let stale = current.as_deref() != Some(text);
    if stale && !check {
        if let Some(folder) = path.parent() {
            fs::create_dir_all(folder)?;
        }
        fs::write(path, text)?;
    }
    Ok(stale)
}
