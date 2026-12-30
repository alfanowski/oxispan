//! Asking the system for something, and hearing what came back.
//!
//! One shape covers every request: an [`Action`] whose child is a
//! [`Kind::Ask`](oxispan_protocol::Kind::Ask) node carrying the request. The
//! renderer shows the system's own screen and answers once. Nothing about the
//! open screen lives in the app.

mod compose;
mod files;
mod people;
mod places;
mod web;

pub use compose::{
    AddEvent, ComposeMail, ComposeMessage, add_event, compose_mail, compose_message,
};
pub use files::{
    Share, ShareItem, add_pass, edit_video, pick_file, pick_media, preview, scan, share, take_photo,
};
pub use people::{pick_contact, show_contact, sign_in};
pub use places::{current_location, look_around, show_place};
pub use web::{browse, define};

use std::ffi::OsStr;
use std::path::Path;
use std::rc::Rc;

use oxispan_protocol::{Answer, Contact, Credential, Event, File, Kind, Place, Prop, Refusal};

use crate::components::{Action, action};
use crate::dynamic::Dynamic;
use crate::elsewhere::OnlyOn;
use crate::host::{Describe, Host, Mounted};

/// What came back from a system screen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome<T> {
    /// The user finished, and this is what the system gave.
    Done(T),
    /// The user dismissed the screen without finishing.
    Cancelled,
    /// The screen could not be shown, or did not finish.
    Refused(Refusal),
}

/// A wire request, and the type of its answer.
///
/// Each word builds one: its wire request, how to read its answer, and what
/// kind of action it makes. The requests of one system return
/// [`OnlyOn<Action>`](OnlyOn).
pub struct Request<A, O = Action> {
    wire: oxispan_protocol::Request,
    read: fn(&Answer) -> Option<A>,
    wrap: fn(Action) -> O,
}

impl<A, O> Clone for Request<A, O> {
    fn clone(&self) -> Self {
        Self {
            wire: self.wire.clone(),
            read: self.read,
            wrap: self.wrap,
        }
    }
}

/// Reads the success payload of a request's answer.
trait FromAnswer: Sized {
    fn read(answer: &Answer) -> Option<Self>;
}

macro_rules! from_answer {
    ($type:ty => $answer:ident) => {
        impl FromAnswer for $type {
            fn read(answer: &Answer) -> Option<Self> {
                matches!(answer, Answer::$answer).then_some(())
            }
        }
    };
    ($type:ty => $answer:ident($value:ident)) => {
        impl FromAnswer for $type {
            fn read(answer: &Answer) -> Option<Self> {
                match answer {
                    Answer::$answer($value) => Some($value.clone()),
                    _ => None,
                }
            }
        }
    };
}

from_answer!(() => Nothing);
from_answer!(Contact => Contact(contact));
from_answer!(Place => Place(place));
from_answer!(Credential => Credential(credential));

impl FromAnswer for File {
    fn read(answer: &Answer) -> Option<Self> {
        match answer {
            Answer::File(file) => Some(plainly_named(file)),
            _ => None,
        }
    }
}

impl FromAnswer for Vec<File> {
    fn read(answer: &Answer) -> Option<Self> {
        match answer {
            Answer::Files(files) => Some(files.iter().map(plainly_named).collect()),
            _ => None,
        }
    }
}

/// `file` with a name that stays where the app puts it.
///
/// Another app chose the name. One such as `../settings.json`, joined to a
/// directory of the app, would lead out of it.
fn plainly_named(file: &File) -> File {
    let name = Path::new(&file.name).file_name().and_then(OsStr::to_str);
    File {
        name: name.unwrap_or("file").into(),
        ..file.clone()
    }
}

impl<A, O> Request<A, O> {
    /// The outcome an answer carries, or `None` when its payload has the
    /// wrong shape for this request.
    pub fn receive(&self, answer: &Answer) -> Option<Outcome<A>> {
        match answer {
            Answer::Cancelled => Some(Outcome::Cancelled),
            Answer::Refused(refusal) => Some(Outcome::Refused(*refusal)),
            answer => (self.read)(answer).map(Outcome::Done),
        }
    }
}

fn shared<A: FromAnswer>(wire: oxispan_protocol::Request) -> Request<A> {
    Request {
        wire,
        read: A::read,
        wrap: |action| action,
    }
}

fn ios<A: FromAnswer>(wire: oxispan_protocol::Request) -> Request<A, OnlyOn<Action>> {
    Request {
        wire,
        read: A::read,
        wrap: OnlyOn::new,
    }
}

/// An action that asks the system for `request`, and passes its outcome to
/// `then`.
///
/// The action keeps everything an ordinary [`Action`] has: its title, symbol,
/// role, enabled state and confirmation. The confirmation is asked before the
/// request. A request only one system has returns [`OnlyOn<Action>`].
///
/// A success payload whose shape does not match the request is refused as
/// [`Refusal::Failed`], never guessed at, and any files it carried are
/// deleted.
pub fn ask<A: 'static, O: 'static>(
    title: impl Into<Dynamic<String>>,
    request: impl Into<Request<A, O>>,
    then: impl Fn(Outcome<A>) + 'static,
) -> O {
    let request = request.into();
    let ask = action(title, || {}).asking(Ask {
        request: request.clone(),
        then: Rc::new(then),
    });
    (request.wrap)(ask)
}

/// The child node that carries one request and hears its one answer.
struct Ask<A, O> {
    request: Request<A, O>,
    then: Rc<dyn Fn(Outcome<A>)>,
}

impl<A: 'static, O: 'static> Describe for Ask<A, O> {
    fn mount(&self, host: &Rc<Host>) -> Mounted {
        let node = host.create(Kind::Ask);
        node.set(Prop::Request(self.request.wire.clone()));
        let (request, then) = (self.request.clone(), Rc::clone(&self.then));
        node.listen(move |event| {
            let Event::Answered { answer, .. } = event else {
                return;
            };
            if let Some(outcome) = request.receive(answer) {
                then(outcome);
            } else {
                discard(answer);
                then(Outcome::Refused(Refusal::Failed));
            }
        });
        node
    }
}

/// Deletes the files an answer carried before they could reach the app.
pub(crate) fn discard(answer: &Answer) {
    let files = match answer {
        Answer::Files(files) => files.as_slice(),
        Answer::File(file) => std::slice::from_ref(file),
        _ => &[],
    };
    for file in files {
        if let Err(error) = std::fs::remove_file(&file.path)
            && error.kind() != std::io::ErrorKind::NotFound
        {
            eprintln!(
                "oxispan: could not delete the undelivered file at {}: {error}",
                file.path
            );
        }
    }
}

/// Deletes the files of an event the core could not deliver.
pub(crate) fn discard_event(event: &Event) {
    if let Event::Answered { answer, .. } = event {
        discard(answer);
    }
}
