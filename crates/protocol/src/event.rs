//! What a renderer tells the core.

use crate::wire::{Reader, Writer};
use crate::{Answer, Color, Date, DecodeError, Moment, NodeId, Value};

/// Something the user did, already finished: a gesture still under way stays
/// in the renderer.
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    /// A row or an action was activated.
    Activated {
        /// The node.
        id: NodeId,
    },
    /// A field's text changed under the user's hands.
    TextEdited {
        /// The field.
        id: NodeId,
        /// The whole text, after the edit.
        text: String,
        /// The field's edit count, from 1 and growing.
        revision: u64,
    },
    /// A toggle was switched.
    Toggled {
        /// The toggle.
        id: NodeId,
        /// Its new position.
        on: bool,
    },
    /// An option was chosen, or a tab opened.
    Selected {
        /// The choice or the tabs.
        id: NodeId,
        /// Which one, counting from 0.
        index: u32,
    },
    /// A date or a time was picked.
    Picked {
        /// The date picker.
        id: NodeId,
        /// What it holds now.
        moment: Moment,
    },
    /// A slider was let go.
    Slid {
        /// The slider.
        id: NodeId,
        /// Where it stopped.
        amount: f64,
    },
    /// The user left a page or a sheet, and the transition is over: a back swipe that
    /// was abandoned half way sends nothing.
    Left {
        /// The page or the sheet.
        id: NodeId,
    },
    /// The user pulled a collection to ask for it again.
    Refreshed {
        /// The collection.
        id: NodeId,
    },
    /// A range slider was let go.
    Spanned {
        /// The range slider.
        id: NodeId,
        /// Where the span starts now.
        from: f64,
        /// Where it ends now.
        to: f64,
    },
    /// A first and a last day were picked.
    PeriodPicked {
        /// The date range.
        id: NodeId,
        /// The first day.
        from: Date,
        /// The last day.
        to: Date,
    },
    /// The chosen options are not the same any more.
    Chosen {
        /// The filters.
        id: NodeId,
        /// All of them, counting from 0 and in order.
        indexes: Vec<u32>,
    },
    /// A token was added or taken away.
    TokensEdited {
        /// The tokens.
        id: NodeId,
        /// All of them, after the edit.
        tokens: Vec<String>,
    },
    /// A colour was picked.
    ColorPicked {
        /// The colour picker.
        id: NodeId,
        /// What it holds now.
        color: Color,
    },
    /// A typeface was picked.
    FontPicked {
        /// The font picker.
        id: NodeId,
        /// Its family name.
        family: String,
    },
    /// The user handed over what they had copied.
    Pasted {
        /// The paste control.
        id: NodeId,
        /// The text.
        text: String,
    },
    /// A system screen that an [`Ask`](crate::Kind::Ask) opened has finished.
    Answered {
        /// The ask node.
        id: NodeId,
        /// What came back.
        answer: Answer,
    },
    /// A custom component has something to say.
    Reported {
        /// The component.
        id: NodeId,
        /// Which event of its contract, counting from 0.
        event: u8,
        /// What the event carries, in the order of the contract.
        values: Vec<Value>,
    },
}

const ACTIVATED: u8 = 0;
const TEXT_EDITED: u8 = 1;
const TOGGLED: u8 = 2;
const LEFT: u8 = 3;
const SELECTED: u8 = 4;
const PICKED: u8 = 5;
const SLID: u8 = 6;
const REFRESHED: u8 = 7;
const SPANNED: u8 = 8;
const PERIOD_PICKED: u8 = 9;
const CHOSEN: u8 = 10;
const TOKENS_EDITED: u8 = 11;
const COLOR_PICKED: u8 = 12;
const FONT_PICKED: u8 = 13;
const PASTED: u8 = 14;
const ANSWERED: u8 = 30;
const REPORTED: u8 = 60;

impl Event {
    /// The node it happened to.
    pub const fn id(&self) -> NodeId {
        match self {
            Self::Activated { id }
            | Self::TextEdited { id, .. }
            | Self::Toggled { id, .. }
            | Self::Selected { id, .. }
            | Self::Picked { id, .. }
            | Self::Slid { id, .. }
            | Self::Left { id }
            | Self::Refreshed { id }
            | Self::Spanned { id, .. }
            | Self::PeriodPicked { id, .. }
            | Self::Chosen { id, .. }
            | Self::TokensEdited { id, .. }
            | Self::ColorPicked { id, .. }
            | Self::FontPicked { id, .. }
            | Self::Pasted { id, .. }
            | Self::Answered { id, .. }
            | Self::Reported { id, .. } => *id,
        }
    }

    /// The event as bytes.
    pub fn encode(&self) -> Vec<u8> {
        let mut out = Writer::new();
        match self {
            Self::Activated { id } => {
                out.byte(ACTIVATED);
                out.id(*id);
            }
            Self::TextEdited { id, text, revision } => {
                out.byte(TEXT_EDITED);
                out.id(*id);
                out.text(text);
                out.varint(*revision);
            }
            Self::Toggled { id, on } => {
                out.byte(TOGGLED);
                out.id(*id);
                out.flag(*on);
            }
            Self::Selected { id, index } => {
                out.byte(SELECTED);
                out.id(*id);
                out.varint(u64::from(*index));
            }
            Self::Picked { id, moment } => {
                out.byte(PICKED);
                out.id(*id);
                out.moment(*moment);
            }
            Self::Slid { id, amount } => {
                out.byte(SLID);
                out.id(*id);
                out.number(*amount);
            }
            Self::Left { id } => {
                out.byte(LEFT);
                out.id(*id);
            }
            Self::Refreshed { id } => {
                out.byte(REFRESHED);
                out.id(*id);
            }
            Self::Spanned { id, from, to } => {
                out.byte(SPANNED);
                out.id(*id);
                out.number(*from);
                out.number(*to);
            }
            Self::PeriodPicked { id, from, to } => {
                out.byte(PERIOD_PICKED);
                out.id(*id);
                out.date(*from);
                out.date(*to);
            }
            Self::Chosen { id, indexes } => {
                out.byte(CHOSEN);
                out.id(*id);
                out.indexes(indexes);
            }
            Self::TokensEdited { id, tokens } => {
                out.byte(TOKENS_EDITED);
                out.id(*id);
                out.texts(tokens);
            }
            Self::ColorPicked { id, color } => {
                out.byte(COLOR_PICKED);
                out.id(*id);
                out.color(*color);
            }
            Self::FontPicked { id, family } => {
                out.byte(FONT_PICKED);
                out.id(*id);
                out.text(family);
            }
            Self::Pasted { id, text } => {
                out.byte(PASTED);
                out.id(*id);
                out.text(text);
            }
            Self::Answered { id, answer } => {
                out.byte(ANSWERED);
                out.id(*id);
                answer.write(&mut out);
            }
            Self::Reported { id, event, values } => {
                out.byte(REPORTED);
                out.id(*id);
                out.byte(*event);
                out.values(values);
            }
        }
        out.finish()
    }

    /// The event in `bytes`.
    ///
    /// # Errors
    ///
    /// When the bytes are not exactly one event of this wire version.
    pub fn decode(bytes: &[u8]) -> Result<Self, DecodeError> {
        let mut input = Reader::new(bytes)?;
        let event = match input.byte()? {
            ACTIVATED => Self::Activated { id: input.id()? },
            TEXT_EDITED => Self::TextEdited {
                id: input.id()?,
                text: input.text()?,
                revision: input.varint()?,
            },
            TOGGLED => Self::Toggled {
                id: input.id()?,
                on: input.flag()?,
            },
            LEFT => Self::Left { id: input.id()? },
            SELECTED => Self::Selected {
                id: input.id()?,
                index: input.index()?,
            },
            PICKED => Self::Picked {
                id: input.id()?,
                moment: input.moment()?,
            },
            SLID => Self::Slid {
                id: input.id()?,
                amount: input.number()?,
            },
            REFRESHED => Self::Refreshed { id: input.id()? },
            SPANNED => Self::Spanned {
                id: input.id()?,
                from: input.number()?,
                to: input.number()?,
            },
            PERIOD_PICKED => Self::PeriodPicked {
                id: input.id()?,
                from: input.date()?,
                to: input.date()?,
            },
            CHOSEN => Self::Chosen {
                id: input.id()?,
                indexes: input.indexes()?,
            },
            TOKENS_EDITED => Self::TokensEdited {
                id: input.id()?,
                tokens: input.texts()?,
            },
            COLOR_PICKED => Self::ColorPicked {
                id: input.id()?,
                color: input.color()?,
            },
            FONT_PICKED => Self::FontPicked {
                id: input.id()?,
                family: input.text()?,
            },
            PASTED => Self::Pasted {
                id: input.id()?,
                text: input.text()?,
            },
            ANSWERED => Self::Answered {
                id: input.id()?,
                answer: Answer::read(&mut input)?,
            },
            REPORTED => Self::Reported {
                id: input.id()?,
                event: input.byte()?,
                values: input.values()?,
            },
            tag => return Err(DecodeError::UnknownTag { what: "event", tag }),
        };
        input.finish()?;
        Ok(event)
    }
}
