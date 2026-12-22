use std::ops::RangeInclusive;
use std::rc::Rc;

use ferrux_core::Signal;
use ferrux_protocol::{Event, Kind, Prop, PropKey};

use crate::dynamic::Dynamic;
use crate::elsewhere::OnlyOn;
use crate::host::{Describe, Host, Mounted};

/// An integer changed one step at a time, kept equal to a signal.
#[derive(Clone)]
pub struct Stepper {
    title: Dynamic<String>,
    range: RangeInclusive<i32>,
    step: i32,
    value: Signal<i32>,
}

/// A stepper called `title` that changes `value` within `range` by one.
///
/// Only iOS has a native stepper; say with [`OnlyOn::elsewhere`] or
/// [`OnlyOn::nowhere_else`] what Android shows instead.
///
/// # Panics
///
/// When the range is empty.
pub fn stepper(
    title: impl Into<Dynamic<String>>,
    range: RangeInclusive<i32>,
    value: &Signal<i32>,
) -> OnlyOn<Stepper> {
    assert!(
        range.start() < range.end(),
        "a stepper goes from a number to a larger one"
    );
    OnlyOn::new(Stepper {
        title: title.into(),
        range,
        step: 1,
        value: value.clone(),
    })
}

impl OnlyOn<Stepper> {
    /// Changes `value` in steps of `step`.
    ///
    /// # Panics
    ///
    /// When `step` is not a positive number.
    pub fn step(self, step: i32) -> Self {
        assert!(step > 0, "a step is a positive number");
        self.map(|stepper| Stepper { step, ..stepper })
    }
}

/// The integer `amount` holds, or `None` if the renderer sent something else.
fn integer(amount: f64) -> Option<i32> {
    if !amount.is_finite() {
        return None;
    }
    let rounded = amount.round();
    if (amount - rounded).abs() > f64::EPSILON {
        return None;
    }
    #[expect(
        clippy::cast_possible_truncation,
        reason = "checked against the stepper's integer range before converting"
    )]
    Some(rounded as i32)
}

impl Describe for Stepper {
    fn mount(&self, host: &Rc<Host>) -> Mounted {
        let mut node = host.create(Kind::Stepper);
        node.bind(&self.title, Prop::Title);
        let (min, max) = (*self.range.start(), *self.range.end());
        let step = self.step;
        node.set(Prop::Range {
            min: f64::from(min),
            max: f64::from(max),
            step: Some(f64::from(step)),
        });
        node.mirror(
            &self.value,
            PropKey::Amount,
            move |value| Some(Prop::Amount(f64::from((*value).clamp(min, max)))),
            move |event| match event {
                Event::Slid { amount, .. } => {
                    let value = integer(*amount)?;
                    let aligned = (i64::from(value) - i64::from(min)) % i64::from(step) == 0;
                    (value >= min && value <= max && aligned).then_some(value)
                }
                _ => None,
            },
        );
        node
    }
}
