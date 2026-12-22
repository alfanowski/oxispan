use super::Request;
use ferrux_protocol::File;

/// Opens the camera to take one picture.
#[must_use]
pub fn take_photo() -> Request<File> {
    super::shared(ferrux_protocol::Request::TakePhoto)
}
