use super::Request;
use ferrux_protocol::Credential;

/// Asks the system to sign the user in, checking the token against `nonce`.
#[must_use]
pub fn sign_in(nonce: impl Into<String>) -> Request<Credential> {
    super::shared(ferrux_protocol::Request::SignIn {
        nonce: nonce.into(),
    })
}
