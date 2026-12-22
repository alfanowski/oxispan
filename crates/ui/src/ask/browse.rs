use super::Request;

/// Opens `address` in the system's browser.
#[must_use]
pub fn browse(address: impl Into<String>) -> Request<()> {
    super::shared(ferrux_protocol::Request::Browse {
        address: address.into(),
    })
}
