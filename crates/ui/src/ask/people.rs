use oxispan_protocol::{Contact, Credential};

use super::Request;

/// Opens the contact picker, allowing one person to be picked.
#[must_use]
pub fn pick_contact() -> Request<Contact> {
    super::shared(oxispan_protocol::Request::PickContact)
}

/// Shows `contact` in the system's contact card.
#[must_use]
pub fn show_contact(contact: Contact) -> Request<()> {
    super::shared(oxispan_protocol::Request::ShowContact { contact })
}

/// Asks the system to sign the user in, checking the token against `nonce`.
#[must_use]
pub fn sign_in(nonce: impl Into<String>) -> Request<Credential> {
    super::shared(oxispan_protocol::Request::SignIn {
        nonce: nonce.into(),
    })
}
