use super::Request;
use ferrux_protocol::File;

/// Adds the pass in `file` to the system's wallet.
#[must_use]
pub fn add_pass(file: File) -> Request<()> {
    super::shared(ferrux_protocol::Request::AddPass { file })
}
