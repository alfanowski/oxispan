use ferrux_protocol::{Answer, File};

use super::{Outcome, Request, Sealed, ask_only, status};
use crate::components::Action;
use crate::dynamic::Dynamic;
use crate::elsewhere::OnlyOn;

#[derive(Clone, Debug)]
struct EditVideo {
    file: File,
}

impl Sealed for EditVideo {}

impl Request for EditVideo {
    type Answer = Vec<File>;

    fn wire(&self) -> ferrux_protocol::Request {
        ferrux_protocol::Request::EditVideo {
            file: self.file.clone(),
        }
    }

    fn receive(&self, answer: &Answer) -> Option<Outcome<Self::Answer>> {
        match answer {
            Answer::Files(files) => Some(Outcome::Done(files.clone())),
            other => status(other),
        }
    }
}

/// An action called `title` that edits `file` in the system video editor.
///
/// Only iOS has this request, so this returns [`OnlyOn`] and the page says
/// what the other system shows.
pub fn edit_video(
    title: impl Into<Dynamic<String>>,
    file: File,
    then: impl Fn(Outcome<Vec<File>>) + 'static,
) -> OnlyOn<Action> {
    ask_only(title, EditVideo { file }, then)
}
