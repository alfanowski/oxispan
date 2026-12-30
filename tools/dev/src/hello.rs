//! The first message from a renderer: its secret, version and contracts.

use std::io::Read;

use oxispan_protocol::WIRE_VERSION;

use crate::secret::{LEN as SECRET_LEN, Secret};

pub(crate) const MAX_CONTRACTS: usize = 1024;
pub(crate) const MAX_NAME: usize = 256;
pub(crate) const MAX_HELLO: usize = 64 * 1024;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Contract {
    pub(crate) name: String,
    pub(crate) fingerprint: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Greeting {
    Good(Vec<Contract>),
    WrongSecret,
    Malformed,
    Version(u8),
}

fn exact<const N: usize>(input: &mut impl Read) -> Option<[u8; N]> {
    let mut bytes = [0_u8; N];
    input.read_exact(&mut bytes).ok()?;
    Some(bytes)
}

fn read_u16(input: &mut impl Read) -> Option<usize> {
    exact::<2>(input).map(u16::from_le_bytes).map(usize::from)
}

fn contracts(input: &mut impl Read) -> Option<Vec<Contract>> {
    let count = read_u16(input).filter(|&count| count <= MAX_CONTRACTS)?;
    let mut contracts = Vec::with_capacity(count);
    let mut used = 0_usize;
    for _ in 0..count {
        let length = read_u16(input)?;
        if length == 0 || length > MAX_NAME || used + length + 8 > MAX_HELLO {
            return None;
        }
        used += length + 8;
        let mut name = vec![0_u8; length];
        input.read_exact(&mut name).ok()?;
        let name = String::from_utf8(name).ok()?;
        let fingerprint = exact::<8>(input).map(u64::from_le_bytes)?;
        contracts.push(Contract { name, fingerprint });
    }
    Some(contracts)
}

/// Nothing after the secret is read unless the secret is right.
pub(crate) fn read_for(input: &mut impl Read, expected: &Secret) -> Greeting {
    match exact::<SECRET_LEN>(input) {
        Some(secret) if expected.matches(&secret) => {}
        _ => return Greeting::WrongSecret,
    }
    let Some([version]) = exact::<1>(input) else {
        return Greeting::Malformed;
    };
    if version != WIRE_VERSION {
        return Greeting::Version(version);
    }
    contracts(input).map_or(Greeting::Malformed, Greeting::Good)
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use oxispan_protocol::WIRE_VERSION;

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
            Greeting::Good(vec![super::Contract {
                name: "Chart".into(),
                fingerprint: 7,
            }])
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
