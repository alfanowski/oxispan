use super::Request;
use ferrux_protocol::Contact;

/// Shows `contact` in the system's contact card.
#[must_use]
pub fn show_contact(contact: Contact) -> Request<()> {
    super::shared(ferrux_protocol::Request::ShowContact { contact })
}
