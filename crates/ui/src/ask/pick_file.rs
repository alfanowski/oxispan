use super::Request;
use ferrux_protocol::File;

/// Opens the file picker, allowing more than one file when `multiple`.
#[must_use]
pub fn pick_file(multiple: bool) -> Request<Vec<File>> {
    super::shared(ferrux_protocol::Request::PickFile { multiple })
}
