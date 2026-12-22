use super::Request;
use ferrux_protocol::Place;

/// An action that lets the user look around `place` in the system's street
/// view.
///
/// Only iOS has this request, so [`ask`](super::ask) returns
/// [`OnlyOn<Action>`](crate::OnlyOn) and the page says what the other system
/// shows.
pub fn look_around(place: Place) -> Request<(), crate::OnlyOn<crate::Action>> {
    super::ios(ferrux_protocol::Request::LookAround { place })
}
