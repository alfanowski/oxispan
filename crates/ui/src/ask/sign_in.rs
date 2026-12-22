use ferrux_protocol::{Answer, Credential};

use super::{Outcome, Request, Sealed, status};

/// Sign in with the system's identity provider.
#[derive(Clone, Debug)]
pub struct SignIn;

/// Asks the system to sign the user in.
#[must_use]
pub fn sign_in() -> SignIn {
    SignIn
}

impl Sealed for SignIn {}

impl Request for SignIn {
    type Answer = Credential;

    fn wire(&self) -> ferrux_protocol::Request {
        ferrux_protocol::Request::SignIn
    }

    fn receive(&self, answer: &Answer) -> Option<Outcome<Self::Answer>> {
        match answer {
            Answer::Credential(credential) => Some(Outcome::Done(credential.clone())),
            other => status(other),
        }
    }
}
