use std::rc::Rc;

use ferrux_core::Signal;
use ferrux_protocol::{Event, Kind, Prop};

use super::search::{Search, search};
use super::{Action, Canvas, List, Map, Menu, Section, Video, Web};
use crate::dynamic::Dynamic;
use crate::host::{Describe, Host, Mounted};

/// What a [`Page`] can hold.
pub trait PageContent: Describe {}

impl PageContent for List {}
impl PageContent for Section {}
impl PageContent for Web {}
impl PageContent for Video {}
impl<T, K> PageContent for Map<T, K>
where
    T: Clone + PartialEq + 'static,
    K: Clone + Eq + std::hash::Hash + 'static,
{
}
impl PageContent for Canvas {}

/// What a [`Page`] can offer to do.
pub trait PageAction: Describe {}

impl PageAction for Action {}
impl PageAction for Menu {}

/// Adds a sheet to a page being mounted.
type Present = dyn Fn(&mut Mounted);

/// One screen of content.
#[derive(Clone)]
pub struct Page {
    title: Dynamic<String>,
    parts: Vec<Rc<dyn Describe>>,
    search: Option<Search>,
    sheets: Vec<Rc<Present>>,
}

/// A page called `title`.
pub fn page(title: impl Into<Dynamic<String>>) -> Page {
    Page {
        title: title.into(),
        parts: Vec::new(),
        search: None,
        sheets: Vec::new(),
    }
}

impl Page {
    /// Adds content under what is already there.
    #[must_use]
    pub fn content(mut self, content: impl PageContent + 'static) -> Self {
        self.parts.push(Rc::new(content));
        self
    }

    /// Adds something the user can do about the whole page. Where it goes is
    /// the platform's choice, guided by its role.
    #[must_use]
    pub fn action(mut self, action: impl PageAction + 'static) -> Self {
        self.parts.push(Rc::new(action));
        self
    }

    /// Gives the page a search field that edits `query`.
    #[must_use]
    pub fn search(mut self, query: &Signal<String>) -> Self {
        self.search = Some(search(query));
        self
    }

    /// Presents a page over this one while `subject` has a value, described
    /// from it. When the user dismisses the sheet, the value goes.
    #[must_use]
    pub fn sheet<T>(
        mut self,
        subject: &Signal<Option<T>>,
        page: impl Fn(&T) -> Page + 'static,
    ) -> Self
    where
        T: Clone + PartialEq + 'static,
    {
        let (subject, page) = (subject.clone(), Rc::new(page));
        self.sheets.push(Rc::new(move |node| {
            let (dismissed, page) = (subject.clone(), Rc::clone(&page));
            node.append_optional(&subject, move |host, value| {
                let mut sheet = host.create(Kind::Sheet);
                sheet.append(page(value).mount(host));
                let dismissed = dismissed.clone();
                sheet.listen(move |event| {
                    if matches!(event, Event::Left { .. }) {
                        dismissed.set(None);
                    }
                });
                sheet
            });
        }));
        self
    }
}

impl Describe for Page {
    fn mount(&self, host: &Rc<Host>) -> Mounted {
        let mut node = host.create(Kind::Page);
        node.bind(&self.title, Prop::Title);
        for part in &self.parts {
            node.append(part.mount(host));
        }
        if let Some(search) = &self.search {
            node.append(search.mount(host));
        }
        for present in &self.sheets {
            present(&mut node);
        }
        node
    }
}
