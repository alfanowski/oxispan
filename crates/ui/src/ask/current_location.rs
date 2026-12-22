use super::Request;
use ferrux_protocol::Place;

/// An action that asks the system where the user is now.
///
/// Only iOS has this request, so [`ask`](super::ask) returns
/// [`OnlyOn<Action>`](crate::OnlyOn) and the page says what the other system
/// shows.
pub fn current_location() -> Request<Place, crate::OnlyOn<crate::Action>> {
    super::ios(ferrux_protocol::Request::CurrentLocation)
}
