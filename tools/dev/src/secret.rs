//! The session secret: made once, compared without leaking where it differs.

use std::fs::File;
use std::io::{self, Read};

pub(crate) const LEN: usize = 32;

#[derive(Clone)]
pub(crate) struct Secret([u8; LEN]);

impl Secret {
    pub(crate) fn generate() -> io::Result<Self> {
        let mut bytes = [0_u8; LEN];
        File::open("/dev/urandom")?.read_exact(&mut bytes)?;
        Ok(Self(bytes))
    }

    pub(crate) fn hex(&self) -> String {
        use std::fmt::Write as _;
        let mut out = String::with_capacity(LEN * 2);
        for byte in self.0 {
            let _ = write!(out, "{byte:02x}");
        }
        out
    }

    /// Looks at every byte, so that the time it takes tells nothing.
    pub(crate) fn matches(&self, given: &[u8]) -> bool {
        given.len() == LEN
            && given
                .iter()
                .zip(&self.0)
                .fold(0_u8, |difference, (theirs, ours)| {
                    difference | (theirs ^ ours)
                })
                == 0
    }

    #[cfg(test)]
    pub(crate) fn from_bytes(bytes: [u8; LEN]) -> Self {
        Self(bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::{LEN, Secret};

    #[test]
    fn only_the_same_bytes_match() {
        let secret = Secret::from_bytes([7; LEN]);
        assert!(secret.matches(&[7; LEN]));
        let mut wrong = [7; LEN];
        wrong[LEN - 1] = 8;
        assert!(!secret.matches(&wrong));
        assert!(!secret.matches(&[7; LEN - 1]));
    }
}
