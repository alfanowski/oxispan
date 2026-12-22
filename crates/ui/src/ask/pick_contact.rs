use super::Request;
use ferrux_protocol::Contact;

/// Opens the contact picker, allowing one person to be picked.
#[must_use]
pub fn pick_contact() -> Request<Contact> {
    super::shared(ferrux_protocol::Request::PickContact)
}
