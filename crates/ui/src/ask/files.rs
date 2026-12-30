use oxispan_protocol::File;

use super::Request;

/// What a share sheet hands to another app.
///
/// Start with [`share`], then say what else there is to share.
#[derive(Clone, Debug)]
pub struct Share {
    text: Option<String>,
    address: Option<String>,
    files: Vec<File>,
}

/// The first thing a share sheet holds.
#[derive(Clone, Debug)]
pub struct ShareItem {
    text: Option<String>,
    address: Option<String>,
    files: Vec<File>,
}

impl ShareItem {
    /// A text to share.
    #[must_use]
    pub fn text(text: impl Into<String>) -> Self {
        Self {
            text: Some(text.into()),
            address: None,
            files: Vec::new(),
        }
    }

    /// A link to share.
    #[must_use]
    pub fn address(address: impl Into<String>) -> Self {
        Self {
            text: None,
            address: Some(address.into()),
            files: Vec::new(),
        }
    }

    /// Files to share, beginning with `first`.
    #[must_use]
    pub fn files(first: File, rest: impl IntoIterator<Item = File>) -> Self {
        let mut files = vec![first];
        files.extend(rest);
        Self {
            text: None,
            address: None,
            files,
        }
    }
}

impl From<&str> for ShareItem {
    fn from(text: &str) -> Self {
        Self::text(text)
    }
}

impl From<String> for ShareItem {
    fn from(text: String) -> Self {
        Self::text(text)
    }
}

impl From<File> for ShareItem {
    fn from(file: File) -> Self {
        Self::files(file, [])
    }
}

/// A share sheet holding `item`, with room for more.
#[must_use]
pub fn share(item: impl Into<ShareItem>) -> Share {
    let item = item.into();
    Share {
        text: item.text,
        address: item.address,
        files: item.files,
    }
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
        self.files.extend(files);
        self
    }
}

impl From<Share> for Request<()> {
    fn from(share: Share) -> Self {
        super::shared(oxispan_protocol::Request::Share {
            text: share.text,
            address: share.address,
            files: share.files,
        })
    }
}

/// Opens the media picker, allowing up to `limit` items to be picked.
///
/// # Panics
///
/// When `limit` is zero.
#[must_use]
pub fn pick_media(limit: u32) -> Request<Vec<File>> {
    assert!(limit >= 1, "a media picker picks at least one item");
    super::shared(oxispan_protocol::Request::PickMedia { limit })
}

/// Opens the camera to take one picture.
#[must_use]
pub fn take_photo() -> Request<File> {
    super::shared(oxispan_protocol::Request::TakePhoto)
}

/// Opens the file picker, allowing more than one file when `multiple`.
#[must_use]
pub fn pick_file(multiple: bool) -> Request<Vec<File>> {
    super::shared(oxispan_protocol::Request::PickFile { multiple })
}

/// Opens the document scanner.
#[must_use]
pub fn scan() -> Request<Vec<File>> {
    super::shared(oxispan_protocol::Request::Scan)
}

/// Previews `first` and `rest` in the system's quick look.
#[must_use]
pub fn preview(first: File, rest: impl IntoIterator<Item = File>) -> Request<()> {
    let mut files = vec![first];
    files.extend(rest);
    super::shared(oxispan_protocol::Request::Preview { files })
}

/// An action that edits `file` in the system's video editor.
///
/// Only iOS has this request, so [`ask`](super::ask) returns
/// [`OnlyOn<Action>`](crate::OnlyOn) and the page says what the other system
/// shows.
pub fn edit_video(file: File) -> Request<File, crate::OnlyOn<crate::Action>> {
    super::ios(oxispan_protocol::Request::EditVideo { file })
}

/// Adds the pass in `file` to the system's wallet.
#[must_use]
pub fn add_pass(file: File) -> Request<()> {
    super::shared(oxispan_protocol::Request::AddPass { file })
}
