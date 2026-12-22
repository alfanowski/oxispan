use ferrux_protocol::{Answer, File, MAX_FILES};

use super::{Outcome, Request, Sealed, status};

/// Pick photos or videos from the system's library.
#[derive(Clone, Debug)]
pub struct PickMedia {
    limit: u32,
}

/// Opens the media picker, allowing one item until told otherwise.
#[must_use]
pub fn pick_media() -> PickMedia {
    PickMedia { limit: 1 }
}

impl PickMedia {
    /// Allows up to `limit` items to be picked.
    ///
    /// # Panics
    ///
    /// When `limit` is zero or more than [`MAX_FILES`].
    #[must_use]
    pub fn up_to(mut self, limit: u32) -> Self {
        let limit = usize::try_from(limit).expect("a limit fits in memory");
        assert!(
            (1..=MAX_FILES).contains(&limit),
            "a media picker picks between 1 and {MAX_FILES} items"
        );
        self.limit = u32::try_from(limit).expect("the limit fits in u32");
        self
    }
}

impl Sealed for PickMedia {}

impl Request for PickMedia {
    type Answer = Vec<File>;

    fn wire(&self) -> ferrux_protocol::Request {
        ferrux_protocol::Request::PickMedia { limit: self.limit }
    }

    fn receive(&self, answer: &Answer) -> Option<Outcome<Self::Answer>> {
        match answer {
            Answer::Files(files) => Some(Outcome::Done(files.clone())),
            other => status(other),
        }
    }
}
