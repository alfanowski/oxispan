use super::Request;

/// An action that looks `term` up in the system's dictionary.
///
/// Only iOS has a system dictionary, so [`ask`](super::ask) returns
/// [`OnlyOn<Action>`](crate::OnlyOn) and the page says what the other system
/// shows.
pub fn define(term: impl Into<String>) -> Request<(), crate::OnlyOn<crate::Action>> {
    super::ios(ferrux_protocol::Request::Define { term: term.into() })
}
