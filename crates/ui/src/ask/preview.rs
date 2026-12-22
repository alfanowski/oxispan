use ferrux_protocol::{Answer, File, MAX_FILES};

use super::{Outcome, Request, Sealed, status};

/// Preview files in the system's quick look.
#[derive(Clone, Debug)]
pub struct Preview {
    files: Vec<File>,
}

/// Previews `files` in the system's quick look.
///
/// # Panics
///
/// When `files` is empty, or longer than [`MAX_FILES`].
#[must_use]
pub fn preview(files: impl IntoIterator<Item = File>) -> Preview {
    let files: Vec<File> = files.into_iter().collect();
    assert!(
        !files.is_empty() && files.len() <= MAX_FILES,
        "a preview shows between 1 and {MAX_FILES} files"
    );
    Preview { files }
}

impl Sealed for Preview {}

impl Request for Preview {
    type Answer = ();

    fn wire(&self) -> ferrux_protocol::Request {
        ferrux_protocol::Request::Preview {
            files: self.files.clone(),
        }
    }

    fn receive(&self, answer: &Answer) -> Option<Outcome<Self::Answer>> {
        match answer {
            Answer::Nothing => Some(Outcome::Done(())),
            other => status(other),
        }
    }
}
