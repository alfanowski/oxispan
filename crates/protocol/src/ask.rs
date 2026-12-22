//! Asking the system for something, and what it answers.

use crate::DecodeError;
use crate::wire::{Reader, Writer};

/// The most files one request or answer may carry.
pub const MAX_FILES: usize = 32;
const MAX_FILES_U32: u32 = 32;
/// The most recipients one message request may carry.
pub const MAX_RECIPIENTS: usize = 32;
const MAX_TEXT: usize = 64 * 1024;
const MAX_SHORT: usize = 1024;
const MAX_PATH: usize = 4096;
const MAX_TYPE: usize = 255;
const MAX_TOKEN: usize = 8192;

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
    /// The name it had where it came from.
    pub name: String,
}

impl File {
    fn write(&self, out: &mut Writer) {
        write_text(out, &self.path, MAX_PATH);
        write_text(out, &self.content_type, MAX_TYPE);
        write_text(out, &self.name, MAX_SHORT);
    }

    fn read(input: &mut Reader<'_>) -> Result<Self, DecodeError> {
        Ok(Self {
            path: input.text_bounded(MAX_PATH)?,
            content_type: input.text_bounded(MAX_TYPE)?,
            name: input.text_bounded(MAX_SHORT)?,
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
}

impl Contact {
    fn write(&self, out: &mut Writer) {
        write_text(out, &self.identifier, MAX_SHORT);
        write_text(out, &self.name, MAX_SHORT);
    }

    fn read(input: &mut Reader<'_>) -> Result<Self, DecodeError> {
        Ok(Self {
            identifier: input.text_bounded(MAX_SHORT)?,
            name: input.text_bounded(MAX_SHORT)?,
        })
    }
}

/// A place on the earth.
#[derive(Clone, Debug, PartialEq)]
pub struct Place {
    /// What it is called, if it has a name.
    pub name: String,
    /// Degrees north of the equator.
    pub latitude: f64,
    /// Degrees east of the prime meridian.
    pub longitude: f64,
}

impl Place {
    fn write(&self, out: &mut Writer) {
        assert!(
            self.latitude.is_finite()
                && (-90.0..=90.0).contains(&self.latitude)
                && self.longitude.is_finite()
                && (-180.0..=180.0).contains(&self.longitude),
            "a place is on the earth"
        );
        write_text(out, &self.name, MAX_SHORT);
        out.number(self.latitude);
        out.number(self.longitude);
    }

    fn read(input: &mut Reader<'_>) -> Result<Self, DecodeError> {
        let place = Self {
            name: input.text_bounded(MAX_SHORT)?,
            latitude: input.number()?,
            longitude: input.number()?,
        };
        if !(-90.0..=90.0).contains(&place.latitude) || !(-180.0..=180.0).contains(&place.longitude)
        {
            return Err(DecodeError::Value);
        }
        Ok(place)
    }
}

/// What a sign-in gave back.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Credential {
    /// The system's stable identifier for the person.
    pub identifier: String,
    /// Their name, when the system gives it.
    pub name: Option<String>,
    /// Their email address, when the system gives it.
    pub email: Option<String>,
    /// The token that proves the sign-in, when there is one.
    pub token: Option<String>,
}

impl Credential {
    fn write(&self, out: &mut Writer) {
        write_text(out, &self.identifier, MAX_SHORT);
        write_optional(out, self.name.as_deref(), MAX_SHORT);
        write_optional(out, self.email.as_deref(), MAX_SHORT);
        write_optional(out, self.token.as_deref(), MAX_TOKEN);
    }

    fn read(input: &mut Reader<'_>) -> Result<Self, DecodeError> {
        Ok(Self {
            identifier: input.text_bounded(MAX_SHORT)?,
            name: input.optional_text(MAX_SHORT)?,
            email: input.optional_text(MAX_SHORT)?,
            token: input.optional_text(MAX_TOKEN)?,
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
    AddEvent,
    /// Preview `files` in the system's quick look.
    Preview {
        /// The files to look at.
        files: Vec<File>,
    },
    /// Sign in with the system's identity provider.
    SignIn,
    /// Ask for payment through the system's wallet.
    Pay {
        /// The merchant identifier the app is entitled to.
        merchant: String,
        /// What is being paid for.
        label: String,
        /// The amount, in `currency`'s major unit.
        amount: f64,
        /// The ISO currency code.
        currency: String,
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

const SHARE: u8 = 0;
const BROWSE: u8 = 1;
const PICK_MEDIA: u8 = 2;
const TAKE_PHOTO: u8 = 3;
const PICK_FILE: u8 = 4;
const SCAN: u8 = 5;
const COMPOSE_MAIL: u8 = 6;
const COMPOSE_MESSAGE: u8 = 7;
const PICK_CONTACT: u8 = 8;
const SHOW_CONTACT: u8 = 9;
const ADD_EVENT: u8 = 10;
const PREVIEW: u8 = 11;
const SIGN_IN: u8 = 12;
const PAY: u8 = 13;
const ADD_PASS: u8 = 14;
const DEFINE: u8 = 15;
const CURRENT_LOCATION: u8 = 16;
const EDIT_VIDEO: u8 = 17;
const SHOW_PLACE: u8 = 18;
const LOOK_AROUND: u8 = 19;

impl Request {
    /// The request's stable tag on the wire.
    pub const fn tag(&self) -> u8 {
        match self {
            Self::Share { .. } => SHARE,
            Self::Browse { .. } => BROWSE,
            Self::PickMedia { .. } => PICK_MEDIA,
            Self::TakePhoto => TAKE_PHOTO,
            Self::PickFile { .. } => PICK_FILE,
            Self::Scan => SCAN,
            Self::ComposeMail { .. } => COMPOSE_MAIL,
            Self::ComposeMessage { .. } => COMPOSE_MESSAGE,
            Self::PickContact => PICK_CONTACT,
            Self::ShowContact { .. } => SHOW_CONTACT,
            Self::AddEvent => ADD_EVENT,
            Self::Preview { .. } => PREVIEW,
            Self::SignIn => SIGN_IN,
            Self::Pay { .. } => PAY,
            Self::AddPass { .. } => ADD_PASS,
            Self::Define { .. } => DEFINE,
            Self::CurrentLocation => CURRENT_LOCATION,
            Self::EditVideo { .. } => EDIT_VIDEO,
            Self::ShowPlace { .. } => SHOW_PLACE,
            Self::LookAround { .. } => LOOK_AROUND,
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
                write_optional(out, text.as_deref(), MAX_TEXT);
                write_optional(out, address.as_deref(), MAX_SHORT);
                write_files(out, files);
            }
            Self::Browse { address } => write_text(out, address, MAX_SHORT),
            Self::PickMedia { limit } => {
                assert!(
                    (1..=MAX_FILES_U32).contains(limit),
                    "a media picker asks for between 1 and {MAX_FILES} items"
                );
                out.varint(u64::from(*limit));
            }
            Self::TakePhoto
            | Self::Scan
            | Self::PickContact
            | Self::AddEvent
            | Self::SignIn
            | Self::CurrentLocation => {}
            Self::PickFile { multiple } => out.flag(*multiple),
            Self::ComposeMail { to, subject, body } => {
                write_texts(out, to);
                write_optional(out, subject.as_deref(), MAX_SHORT);
                write_optional(out, body.as_deref(), MAX_TEXT);
            }
            Self::ComposeMessage { to, body } => {
                write_texts(out, to);
                write_optional(out, body.as_deref(), MAX_TEXT);
            }
            Self::ShowContact { contact } => contact.write(out),
            Self::Preview { files } => write_files(out, files),
            Self::Pay {
                merchant,
                label,
                amount,
                currency,
            } => {
                assert!(
                    amount.is_finite() && *amount >= 0.0,
                    "a payment is a finite, non-negative amount"
                );
                write_text(out, merchant, MAX_SHORT);
                write_text(out, label, MAX_SHORT);
                out.number(*amount);
                write_text(out, currency, MAX_SHORT);
            }
            Self::AddPass { file } | Self::EditVideo { file } => file.write(out),
            Self::Define { term } => write_text(out, term, MAX_SHORT),
            Self::ShowPlace { place } | Self::LookAround { place } => place.write(out),
        }
    }

    pub(crate) fn read(input: &mut Reader<'_>) -> Result<Self, DecodeError> {
        Ok(match input.byte()? {
            SHARE => Self::Share {
                text: input.optional_text(MAX_TEXT)?,
                address: input.optional_text(MAX_SHORT)?,
                files: read_files(input)?,
            },
            BROWSE => Self::Browse {
                address: input.text_bounded(MAX_SHORT)?,
            },
            PICK_MEDIA => {
                let limit = input.index()?;
                if !(1..=MAX_FILES_U32).contains(&limit) {
                    return Err(DecodeError::Value);
                }
                Self::PickMedia { limit }
            }
            TAKE_PHOTO => Self::TakePhoto,
            PICK_FILE => Self::PickFile {
                multiple: input.flag()?,
            },
            SCAN => Self::Scan,
            COMPOSE_MAIL => Self::ComposeMail {
                to: read_texts(input)?,
                subject: input.optional_text(MAX_SHORT)?,
                body: input.optional_text(MAX_TEXT)?,
            },
            COMPOSE_MESSAGE => Self::ComposeMessage {
                to: read_texts(input)?,
                body: input.optional_text(MAX_TEXT)?,
            },
            PICK_CONTACT => Self::PickContact,
            SHOW_CONTACT => Self::ShowContact {
                contact: Contact::read(input)?,
            },
            ADD_EVENT => Self::AddEvent,
            PREVIEW => Self::Preview {
                files: read_files(input)?,
            },
            SIGN_IN => Self::SignIn,
            PAY => {
                let payment = Self::Pay {
                    merchant: input.text_bounded(MAX_SHORT)?,
                    label: input.text_bounded(MAX_SHORT)?,
                    amount: input.number()?,
                    currency: input.text_bounded(MAX_SHORT)?,
                };
                let Self::Pay { amount, .. } = &payment else {
                    unreachable!("just built a payment")
                };
                if *amount < 0.0 {
                    return Err(DecodeError::Value);
                }
                payment
            }
            ADD_PASS => Self::AddPass {
                file: File::read(input)?,
            },
            DEFINE => Self::Define {
                term: input.text_bounded(MAX_SHORT)?,
            },
            CURRENT_LOCATION => Self::CurrentLocation,
            EDIT_VIDEO => Self::EditVideo {
                file: File::read(input)?,
            },
            SHOW_PLACE => Self::ShowPlace {
                place: Place::read(input)?,
            },
            LOOK_AROUND => Self::LookAround {
                place: Place::read(input)?,
            },
            tag => {
                return Err(DecodeError::UnknownTag {
                    what: "request",
                    tag,
                });
            }
        })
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
}

const NOTHING: u8 = 0;
const FILES: u8 = 1;
const CONTACT: u8 = 2;
const PLACE: u8 = 3;
const CREDENTIAL: u8 = 4;
const CANCELLED: u8 = 5;
const REFUSED: u8 = 6;

impl Answer {
    /// The answer's stable tag on the wire.
    pub const fn tag(&self) -> u8 {
        match self {
            Self::Nothing => NOTHING,
            Self::Files(_) => FILES,
            Self::Contact(_) => CONTACT,
            Self::Place(_) => PLACE,
            Self::Credential(_) => CREDENTIAL,
            Self::Cancelled => CANCELLED,
            Self::Refused(_) => REFUSED,
        }
    }

    /// The files this answer carries, if it is a file answer.
    pub fn files(&self) -> &[File] {
        match self {
            Self::Files(files) => files,
            _ => &[],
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
        }
    }

    pub(crate) fn read(input: &mut Reader<'_>) -> Result<Self, DecodeError> {
        Ok(match input.byte()? {
            NOTHING => Self::Nothing,
            FILES => Self::Files(read_files(input)?),
            CONTACT => Self::Contact(Contact::read(input)?),
            PLACE => Self::Place(Place::read(input)?),
            CREDENTIAL => Self::Credential(Credential::read(input)?),
            CANCELLED => Self::Cancelled,
            REFUSED => Self::Refused(match input.byte()? {
                0 => Refusal::Denied,
                1 => Refusal::Unavailable,
                2 => Refusal::Failed,
                tag => {
                    return Err(DecodeError::UnknownTag {
                        what: "refusal",
                        tag,
                    });
                }
            }),
            tag => {
                return Err(DecodeError::UnknownTag {
                    what: "answer",
                    tag,
                });
            }
        })
    }
}

fn write_text(out: &mut Writer, text: &str, max: usize) {
    assert!(
        text.len() <= max,
        "a text is longer than its {max}-byte wire bound"
    );
    out.text(text);
}

fn write_optional(out: &mut Writer, text: Option<&str>, max: usize) {
    out.flag(text.is_some());
    if let Some(text) = text {
        write_text(out, text, max);
    }
}

fn write_files(out: &mut Writer, files: &[File]) {
    assert!(files.len() <= MAX_FILES, "too many files for the wire");
    out.length(files.len());
    for file in files {
        file.write(out);
    }
}

fn read_files(input: &mut Reader<'_>) -> Result<Vec<File>, DecodeError> {
    let count = input.count(MAX_FILES)?;
    (0..count).map(|_| File::read(input)).collect()
}

fn write_texts(out: &mut Writer, texts: &[String]) {
    assert!(texts.len() <= MAX_RECIPIENTS, "too many texts for the wire");
    out.length(texts.len());
    for text in texts {
        write_text(out, text, MAX_SHORT);
    }
}

fn read_texts(input: &mut Reader<'_>) -> Result<Vec<String>, DecodeError> {
    let count = input.count(MAX_RECIPIENTS)?;
    (0..count).map(|_| input.text_bounded(MAX_SHORT)).collect()
}
