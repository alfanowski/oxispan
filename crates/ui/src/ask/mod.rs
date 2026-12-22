//! Asking the system for something, and hearing what came back.
//!
//! One shape covers every request: an [`Action`] whose child is a
//! [`Kind::Ask`](ferrux_protocol::Kind::Ask) node carrying the request. The
//! renderer shows the system's own screen and answers once. Nothing about the
//! open screen lives in the app.

mod add_event;
mod add_pass;
mod browse;
mod compose_mail;
mod compose_message;
mod current_location;
mod define;
mod edit_video;
mod look_around;
mod pick_contact;
mod pick_file;
mod pick_media;
mod preview;
mod scan;
mod share;
mod show_contact;
mod show_place;
mod sign_in;
mod take_photo;

pub use add_event::{AddEvent, add_event};
pub use add_pass::add_pass;
pub use browse::browse;
pub use compose_mail::{ComposeMail, compose_mail};
pub use compose_message::{ComposeMessage, compose_message};
pub use current_location::current_location;
pub use define::define;
pub use edit_video::edit_video;
pub use look_around::look_around;
pub use pick_contact::pick_contact;
pub use pick_file::pick_file;
pub use pick_media::pick_media;
pub use preview::preview;
pub use scan::scan;
pub use share::{Share, share};
pub use show_contact::show_contact;
pub use show_place::show_place;
pub use sign_in::sign_in;
pub use take_photo::take_photo;

use std::rc::Rc;

use ferrux_protocol::{Answer, Contact, Credential, Event, File, Kind, Place, Prop, Refusal};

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
    wire: ferrux_protocol::Request,
    read: fn(&Answer) -> Option<A>,
    wrap: fn(Action) -> O,
}

/// Reads the success payload of a request's answer.
trait FromAnswer: Sized {
    fn read(answer: &Answer) -> Option<Self>;
}

impl FromAnswer for () {
    fn read(answer: &Answer) -> Option<Self> {
        matches!(answer, Answer::Nothing).then_some(())
    }
}

impl FromAnswer for File {
    fn read(answer: &Answer) -> Option<Self> {
        match answer {
            Answer::File(file) => Some(file.clone()),
            _ => None,
        }
    }
}

impl FromAnswer for Vec<File> {
    fn read(answer: &Answer) -> Option<Self> {
        match answer {
            Answer::Files(files) => Some(files.clone()),
            _ => None,
        }
    }
}

impl FromAnswer for Contact {
    fn read(answer: &Answer) -> Option<Self> {
        match answer {
            Answer::Contact(contact) => Some(contact.clone()),
            _ => None,
        }
    }
}

impl FromAnswer for Place {
    fn read(answer: &Answer) -> Option<Self> {
        match answer {
            Answer::Place(place) => Some(place.clone()),
            _ => None,
        }
    }
}

impl FromAnswer for Credential {
    fn read(answer: &Answer) -> Option<Self> {
        match answer {
            Answer::Credential(credential) => Some(credential.clone()),
            _ => None,
        }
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

fn shared<A: FromAnswer>(wire: ferrux_protocol::Request) -> Request<A> {
    Request {
        wire,
        read: A::read,
        wrap: |action| action,
    }
}

fn ios<A: FromAnswer>(wire: ferrux_protocol::Request) -> Request<A, OnlyOn<Action>> {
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
pub fn ask<A: 'static, O>(
    title: impl Into<Dynamic<String>>,
    request: impl Into<Request<A, O>>,
    then: impl Fn(Outcome<A>) + 'static,
) -> O {
    let request = request.into();
    let ask = action(title, || {}).asking(Ask {
        wire: request.wire,
        read: request.read,
        then: Rc::new(then),
    });
    (request.wrap)(ask)
}

/// The child node that carries one request and hears its one answer.
struct Ask<A> {
    wire: ferrux_protocol::Request,
    read: fn(&Answer) -> Option<A>,
    then: Rc<dyn Fn(Outcome<A>)>,
}

impl<A: 'static> Describe for Ask<A> {
    fn mount(&self, host: &Rc<Host>) -> Mounted {
        let node = host.create(Kind::Ask);
        node.set(Prop::Request(self.wire.clone()));
        let (read, then) = (self.read, Rc::clone(&self.then));
        node.listen(move |event| {
            let Event::Answered { answer, .. } = event else {
                return;
            };
            let outcome = match answer {
                Answer::Cancelled => Some(Outcome::Cancelled),
                Answer::Refused(refusal) => Some(Outcome::Refused(*refusal)),
                answer => read(answer).map(Outcome::Done),
            };
            if let Some(outcome) = outcome {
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
                "ferrux: could not delete the undelivered file at {}: {error}",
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
