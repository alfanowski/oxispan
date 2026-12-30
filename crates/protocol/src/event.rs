//! What a renderer tells the core.

use crate::wire::{Reader, Writer};
use crate::{Answer, Color, Date, DecodeError, EventTag, Moment, NodeId, Span, Value};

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
        /// Where the span starts and ends now.
        span: Span,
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
    /// The user went to another address inside a web view's hosts.
    Navigated {
        /// The web view.
        id: NodeId,
        /// The address it went to.
        address: String,
    },
    /// A video started or stopped playing.
    Played {
        /// The video.
        id: NodeId,
        /// Whether it is playing now.
        playing: bool,
    },
    /// A stroke ended and the drawing changed.
    Drawn {
        /// The canvas.
        id: NodeId,
        /// The whole drawing, after the stroke.
        drawing: Vec<u8>,
        /// The canvas's edit count, from 1 and growing.
        revision: u64,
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
            | Self::Navigated { id, .. }
            | Self::Played { id, .. }
            | Self::Drawn { id, .. }
            | Self::Reported { id, .. } => *id,
        }
    }

    /// The event as a core whose ids were moved by `offset` hears it.
    ///
    /// `None` when the node is the root or belongs to an earlier core.
    #[must_use]
    pub fn brought_back(&self, offset: u32) -> Option<Self> {
        let local = self
            .id()
            .0
            .checked_sub(offset)
            .filter(|local| *local != NodeId::ROOT.0)?;
        let mut event = self.clone();
        match &mut event {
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
            | Self::Navigated { id, .. }
            | Self::Played { id, .. }
            | Self::Drawn { id, .. }
            | Self::Answered { id, .. }
            | Self::Reported { id, .. } => *id = NodeId(local),
        }
        Some(event)
    }

    /// The event as bytes.
    pub fn encode(&self) -> Vec<u8> {
        let mut out = Writer::new();
        match self {
            Self::Activated { id } => {
                out.event(EventTag::Activated.tag(), *id);
            }
            Self::TextEdited { id, text, revision } => {
                out.event(EventTag::TextEdited.tag(), *id);
                out.text(text);
                out.varint(*revision);
            }
            Self::Toggled { id, on } => {
                out.event(EventTag::Toggled.tag(), *id);
                out.flag(*on);
            }
            Self::Selected { id, index } => {
                out.event(EventTag::Selected.tag(), *id);
                out.varint(u64::from(*index));
            }
            Self::Picked { id, moment } => {
                out.event(EventTag::Picked.tag(), *id);
                out.moment(*moment);
            }
            Self::Slid { id, amount } => {
                out.event(EventTag::Slid.tag(), *id);
                out.number(*amount);
            }
            Self::Left { id } => {
                out.event(EventTag::Left.tag(), *id);
            }
            Self::Refreshed { id } => {
                out.event(EventTag::Refreshed.tag(), *id);
            }
            Self::Spanned { id, span } => {
                out.event(EventTag::Spanned.tag(), *id);
                out.number(span.from());
                out.number(span.to());
            }
            Self::PeriodPicked { id, from, to } => {
                out.event(EventTag::PeriodPicked.tag(), *id);
                out.date(*from);
                out.date(*to);
            }
            Self::Chosen { id, indexes } => {
                out.event(EventTag::Chosen.tag(), *id);
                out.indexes(indexes);
            }
            Self::TokensEdited { id, tokens } => {
                out.event(EventTag::TokensEdited.tag(), *id);
                out.texts(tokens);
            }
            Self::ColorPicked { id, color } => {
                out.event(EventTag::ColorPicked.tag(), *id);
                out.color(*color);
            }
            Self::FontPicked { id, family } => {
                out.event(EventTag::FontPicked.tag(), *id);
                out.text(family);
            }
            Self::Pasted { id, text } => {
                out.event(EventTag::Pasted.tag(), *id);
                out.text(text);
            }
            Self::Navigated { id, address } => {
                out.event(EventTag::Navigated.tag(), *id);
                out.text(address);
            }
            Self::Played { id, playing } => {
                out.event(EventTag::Played.tag(), *id);
                out.flag(*playing);
            }
            Self::Drawn {
                id,
                drawing,
                revision,
            } => {
                out.event(EventTag::Drawn.tag(), *id);
                out.drawing(drawing);
                out.varint(*revision);
            }
            Self::Answered { id, answer } => {
                out.event(EventTag::Answered.tag(), *id);
                answer.write(&mut out);
            }
            Self::Reported { id, event, values } => {
                out.event(EventTag::Reported.tag(), *id);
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
        let tag = input.byte()?;
        let event =
            match EventTag::from_tag(tag).ok_or(DecodeError::UnknownTag { what: "event", tag })? {
                EventTag::Activated => Self::Activated { id: input.id()? },
                EventTag::TextEdited => Self::TextEdited {
                    id: input.id()?,
                    text: input.text()?,
                    revision: input.varint()?,
                },
                EventTag::Toggled => Self::Toggled {
                    id: input.id()?,
                    on: input.flag()?,
                },
                EventTag::Left => Self::Left { id: input.id()? },
                EventTag::Selected => Self::Selected {
                    id: input.id()?,
                    index: input.index()?,
                },
                EventTag::Picked => Self::Picked {
                    id: input.id()?,
                    moment: input.moment()?,
                },
                EventTag::Slid => Self::Slid {
                    id: input.id()?,
                    amount: input.number()?,
                },
                EventTag::Refreshed => Self::Refreshed { id: input.id()? },
                EventTag::Spanned => {
                    let id = input.id()?;
                    let from = input.number()?;
                    let to = input.number()?;
                    Self::Spanned {
                        id,
                        span: Span::new(from, to).ok_or(DecodeError::Value)?,
                    }
                }
                EventTag::PeriodPicked => {
                    let id = input.id()?;
                    let (from, to) = input.period()?;
                    Self::PeriodPicked { id, from, to }
                }
                EventTag::Chosen => Self::Chosen {
                    id: input.id()?,
                    indexes: input.indexes()?,
                },
                EventTag::TokensEdited => Self::TokensEdited {
                    id: input.id()?,
                    tokens: input.texts()?,
                },
                EventTag::ColorPicked => Self::ColorPicked {
                    id: input.id()?,
                    color: input.color()?,
                },
                EventTag::FontPicked => Self::FontPicked {
                    id: input.id()?,
                    family: input.text()?,
                },
                EventTag::Pasted => Self::Pasted {
                    id: input.id()?,
                    text: input.text()?,
                },
                EventTag::Navigated => Self::Navigated {
                    id: input.id()?,
                    address: input.text()?,
                },
                EventTag::Played => Self::Played {
                    id: input.id()?,
                    playing: input.flag()?,
                },
                EventTag::Drawn => Self::Drawn {
                    id: input.id()?,
                    drawing: input.drawing()?,
                    revision: input.varint()?,
                },
                EventTag::Answered => Self::Answered {
                    id: input.id()?,
                    answer: Answer::read(&mut input)?,
                },
                EventTag::Reported => Self::Reported {
                    id: input.id()?,
                    event: input.byte()?,
                    values: input.values()?,
                },
            };
        input.finish()?;
        Ok(event)
    }
}
