use std::ops::RangeInclusive;
use std::rc::Rc;

use oxispan_core::Signal;
use oxispan_protocol::{Event, Kind, Prop, PropKey, Range as PropRange, Span};

use crate::dynamic::Dynamic;
use crate::elsewhere::OnlyOn;
use crate::host::{Describe, Host, Mounted, within};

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
        node.set(Prop::Range(
            PropRange::new(min, max, None).expect("a range slider's bounds are non-empty"),
        ));
        node.mirror(
            &self.span,
            PropKey::Span,
            move |(from, to)| {
                if from.is_nan() || to.is_nan() {
                    return None;
                }
                let (from, to) = (from.clamp(min, max), to.clamp(min, max));
                Some(Prop::Span(
                    Span::new(from.min(to), from.max(to)).expect("clamped to finite bounds"),
                ))
            },
            move |event| match event {
                Event::Spanned { span, .. } => {
                    let from = within(span.from(), min, max)?;
                    let to = within(span.to(), min, max)?;
                    Some((from, to))
                }
                _ => None,
            },
        );
        node
    }
}
