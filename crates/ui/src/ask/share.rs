use super::Request;
use ferrux_protocol::File;

/// What a share sheet hands to another app.
///
/// Start with [`share`], then say what there is to share.
#[derive(Clone, Debug, Default)]
pub struct Share {
    text: Option<String>,
    address: Option<String>,
    files: Vec<File>,
}

/// A share sheet, with nothing in it yet.
#[must_use]
pub fn share() -> Share {
    Share::default()
}

impl Share {
    /// Adds text to share.
    #[must_use]
    pub fn text(mut self, text: impl Into<String>) -> Self {
        self.text = Some(text.into());
        self
    }

    /// Adds a link to share.
    #[must_use]
    pub fn address(mut self, address: impl Into<String>) -> Self {
        self.address = Some(address.into());
        self
    }

    /// Adds files to share.
    #[must_use]
    pub fn files(mut self, files: impl IntoIterator<Item = File>) -> Self {
        self.files = files.into_iter().collect();
        self
    }
}

impl From<Share> for Request<()> {
    fn from(share: Share) -> Self {
        assert!(
            share.text.is_some() || share.address.is_some() || !share.files.is_empty(),
            "a share has something to share"
        );
        super::shared(ferrux_protocol::Request::Share {
            text: share.text,
            address: share.address,
            files: share.files,
        })
    }
}
