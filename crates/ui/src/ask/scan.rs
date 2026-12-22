use super::Request;
use ferrux_protocol::File;

/// Opens the document scanner.
#[must_use]
pub fn scan() -> Request<Vec<File>> {
    super::shared(ferrux_protocol::Request::Scan)
}
