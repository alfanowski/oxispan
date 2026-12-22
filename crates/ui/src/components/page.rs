use std::rc::Rc;

use ferrux_core::Signal;
use ferrux_protocol::{Event, Kind, Prop};

use super::search::{Search, search};
use super::{Action, Canvas, Collection, Map, Menu, Notice, Section, Video, Web};
use crate::dynamic::Dynamic;
use crate::elsewhere::Native;
use crate::host::{Describe, Host, Mounted};

/// A page that has no content yet.
#[derive(Clone, Copy)]
pub struct Blank;

/// Sections and lists, one under another.
#[derive(Clone, Default)]
pub struct Sections(Vec<Rc<dyn Describe>>);

/// The one view word that fills a page.
#[derive(Clone)]
pub struct Filled(Rc<dyn Describe>);

mod sealed {
    pub trait Sealed {}
}

/// What a page holds, mounted under its title and around its chrome.
pub trait Body: sealed::Sealed {
    /// Points the page's body into `node`'s children.
    fn mount(&self, node: &mut Mounted, host: &Rc<Host>);
}

impl sealed::Sealed for Blank {}
impl sealed::Sealed for Sections {}
impl sealed::Sealed for Filled {}

impl Body for Blank {
    fn mount(&self, _: &mut Mounted, _: &Rc<Host>) {}
}

impl Body for Sections {
    fn mount(&self, node: &mut Mounted, host: &Rc<Host>) {
        for part in &self.0 {
            node.append(part.mount(host));
        }
    }
}

impl Body for Filled {
    fn mount(&self, node: &mut Mounted, host: &Rc<Host>) {
        node.append(self.0.mount(host));
    }
}

/// What a [`Page`] can hold.
///
/// A page-filling word is alone in its page, so it is not page content:
///
/// ```compile_fail
/// use ferrux::{page, section, web};
///
/// page("Web").content(section()).fill(web("https://example.com"));
/// ```
///
/// ```compile_fail
/// use ferrux::{page, section, web};
///
/// page("Web").fill(web("https://example.com")).content(section());
/// ```
pub trait PageContent: Describe {}

impl PageContent for Collection {}
impl PageContent for Section {}

/// A word that fills its page alone, without a collection view.
pub trait PageFilling: Describe {}

impl PageFilling for Web {}
impl PageFilling for Video {}
impl<T, K> PageFilling for Map<T, K>
where
    T: Clone + PartialEq + 'static,
    K: Clone + Eq + std::hash::Hash + 'static,
{
}
impl PageFilling for Canvas {}

/// What a [`Page`] can offer to do.
pub trait PageAction: Describe {}

impl PageAction for Action {}
impl PageAction for Menu {}
impl<T: PageAction> PageAction for Native<T> {}

/// Adds a sheet to a page being mounted.
type Present = dyn Fn(&mut Mounted);

/// One screen of content.
#[derive(Clone)]
pub struct Page<S = Sections> {
    title: Dynamic<String>,
    body: S,
    actions: Vec<Rc<dyn Describe>>,
    search: Option<Search>,
    sheets: Vec<Rc<Present>>,
    notices: Vec<Rc<Present>>,
}

/// A page called `title`.
pub fn page(title: impl Into<Dynamic<String>>) -> Page<Blank> {
    Page {
        title: title.into(),
        body: Blank,
        actions: Vec::new(),
        search: None,
        sheets: Vec::new(),
        notices: Vec::new(),
    }
}

impl Page<Blank> {
    /// Adds a section or list as the page's content.
    #[must_use]
    pub fn content(self, content: impl PageContent + 'static) -> Page<Sections> {
        self.with_body(Sections(vec![Rc::new(content)]))
    }

    /// Fills the page with one view word, which then stands alone in it.
    #[must_use]
    pub fn fill(self, content: impl PageFilling + 'static) -> Page<Filled> {
        self.with_body(Filled(Rc::new(content)))
    }
}

impl Page<Sections> {
    /// Adds content under what is already there.
    #[must_use]
    pub fn content(mut self, content: impl PageContent + 'static) -> Self {
        self.body.0.push(Rc::new(content));
        self
    }
}

impl<S> Page<S> {
    fn with_body<B>(self, body: B) -> Page<B> {
        Page {
            title: self.title,
            body,
            actions: self.actions,
            search: self.search,
            sheets: self.sheets,
            notices: self.notices,
        }
    }

    /// Adds something the user can do about the whole page. Where it goes is
    /// the platform's choice, guided by its role.
    #[must_use]
    pub fn action(mut self, action: impl PageAction + 'static) -> Self {
        self.actions.push(Rc::new(action));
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
    pub fn sheet<T, R>(
        mut self,
        subject: &Signal<Option<T>>,
        page: impl Fn(&T) -> Page<R> + 'static,
    ) -> Self
    where
        T: Clone + PartialEq + 'static,
        R: Body + 'static,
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

    /// Shows a notice while `subject` has a value, described from it. When
    /// the notice goes away, the value goes.
    #[must_use]
    pub fn notice<T>(
        mut self,
        subject: &Signal<Option<T>>,
        notice: impl Fn(&T) -> Notice + 'static,
    ) -> Self
    where
        T: Clone + PartialEq + 'static,
    {
        let (subject, notice) = (subject.clone(), Rc::new(notice));
        self.notices.push(Rc::new(move |node| {
            let (dismissed, notice) = (subject.clone(), Rc::clone(&notice));
            node.append_optional(&subject, move |host, value| {
                let notice = notice(value).mount(host);
                let dismissed = dismissed.clone();
                notice.listen(move |event| {
                    if matches!(event, Event::Left { .. }) {
                        dismissed.set(None);
                    }
                });
                notice
            });
        }));
        self
    }
}

impl<S: Body> Describe for Page<S> {
    fn mount(&self, host: &Rc<Host>) -> Mounted {
        let mut node = host.create(Kind::Page);
        node.bind(&self.title, Prop::Title);
        self.body.mount(&mut node, host);
        for action in &self.actions {
            node.append(action.mount(host));
        }
        if let Some(search) = &self.search {
            node.append(search.mount(host));
        }
        for present in &self.sheets {
            present(&mut node);
        }
        for notice in &self.notices {
            notice(&mut node);
        }
        node
    }
}
