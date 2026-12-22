use super::Request;
use ferrux_protocol::File;

/// Opens the media picker, allowing up to `limit` items to be picked.
///
/// # Panics
///
/// When `limit` is zero.
#[must_use]
pub fn pick_media(limit: u32) -> Request<Vec<File>> {
    assert!(limit >= 1, "a media picker picks at least one item");
    super::shared(ferrux_protocol::Request::PickMedia { limit })
}
