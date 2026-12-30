use std::rc::Rc;

use oxispan_core::Signal;
use oxispan_protocol::{Event, Kind, Prop, PropKey};

use crate::dynamic::Dynamic;
use crate::elsewhere::OnlyOn;
use crate::host::{Describe, Host, Mounted};

/// A typeface the user chooses, kept equal to a signal.
#[derive(Clone)]
pub struct FontPicker {
    title: Dynamic<String>,
    family: Signal<String>,
}

/// A font picker called `title` that edits `family`.
///
/// Only iOS has a native font picker; say with [`OnlyOn::elsewhere`] or
/// [`OnlyOn::nowhere_else`] what Android shows instead.
pub fn font_picker(
    title: impl Into<Dynamic<String>>,
    family: &Signal<String>,
) -> OnlyOn<FontPicker> {
    OnlyOn::new(FontPicker {
        title: title.into(),
        family: family.clone(),
    })
}

impl Describe for FontPicker {
    fn mount(&self, host: &Rc<Host>) -> Mounted {
        let mut node = host.create(Kind::FontPicker);
        node.bind(&self.title, Prop::Title);
        node.mirror(
            &self.family,
            PropKey::Font,
            |family| Some(Prop::Font(family.clone())),
            |event| match event {
                Event::FontPicked { family, .. } => Some(family.clone()),
                _ => None,
            },
        );
        node
    }
}
