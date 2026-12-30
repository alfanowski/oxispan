use std::rc::Rc;

use oxispan_core::Signal;
use oxispan_protocol::{Color, Event, Kind, Prop, PropKey};

use crate::dynamic::Dynamic;
use crate::elsewhere::OnlyOn;
use crate::host::{Describe, Host, Mounted};

/// A colour the user chooses, kept equal to a signal.
#[derive(Clone)]
pub struct ColorPicker {
    title: Dynamic<String>,
    color: Signal<Color>,
}

/// A colour well called `title` that edits `color`.
///
/// Only iOS has a native colour well; say with [`OnlyOn::elsewhere`] or
/// [`OnlyOn::nowhere_else`] what Android shows instead.
pub fn color_picker(
    title: impl Into<Dynamic<String>>,
    color: &Signal<Color>,
) -> OnlyOn<ColorPicker> {
    OnlyOn::new(ColorPicker {
        title: title.into(),
        color: color.clone(),
    })
}

impl Describe for ColorPicker {
    fn mount(&self, host: &Rc<Host>) -> Mounted {
        let mut node = host.create(Kind::ColorPicker);
        node.bind(&self.title, Prop::Title);
        node.mirror(
            &self.color,
            PropKey::Color,
            |color| Some(Prop::Color(*color)),
            |event| match event {
                Event::ColorPicked { color, .. } => Some(*color),
                _ => None,
            },
        );
        node
    }
}
