use std::rc::Rc;

use oxispan_core::Signal;
use oxispan_protocol::{Event, Kind, Prop, PropKey};

use crate::dynamic::Dynamic;
use crate::host::{Describe, Host, Mounted, index_of};

/// Any number of options out of several, kept equal to a signal.
#[derive(Clone)]
pub struct Filters<T> {
    title: Dynamic<String>,
    options: Rc<[(T, String)]>,
    chosen: Signal<Vec<T>>,
}

/// Filters called `title` over `options`, each with its name.
pub fn filters<T, N: Into<String>>(
    title: impl Into<Dynamic<String>>,
    options: impl IntoIterator<Item = (T, N)>,
    chosen: &Signal<Vec<T>>,
) -> Filters<T> {
    Filters {
        title: title.into(),
        options: options
            .into_iter()
            .map(|(value, name)| (value, name.into()))
            .collect(),
        chosen: chosen.clone(),
    }
}

impl<T: Clone + PartialEq + 'static> Describe for Filters<T> {
    fn mount(&self, host: &Rc<Host>) -> Mounted {
        let mut node = host.create(Kind::Filters);
        node.bind(&self.title, Prop::Title);
        node.set(Prop::Options(
            self.options.iter().map(|(_, name)| name.clone()).collect(),
        ));
        let (said, heard) = (Rc::clone(&self.options), Rc::clone(&self.options));
        node.mirror(
            &self.chosen,
            PropKey::Chosen,
            move |chosen| {
                let indexes = said
                    .iter()
                    .enumerate()
                    .filter(|(_, (option, _))| chosen.contains(option))
                    .filter_map(|(index, _)| u32::try_from(index).ok())
                    .collect();
                Some(Prop::Chosen(indexes))
            },
            move |event| match event {
                Event::Chosen { indexes, .. } => {
                    let mut values = Vec::with_capacity(indexes.len());
                    for index in indexes {
                        let index = index_of(*index, heard.len())?;
                        let (value, _) = heard.get(index)?;
                        if !values.contains(value) {
                            values.push(value.clone());
                        }
                    }
                    Some(values)
                }
                _ => None,
            },
        );
        node
    }
}
