use std::rc::Rc;

use oxispan_core::Signal;
use oxispan_protocol::{Event, Kind, Prop, PropKey, Source};

use crate::dynamic::Dynamic;
use crate::host::{Describe, Host, Mounted};

/// A video, played by the system's player.
#[derive(Clone)]
pub struct Video {
    source: Source,
    description: Dynamic<String>,
    playing: Option<Signal<bool>>,
}

/// The video at `source`, which shows what `description` says.
///
/// The description is not optional: for whoever cannot see the video, it is
/// the video.
pub fn video(source: Source, description: impl Into<Dynamic<String>>) -> Video {
    Video {
        source,
        description: description.into(),
        playing: None,
    }
}

impl Video {
    /// Whether it is playing, kept equal to `playing` both ways.
    #[must_use]
    pub fn playing(mut self, playing: &Signal<bool>) -> Self {
        self.playing = Some(playing.clone());
        self
    }
}

impl Describe for Video {
    fn mount(&self, host: &Rc<Host>) -> Mounted {
        let mut node = host.create(Kind::Video);
        node.set(Prop::Source(self.source.clone()));
        node.bind(&self.description, Prop::Title);
        if let Some(playing) = &self.playing {
            node.mirror(
                playing,
                PropKey::Playing,
                |on| Some(Prop::Playing(*on)),
                |event| match event {
                    Event::Played { playing, .. } => Some(*playing),
                    _ => None,
                },
            );
        }
        node
    }
}
