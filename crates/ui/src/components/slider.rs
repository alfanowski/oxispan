use std::ops::RangeInclusive;
use std::rc::Rc;

use oxispan_core::Signal;
use oxispan_protocol::{Event, Kind, Prop, PropKey, Range as PropRange};

use crate::dynamic::Dynamic;
use crate::host::{Describe, Host, Mounted, within};

/// A value within a range, kept equal to a signal.
#[derive(Clone)]
pub struct Slider {
    title: Dynamic<String>,
    range: RangeInclusive<f64>,
    step: Option<f64>,
    amount: Signal<f64>,
}

/// A slider called `title` that moves `amount` within `range`.
///
/// `amount` changes when the finger lets go. What follows the finger in the
/// meantime is the platform's.
///
/// # Panics
///
/// When the range is empty or not finite.
pub fn slider(
    title: impl Into<Dynamic<String>>,
    range: RangeInclusive<f64>,
    amount: &Signal<f64>,
) -> Slider {
    let (min, max) = (*range.start(), *range.end());
    assert!(
        min.is_finite() && max.is_finite() && min < max,
        "a slider goes from a number to a larger one"
    );
    Slider {
        title: title.into(),
        range,
        step: None,
        amount: amount.clone(),
    }
}

impl Slider {
    /// Allows only values this far apart, counting from the lowest.
    ///
    /// # Panics
    ///
    /// When `step` is not a positive number.
    #[must_use]
    pub fn step(mut self, step: f64) -> Self {
        assert!(
            step.is_finite() && step > 0.0,
            "a step is a positive number"
        );
        self.step = Some(step);
        self
    }
}

impl Describe for Slider {
    fn mount(&self, host: &Rc<Host>) -> Mounted {
        let mut node = host.create(Kind::Slider);
        node.bind(&self.title, Prop::Title);
        let (min, max) = (*self.range.start(), *self.range.end());
        node.set(Prop::Range(
            PropRange::new(min, max, self.step).expect("a slider's range is non-empty"),
        ));
        node.mirror(
            &self.amount,
            PropKey::Amount,
            // Not a number is not a place on the slider.
            move |amount| (!amount.is_nan()).then(|| Prop::Amount(amount.clamp(min, max))),
            move |event| match event {
                Event::Slid { amount, .. } => within(*amount, min, max),
                _ => None,
            },
        );
        node
    }
}
