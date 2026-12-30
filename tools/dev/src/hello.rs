//! The first message from a renderer: its secret, version and contracts.

use std::io::Read;

use ferrux_protocol::WIRE_VERSION;

use crate::secret::{LEN as SECRET_LEN, Secret};

/// How many component contracts one hello may list.
pub(crate) const MAX_CONTRACTS: usize = 1024;
/// How long a component's name may be.
pub(crate) const MAX_NAME: usize = 256;
/// How many bytes the whole hello after the secret may take.
pub(crate) const MAX_HELLO: usize = 64 * 1024;

/// One component's name and the fingerprint of its bindings.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Contract {
    /// Its component name.
    pub name: String,
    /// The fingerprint of the contract in the renderer's bindings.
    pub fingerprint: u64,
}

/// What a renderer said first.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Hello {
    /// The wire version the renderer speaks.
    pub version: u8,
    /// Every contract its bindings hold.
    pub contracts: Vec<Contract>,
}

/// What reading a hello found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Greeting {
    /// A matching secret and version, with the contracts read.
    Good(Hello),
    /// A wrong secret, or bytes before the secret ended.
    WrongSecret,
    /// The stream ended or was malformed after the secret.
    Malformed,
    /// The secret was right and the version was not.
    Version(u8),
}

/// Reads a hello for `expected`, checking the secret before reading anything after it.
pub(crate) fn read_for(input: &mut impl Read, expected: &Secret) -> Greeting {
    let mut secret = [0_u8; SECRET_LEN];
    if input.read_exact(&mut secret).is_err() {
        return Greeting::WrongSecret;
    }
    if !expected.matches(&secret) {
        return Greeting::WrongSecret;
    }
    let mut version = [0_u8; 1];
    if input.read_exact(&mut version).is_err() {
        return Greeting::Malformed;
    }
    if version[0] != WIRE_VERSION {
        return Greeting::Version(version[0]);
    }
    let mut count = [0_u8; 2];
    if input.read_exact(&mut count).is_err() {
        return Greeting::Malformed;
    }
    let count = usize::from(u16::from_le_bytes(count));
    if count > MAX_CONTRACTS {
        return Greeting::Malformed;
    }
    let mut contracts = Vec::with_capacity(count);
    let mut used = 0_usize;
    for _ in 0..count {
        let mut length = [0_u8; 2];
        if input.read_exact(&mut length).is_err() {
            return Greeting::Malformed;
        }
        let length = usize::from(u16::from_le_bytes(length));
        if length == 0 || length > MAX_NAME || used + length + 8 > MAX_HELLO {
            return Greeting::Malformed;
        }
        used += length + 8;
        let mut name = vec![0_u8; length];
        if input.read_exact(&mut name).is_err() {
            return Greeting::Malformed;
        }
        let Ok(name) = String::from_utf8(name) else {
            return Greeting::Malformed;
        };
        let mut fingerprint = [0_u8; 8];
        if input.read_exact(&mut fingerprint).is_err() {
            return Greeting::Malformed;
        }
        contracts.push(Contract {
            name,
            fingerprint: u64::from_le_bytes(fingerprint),
        });
    }
    Greeting::Good(Hello {
        version: version[0],
        contracts,
    })
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use ferrux_protocol::WIRE_VERSION;

    use super::{Greeting, MAX_NAME, read_for};
    use crate::secret::{LEN, Secret};

    fn hello(secret: &[u8], version: u8, rest: &[u8]) -> Vec<u8> {
        let mut bytes = secret.to_vec();
        bytes.push(version);
        bytes.extend_from_slice(rest);
        bytes
    }

    #[test]
    fn a_wrong_secret_is_refused_before_the_version() {
        let expected = Secret::from_bytes([3; LEN]);
        let mut input = Cursor::new(hello(&[4; LEN], WIRE_VERSION, &[0, 0]));
        assert!(matches!(
            read_for(&mut input, &expected),
            Greeting::WrongSecret
        ));
        assert_eq!(
            input.position(),
            LEN as u64,
            "nothing after the secret was read"
        );
    }

    #[test]
    fn a_known_version_with_one_contract_reads() {
        let expected = Secret::from_bytes([3; LEN]);
        let mut rest = vec![1, 0, 5, 0];
        rest.extend_from_slice(b"Chart");
        rest.extend_from_slice(&7_u64.to_le_bytes());
        let mut input = Cursor::new(hello(&[3; LEN], WIRE_VERSION, &rest));
        assert_eq!(
            read_for(&mut input, &expected),
            Greeting::Good(super::Hello {
                version: WIRE_VERSION,
                contracts: vec![super::Contract {
                    name: "Chart".into(),
                    fingerprint: 7,
                }],
            })
        );
    }

    #[test]
    fn another_version_stops_at_its_byte() {
        let expected = Secret::from_bytes([3; LEN]);
        let mut input = Cursor::new(hello(&[3; LEN], WIRE_VERSION + 1, &[0, 0]));
        assert!(matches!(
            read_for(&mut input, &expected),
            Greeting::Version(_)
        ));
        assert_eq!(input.position(), (LEN + 1) as u64);
    }

    #[test]
    fn a_name_over_the_limit_is_malformed() {
        let expected = Secret::from_bytes([3; LEN]);
        let size = u16::try_from(MAX_NAME + 1).expect("fits");
        let mut rest = vec![1, 0];
        rest.extend_from_slice(&size.to_le_bytes());
        let mut input = Cursor::new(hello(&[3; LEN], WIRE_VERSION, &rest));
        assert!(matches!(
            read_for(&mut input, &expected),
            Greeting::Malformed
        ));
    }
}
