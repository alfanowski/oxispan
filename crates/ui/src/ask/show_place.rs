use super::Request;
use ferrux_protocol::Place;

/// An action that shows `place` in the system map.
///
/// Only iOS has this request, so [`ask`](super::ask) returns
/// [`OnlyOn<Action>`](crate::OnlyOn) and the page says what the other system
/// shows.
pub fn show_place(place: Place) -> Request<(), crate::OnlyOn<crate::Action>> {
    super::ios(ferrux_protocol::Request::ShowPlace { place })
}
