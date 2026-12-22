use std::ops::RangeInclusive;
use std::rc::Rc;

use ferrux_core::Signal;
use ferrux_protocol::{Event, Kind, Prop, PropKey};

use crate::dynamic::Dynamic;
use crate::elsewhere::OnlyOn;
use crate::host::{Describe, Host, Mounted};

/// A span within a range, kept equal to a signal.
#[derive(Clone)]
pub struct RangeSlider {
    title: Dynamic<String>,
    bounds: RangeInclusive<f64>,
    span: Signal<(f64, f64)>,
}

/// A range slider called `title` that moves `span` between the ends of
/// `bounds`.
///
/// Only Android has a native range slider; say with [`OnlyOn::elsewhere`] or
/// [`OnlyOn::nowhere_else`] what iOS shows instead.
///
/// # Panics
///
/// When the bounds are empty or not finite.
pub fn range_slider(
    title: impl Into<Dynamic<String>>,
    bounds: RangeInclusive<f64>,
    span: &Signal<(f64, f64)>,
) -> OnlyOn<RangeSlider> {
    let (min, max) = (*bounds.start(), *bounds.end());
    assert!(
        min.is_finite() && max.is_finite() && min < max,
        "a range slider goes from a number to a larger one"
    );
    OnlyOn::new(RangeSlider {
        title: title.into(),
        bounds,
        span: span.clone(),
    })
}

impl Describe for RangeSlider {
    fn mount(&self, host: &Rc<Host>) -> Mounted {
        let mut node = host.create(Kind::RangeSlider);
        node.bind(&self.title, Prop::Title);
        let (min, max) = (*self.bounds.start(), *self.bounds.end());
        node.set(Prop::Range {
            min,
            max,
            step: None,
        });
        node.mirror(
            &self.span,
            PropKey::Span,
            move |(from, to)| {
                if from.is_nan() || to.is_nan() {
                    return None;
                }
                let (from, to) = (from.clamp(min, max), to.clamp(min, max));
                Some(Prop::Span {
                    from: from.min(to),
                    to: from.max(to),
                })
            },
            move |event| match event {
                Event::Spanned { from, to, .. }
                    if from.is_finite()
                        && to.is_finite()
                        && min <= *from
                        && from <= to
                        && *to <= max =>
                {
                    Some((*from, *to))
                }
                _ => None,
            },
        );
        node
    }
}
