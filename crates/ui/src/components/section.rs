use std::hash::Hash;
use std::rc::Rc;

use oxispan_protocol::{Kind, Prop};

use super::{
    Action, Calendar, Canvas, Choice, ColorPicker, Custom, DatePicker, DateRange, Editor, Field,
    Filters, FontPicker, Image, LinkPreview, Map, Menu, Paste, Progress, RangeSlider, Row, Slider,
    Stepper, Text, Toggle, Tokens, Video, Web,
};
use crate::custom::Component;
use crate::dynamic::Dynamic;
use crate::host::{Describe, Host, Mounted};

/// What a [`Section`] can hold.
pub trait SectionContent: Describe {}

impl SectionContent for Action {}
impl SectionContent for Calendar {}
impl<T: Clone + PartialEq + 'static> SectionContent for Choice<T> {}
impl SectionContent for ColorPicker {}
impl<C: Component> SectionContent for Custom<C> {}
impl SectionContent for DatePicker {}
impl SectionContent for DateRange {}
impl SectionContent for Editor {}
impl SectionContent for Field {}
impl<T: Clone + PartialEq + 'static> SectionContent for Filters<T> {}
impl SectionContent for FontPicker {}
impl SectionContent for Image {}
impl SectionContent for Menu {}
impl SectionContent for Paste {}
impl SectionContent for Progress {}
impl SectionContent for RangeSlider {}
impl SectionContent for Row {}
impl SectionContent for Slider {}
impl SectionContent for Stepper {}
impl SectionContent for Text {}
impl SectionContent for Toggle {}
impl SectionContent for Tokens {}
impl SectionContent for Web {}
impl SectionContent for Video {}
impl<T: Clone + PartialEq + 'static, K: Clone + Eq + Hash + 'static> SectionContent for Map<T, K> {}
impl SectionContent for LinkPreview {}
impl SectionContent for Canvas {}

/// Items that belong together.
#[derive(Clone, Default)]
pub struct Section {
    title: Option<Dynamic<String>>,
    detail: Option<Dynamic<String>>,
    items: Vec<Rc<dyn Describe>>,
}

/// A section with nothing in it yet.
pub fn section() -> Section {
    Section::default()
}

impl Section {
    /// What its items have in common.
    #[must_use]
    pub fn title(mut self, title: impl Into<Dynamic<String>>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// What there is to know about them.
    #[must_use]
    pub fn detail(mut self, detail: impl Into<Dynamic<String>>) -> Self {
        self.detail = Some(detail.into());
        self
    }

    /// Adds an item.
    #[must_use]
    pub fn item(mut self, item: impl SectionContent + 'static) -> Self {
        self.items.push(Rc::new(item));
        self
    }
}

impl Describe for Section {
    fn mount(&self, host: &Rc<Host>) -> Mounted {
        let mut node = host.create(Kind::Section);
        if let Some(title) = &self.title {
            node.bind(title, Prop::Title);
        }
        if let Some(detail) = &self.detail {
            node.bind(detail, Prop::Detail);
        }
        for item in &self.items {
            node.append(item.mount(host));
        }
        node
    }
}
