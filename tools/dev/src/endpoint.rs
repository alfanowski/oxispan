//! How the tool tells a debug renderer where its core listens.

/// `<port>:<64 lowercase hex digits>`, the one form the apps read.
pub(crate) fn endpoint(port: u16, secret: &str) -> String {
    format!("{port}:{secret}")
}

#[cfg(test)]
mod tests {
    use super::endpoint;

    #[test]
    fn the_endpoint_is_the_port_and_the_secret() {
        assert_eq!(
            endpoint(54321, "000102030405060708090a0b0c0d0e0f"),
            "54321:000102030405060708090a0b0c0d0e0f"
        );
    }
}
