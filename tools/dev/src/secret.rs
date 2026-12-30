//! The session secret: made once, compared without leaking where it differs.

use std::fs::File;
use std::io::{self, Read};

/// The bytes of one secret.
pub(crate) const LEN: usize = 32;

/// What a renderer must say before anything else.
#[derive(Clone)]
pub(crate) struct Secret([u8; LEN]);

impl Secret {
    /// Reads a fresh secret from the system's random source.
    ///
    /// # Errors
    ///
    /// When `/dev/urandom` cannot be read.
    pub(crate) fn generate() -> io::Result<Self> {
        let mut bytes = [0_u8; LEN];
        File::open("/dev/urandom")?.read_exact(&mut bytes)?;
        Ok(Self(bytes))
    }

    /// The secret as lowercase hexadecimal, for the terminal and launch.
    pub(crate) fn hex(&self) -> String {
        let mut out = String::with_capacity(LEN * 2);
        for byte in self.0 {
            use std::fmt::Write as _;
            let _ = write!(out, "{byte:02x}");
        }
        out
    }

    /// Whether `given` is this secret, looking at every byte.
    pub(crate) fn matches(&self, given: &[u8]) -> bool {
        if given.len() != LEN {
            return false;
        }
        let mut difference = 0_u8;
        for (theirs, ours) in given.iter().zip(&self.0) {
            difference |= theirs ^ ours;
        }
        difference == 0
    }

    /// The bytes, for tests.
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
