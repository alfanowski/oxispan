use super::Request;
use ferrux_protocol::File;

/// Previews `files` in the system's quick look.
///
/// # Panics
///
/// When `files` is empty.
#[must_use]
pub fn preview(files: impl IntoIterator<Item = File>) -> Request<()> {
    let files: Vec<File> = files.into_iter().collect();
    assert!(!files.is_empty(), "a preview shows at least one file");
    super::shared(ferrux_protocol::Request::Preview { files })
}
