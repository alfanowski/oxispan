use super::Request;
use ferrux_protocol::File;

/// An action that edits `file` in the system's video editor.
///
/// Only iOS has this request, so [`ask`](super::ask) returns
/// [`OnlyOn<Action>`](crate::OnlyOn) and the page says what the other system
/// shows.
pub fn edit_video(file: File) -> Request<File, crate::OnlyOn<crate::Action>> {
    super::ios(ferrux_protocol::Request::EditVideo { file })
}
