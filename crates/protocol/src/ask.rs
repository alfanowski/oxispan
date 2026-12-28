//! Asking the system for something, and what it answers.

use std::fmt;

use crate::wire::{Reader, Writer};
use crate::{AnswerTag, Coordinate, DateTime, DecodeError, RequestTag};

/// A file the app shares, previews, edits, or receives from the system.
///
/// A received file is a copy in Ferrux's own directory inside the temporary
/// directory. Its path is the only place its bytes live: they never cross the
/// wire.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct File {
    /// Where the copy is.
    pub path: String,
    /// Its uniform type identifier or media type.
    pub content_type: String,
    /// The name it had where it came from. Whoever sent it chose it: on the
    /// way to the app, the core cuts it down to a plain file name.
    pub name: String,
}

impl File {
    fn write(&self, out: &mut Writer) {
        out.text(&self.path);
        out.text(&self.content_type);
        out.text(&self.name);
    }

    fn read(input: &mut Reader<'_>) -> Result<Self, DecodeError> {
        Ok(Self {
            path: input.text()?,
            content_type: input.text()?,
            name: input.text()?,
        })
    }
}

/// A person picked from the system's contacts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Contact {
    /// The system's identifier for them.
    pub identifier: String,
    /// Their formatted name.
    pub name: String,
    /// Their phone numbers, formatted by the system.
    pub phone_numbers: Vec<String>,
    /// Their postal addresses, formatted by the system.
    pub addresses: Vec<String>,
}

impl Contact {
    fn write(&self, out: &mut Writer) {
        out.text(&self.identifier);
        out.text(&self.name);
        out.texts(&self.phone_numbers);
        out.texts(&self.addresses);
    }

    fn read(input: &mut Reader<'_>) -> Result<Self, DecodeError> {
        Ok(Self {
            identifier: input.text()?,
            name: input.text()?,
            phone_numbers: input.texts()?,
            addresses: input.texts()?,
        })
    }
}

/// A place on the earth.
#[derive(Clone, Debug, PartialEq)]
pub struct Place {
    /// What it is called, if it has a name.
    pub name: String,
    /// Where it is.
    pub coordinate: Coordinate,
}

impl Place {
    fn write(&self, out: &mut Writer) {
        out.text(&self.name);
        out.number(self.coordinate.latitude());
        out.number(self.coordinate.longitude());
    }

    fn read(input: &mut Reader<'_>) -> Result<Self, DecodeError> {
        let name = input.text()?;
        let latitude = input.number()?;
        let longitude = input.number()?;
        let coordinate = Coordinate::new(latitude, longitude).ok_or(DecodeError::Value)?;
        Ok(Self { name, coordinate })
    }
}

/// What a sign-in gave back.
///
/// Its `Debug` says nothing of what it holds, so that no log ever does.
#[derive(Clone, PartialEq, Eq)]
pub struct Credential {
    /// The system's stable identifier for the person.
    pub identifier: String,
    /// Their name, when the system gives it.
    pub name: Option<String>,
    /// Their email address, when the system gives it.
    pub email: Option<String>,
    /// The token that proves the sign-in, when there is one.
    pub token: Option<String>,
    /// The authorization code the app trades on its server, when there is one.
    pub code: Option<String>,
}

impl fmt::Debug for Credential {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Credential").finish_non_exhaustive()
    }
}

impl Credential {
    fn write(&self, out: &mut Writer) {
        out.text(&self.identifier);
        out.optional_text(self.name.as_deref());
        out.optional_text(self.email.as_deref());
        out.optional_text(self.token.as_deref());
        out.optional_text(self.code.as_deref());
    }

    fn read(input: &mut Reader<'_>) -> Result<Self, DecodeError> {
        Ok(Self {
            identifier: input.text()?,
            name: input.optional_text()?,
            email: input.optional_text()?,
            token: input.optional_text()?,
            code: input.optional_text()?,
        })
    }
}

/// Why the system did not do what was asked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Refusal {
    /// The user said no, or the system forbids it.
    Denied = 0,
    /// This system or this app cannot show it.
    Unavailable = 1,
    /// It was shown, and did not finish.
    Failed = 2,
}

impl Refusal {
    /// The refusal's stable tag on the wire.
    pub const fn tag(self) -> u8 {
        self as u8
    }

    /// The refusal with this tag, if there is one.
    pub const fn from_tag(tag: u8) -> Option<Self> {
        Some(match tag {
            0 => Self::Denied,
            1 => Self::Unavailable,
            2 => Self::Failed,
            _ => return None,
        })
    }
}

/// What an action asks the system to show.
#[derive(Clone, Debug, PartialEq)]
pub enum Request {
    /// Hand `text`, `address` and `files` to another app.
    Share {
        /// Text to share.
        text: Option<String>,
        /// A link to share.
        address: Option<String>,
        /// Files to share.
        files: Vec<File>,
    },
    /// Open `address` in the system's browser.
    Browse {
        /// The address to open.
        address: String,
    },
    /// Pick up to `limit` photos or videos.
    PickMedia {
        /// The most that may be picked, from 1.
        limit: u32,
    },
    /// Take one picture with the camera.
    TakePhoto,
    /// Pick files from the document provider.
    PickFile {
        /// Whether more than one may be picked.
        multiple: bool,
    },
    /// Scan pages with the camera.
    Scan,
    /// Write an email in the system's composer.
    ComposeMail {
        /// Who it goes to.
        to: Vec<String>,
        /// Its subject.
        subject: Option<String>,
        /// Its body.
        body: Option<String>,
    },
    /// Write a message in the system's composer.
    ComposeMessage {
        /// Who it goes to.
        to: Vec<String>,
        /// Its body.
        body: Option<String>,
    },
    /// Pick one person from contacts.
    PickContact,
    /// Show one person's contact card.
    ShowContact {
        /// The person to show.
        contact: Contact,
    },
    /// Add an event in the system's editor.
    AddEvent {
        /// What the event is called.
        title: String,
        /// When it starts.
        start: DateTime,
        /// When it ends, after it starts.
        end: DateTime,
        /// What is worth remembering about it.
        notes: Option<String>,
    },
    /// Preview `files` in the system's quick look.
    Preview {
        /// The files to look at.
        files: Vec<File>,
    },
    /// Sign in with the system's identity provider and `nonce`.
    SignIn {
        /// The nonce the app checks the token against.
        nonce: String,
    },
    /// Add the pass in `file` to the system's wallet.
    AddPass {
        /// The `.pkpass` file.
        file: File,
    },
    /// Look `term` up in the system's dictionary.
    Define {
        /// The word or phrase to define.
        term: String,
    },
    /// Ask the system for where the user is now.
    CurrentLocation,
    /// Edit the video in `file`.
    EditVideo {
        /// The video to edit.
        file: File,
    },
    /// Show a place on the system's map.
    ShowPlace {
        /// The place to show.
        place: Place,
    },
    /// Look around a place in the system's street view.
    LookAround {
        /// The place to look around.
        place: Place,
    },
}

impl Request {
    /// The request's stable tag on the wire.
    pub const fn tag(&self) -> u8 {
        match self {
            Self::Share { .. } => RequestTag::Share.tag(),
            Self::Browse { .. } => RequestTag::Browse.tag(),
            Self::PickMedia { .. } => RequestTag::PickMedia.tag(),
            Self::TakePhoto => RequestTag::TakePhoto.tag(),
            Self::PickFile { .. } => RequestTag::PickFile.tag(),
            Self::Scan => RequestTag::Scan.tag(),
            Self::ComposeMail { .. } => RequestTag::ComposeMail.tag(),
            Self::ComposeMessage { .. } => RequestTag::ComposeMessage.tag(),
            Self::PickContact => RequestTag::PickContact.tag(),
            Self::ShowContact { .. } => RequestTag::ShowContact.tag(),
            Self::AddEvent { .. } => RequestTag::AddEvent.tag(),
            Self::Preview { .. } => RequestTag::Preview.tag(),
            Self::SignIn { .. } => RequestTag::SignIn.tag(),
            Self::AddPass { .. } => RequestTag::AddPass.tag(),
            Self::Define { .. } => RequestTag::Define.tag(),
            Self::CurrentLocation => RequestTag::CurrentLocation.tag(),
            Self::EditVideo { .. } => RequestTag::EditVideo.tag(),
            Self::ShowPlace { .. } => RequestTag::ShowPlace.tag(),
            Self::LookAround { .. } => RequestTag::LookAround.tag(),
        }
    }

    pub(crate) fn write(&self, out: &mut Writer) {
        out.byte(self.tag());
        match self {
            Self::Share {
                text,
                address,
                files,
            } => {
                out.optional_text(text.as_deref());
                out.optional_text(address.as_deref());
                write_files(out, files);
            }
            Self::Browse { address } => out.text(address),
            Self::PickMedia { limit } => {
                assert!(*limit >= 1, "a media picker asks for at least one item");
                out.varint(u64::from(*limit));
            }
            Self::TakePhoto | Self::Scan | Self::PickContact | Self::CurrentLocation => {}
            Self::PickFile { multiple } => out.flag(*multiple),
            Self::ComposeMail { to, subject, body } => {
                out.texts(to);
                out.optional_text(subject.as_deref());
                out.optional_text(body.as_deref());
            }
            Self::ComposeMessage { to, body } => {
                out.texts(to);
                out.optional_text(body.as_deref());
            }
            Self::ShowContact { contact } => contact.write(out),
            Self::AddEvent {
                title,
                start,
                end,
                notes,
            } => {
                assert!(start < end, "an event ends after it starts");
                out.text(title);
                out.datetime(*start);
                out.datetime(*end);
                out.optional_text(notes.as_deref());
            }
            Self::Preview { files } => write_files(out, files),
            Self::SignIn { nonce } => out.text(nonce),
            Self::AddPass { file } | Self::EditVideo { file } => file.write(out),
            Self::Define { term } => out.text(term),
            Self::ShowPlace { place } | Self::LookAround { place } => place.write(out),
        }
    }

    pub(crate) fn read(input: &mut Reader<'_>) -> Result<Self, DecodeError> {
        let tag = input.byte()?;
        Ok(
            match RequestTag::from_tag(tag).ok_or(DecodeError::UnknownTag {
                what: "request",
                tag,
            })? {
                RequestTag::Share => Self::Share {
                    text: input.optional_text()?,
                    address: input.optional_text()?,
                    files: read_files(input)?,
                },
                RequestTag::Browse => Self::Browse {
                    address: input.text()?,
                },
                RequestTag::PickMedia => {
                    let limit = input.index()?;
                    if limit == 0 {
                        return Err(DecodeError::Value);
                    }
                    Self::PickMedia { limit }
                }
                RequestTag::TakePhoto => Self::TakePhoto,
                RequestTag::PickFile => Self::PickFile {
                    multiple: input.flag()?,
                },
                RequestTag::Scan => Self::Scan,
                RequestTag::ComposeMail => Self::ComposeMail {
                    to: input.texts()?,
                    subject: input.optional_text()?,
                    body: input.optional_text()?,
                },
                RequestTag::ComposeMessage => Self::ComposeMessage {
                    to: input.texts()?,
                    body: input.optional_text()?,
                },
                RequestTag::PickContact => Self::PickContact,
                RequestTag::ShowContact => Self::ShowContact {
                    contact: Contact::read(input)?,
                },
                RequestTag::AddEvent => {
                    let title = input.text()?;
                    let start = input.datetime()?;
                    let end = input.datetime()?;
                    let notes = input.optional_text()?;
                    if start >= end {
                        return Err(DecodeError::Value);
                    }
                    Self::AddEvent {
                        title,
                        start,
                        end,
                        notes,
                    }
                }
                RequestTag::Preview => Self::Preview {
                    files: read_files(input)?,
                },
                RequestTag::SignIn => Self::SignIn {
                    nonce: input.text()?,
                },
                RequestTag::AddPass => Self::AddPass {
                    file: File::read(input)?,
                },
                RequestTag::Define => Self::Define {
                    term: input.text()?,
                },
                RequestTag::CurrentLocation => Self::CurrentLocation,
                RequestTag::EditVideo => Self::EditVideo {
                    file: File::read(input)?,
                },
                RequestTag::ShowPlace => Self::ShowPlace {
                    place: Place::read(input)?,
                },
                RequestTag::LookAround => Self::LookAround {
                    place: Place::read(input)?,
                },
            },
        )
    }
}

/// What came back from a system screen.
#[derive(Clone, Debug, PartialEq)]
pub enum Answer {
    /// The system finished, carrying no extra data.
    Nothing,
    /// The system finished with files.
    Files(Vec<File>),
    /// The system finished with a person.
    Contact(Contact),
    /// The system finished with a place.
    Place(Place),
    /// The system finished a sign-in.
    Credential(Credential),
    /// The user dismissed the screen.
    Cancelled,
    /// The screen could not be shown or did not finish.
    Refused(Refusal),
    /// The system finished with one file.
    File(File),
}

impl Answer {
    /// The answer's stable tag on the wire.
    pub const fn tag(&self) -> u8 {
        match self {
            Self::Nothing => AnswerTag::Nothing.tag(),
            Self::Files(_) => AnswerTag::Files.tag(),
            Self::Contact(_) => AnswerTag::Contact.tag(),
            Self::Place(_) => AnswerTag::Place.tag(),
            Self::Credential(_) => AnswerTag::Credential.tag(),
            Self::Cancelled => AnswerTag::Cancelled.tag(),
            Self::Refused(_) => AnswerTag::Refused.tag(),
            Self::File(_) => AnswerTag::File.tag(),
        }
    }

    pub(crate) fn write(&self, out: &mut Writer) {
        out.byte(self.tag());
        match self {
            Self::Nothing | Self::Cancelled => {}
            Self::Files(files) => write_files(out, files),
            Self::Contact(contact) => contact.write(out),
            Self::Place(place) => place.write(out),
            Self::Credential(credential) => credential.write(out),
            Self::Refused(refusal) => out.byte(refusal.tag()),
            Self::File(file) => file.write(out),
        }
    }

    pub(crate) fn read(input: &mut Reader<'_>) -> Result<Self, DecodeError> {
        let tag = input.byte()?;
        Ok(
            match AnswerTag::from_tag(tag).ok_or(DecodeError::UnknownTag {
                what: "answer",
                tag,
            })? {
                AnswerTag::Nothing => Self::Nothing,
                AnswerTag::Files => Self::Files(read_files(input)?),
                AnswerTag::Contact => Self::Contact(Contact::read(input)?),
                AnswerTag::Place => Self::Place(Place::read(input)?),
                AnswerTag::Credential => Self::Credential(Credential::read(input)?),
                AnswerTag::Cancelled => Self::Cancelled,
                AnswerTag::Refused => Self::Refused(input.tagged("refusal", Refusal::from_tag)?),
                AnswerTag::File => Self::File(File::read(input)?),
            },
        )
    }
}

fn write_files(out: &mut Writer, files: &[File]) {
    out.length(files.len());
    for file in files {
        file.write(out);
    }
}

fn read_files(input: &mut Reader<'_>) -> Result<Vec<File>, DecodeError> {
    let count = input.length()?;
    (0..count).map(|_| File::read(input)).collect()
}
