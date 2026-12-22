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
mod pay;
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
pub use add_pass::{AddPass, add_pass};
pub use browse::{Browse, browse};
pub use compose_mail::{ComposeMail, compose_mail};
pub use compose_message::{ComposeMessage, compose_message};
pub use current_location::current_location;
pub use define::define;
pub use edit_video::edit_video;
pub use look_around::look_around;
pub use pay::{Pay, pay};
pub use pick_contact::{PickContact, pick_contact};
pub use pick_file::{PickFile, pick_file};
pub use pick_media::{PickMedia, pick_media};
pub use preview::{Preview, preview};
pub use scan::{Scan, scan};
pub use share::{Share, share};
pub use show_contact::{ShowContact, show_contact};
pub use show_place::show_place;
pub use sign_in::{SignIn, sign_in};
pub use take_photo::{TakePhoto, take_photo};

use std::rc::Rc;

use ferrux_protocol::{Answer, Event, Kind, Prop, Refusal};

use crate::components::{Action, action};
use crate::dynamic::Dynamic;
use crate::elsewhere::OnlyOn;
use crate::host::{Describe, Host, Mounted};

mod sealed {
    pub trait Sealed {}
}

use sealed::Sealed;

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

/// What an action can ask the system for.
///
/// The trait is sealed: the requests of this module are the whole set, and
/// each one fixes what its [`Answer`](Self::Answer) type is.
pub trait Request: sealed::Sealed + Clone + 'static {
    /// What a completed answer carries.
    type Answer;

    /// The request as it crosses the wire.
    fn wire(&self) -> ferrux_protocol::Request;

    /// The outcome an answer carries, or `None` when its payload has the
    /// wrong shape for this request.
    fn receive(&self, answer: &Answer) -> Option<Outcome<Self::Answer>>;
}

/// An action that asks the system for `request`, and passes its outcome to
/// `then`.
///
/// The action keeps everything an ordinary [`Action`] has: its title, symbol,
/// role, enabled state and confirmation. The confirmation is asked before the
/// request.
///
/// A success payload whose shape does not match the request is refused as
/// [`Refusal::Failed`], never guessed at, and any files it carried are
/// deleted.
pub fn ask<R: Request>(
    title: impl Into<Dynamic<String>>,
    request: R,
    then: impl Fn(Outcome<R::Answer>) + 'static,
) -> Action {
    action(title, || {}).asking(Ask {
        request,
        then: Rc::new(then),
    })
}

pub(crate) fn ask_only<R: Request>(
    title: impl Into<Dynamic<String>>,
    request: R,
    then: impl Fn(Outcome<R::Answer>) + 'static,
) -> OnlyOn<Action> {
    OnlyOn::new(ask(title, request, then))
}

/// The child node that carries one request and hears its one answer.
struct Ask<R: Request> {
    request: R,
    then: Rc<dyn Fn(Outcome<R::Answer>)>,
}

impl<R: Request> Describe for Ask<R> {
    fn mount(&self, host: &Rc<Host>) -> Mounted {
        let node = host.create(Kind::Ask);
        node.set(Prop::Request(self.request.wire()));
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

/// The statuses every request shares, or `None` when the answer is a payload.
fn status<T>(answer: &Answer) -> Option<Outcome<T>> {
    match answer {
        Answer::Cancelled => Some(Outcome::Cancelled),
        Answer::Refused(refusal) => Some(Outcome::Refused(*refusal)),
        _ => None,
    }
}

/// Deletes the files an answer carried before they could reach the app.
pub(crate) fn discard(answer: &Answer) {
    for file in answer.files() {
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
