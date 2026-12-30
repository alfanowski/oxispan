use std::rc::Rc;

use oxispan_core::Signal;
use oxispan_protocol::{Event, Kind, Prop, PropKey};

use crate::dynamic::Dynamic;
use crate::host::{Describe, Host, Mounted, index_of};

/// One option out of several, kept equal to a signal.
#[derive(Clone)]
pub struct Choice<T> {
    title: Dynamic<String>,
    options: Rc<[(T, String)]>,
    chosen: Signal<T>,
}

/// A choice called `title` between `options`, each with its name.
///
/// When `chosen` is none of them, nothing appears chosen: the way to ask a
/// question that has no answer yet.
pub fn choice<T, N: Into<String>>(
    title: impl Into<Dynamic<String>>,
    options: impl IntoIterator<Item = (T, N)>,
    chosen: &Signal<T>,
) -> Choice<T> {
    Choice {
        title: title.into(),
        options: options
            .into_iter()
            .map(|(value, name)| (value, name.into()))
            .collect(),
        chosen: chosen.clone(),
    }
}

impl<T: Clone + PartialEq + 'static> Describe for Choice<T> {
    fn mount(&self, host: &Rc<Host>) -> Mounted {
        let mut node = host.create(Kind::Choice);
        node.bind(&self.title, Prop::Title);
        node.set(Prop::Options(
            self.options.iter().map(|(_, name)| name.clone()).collect(),
        ));
        let (said, heard) = (Rc::clone(&self.options), Rc::clone(&self.options));
        node.mirror(
            &self.chosen,
            PropKey::Selected,
            move |value| {
                let index = said.iter().position(|(option, _)| option == value)?;
                u32::try_from(index).ok().map(Prop::Selected)
            },
            move |event| match event {
                Event::Selected { index, .. } => {
                    let index = index_of(*index, heard.len())?;
                    let (value, _) = heard.get(index)?;
                    Some(value.clone())
                }
                _ => None,
            },
        );
        node
    }
}
