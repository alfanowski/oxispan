use oxispan_protocol::Place;

use super::Request;

/// An action that asks the system where the user is now.
///
/// Only iOS has this request, so [`ask`](super::ask) returns
/// [`OnlyOn<Action>`](crate::OnlyOn) and the page says what the other system
/// shows.
pub fn current_location() -> Request<Place, crate::OnlyOn<crate::Action>> {
    super::ios(oxispan_protocol::Request::CurrentLocation)
}

/// An action that shows `place` in the system map.
///
/// Only iOS has this request, so [`ask`](super::ask) returns
/// [`OnlyOn<Action>`](crate::OnlyOn) and the page says what the other system
/// shows.
pub fn show_place(place: Place) -> Request<(), crate::OnlyOn<crate::Action>> {
    super::ios(oxispan_protocol::Request::ShowPlace { place })
}

/// An action that lets the user look around `place` in the system's street
/// view.
///
/// Only iOS has this request, so [`ask`](super::ask) returns
/// [`OnlyOn<Action>`](crate::OnlyOn) and the page says what the other system
/// shows.
pub fn look_around(place: Place) -> Request<(), crate::OnlyOn<crate::Action>> {
    super::ios(oxispan_protocol::Request::LookAround { place })
}
