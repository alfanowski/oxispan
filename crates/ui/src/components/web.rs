use std::rc::Rc;

use ferrux_protocol::{Event, Kind, Prop};

use crate::dynamic::Dynamic;
use crate::host::{Describe, Host, Mounted};

/// Who hears that the web view went somewhere.
type Navigate = Rc<dyn Fn(&str)>;

/// A web page, drawn by the system's web view.
#[derive(Clone)]
pub struct Web {
    address: Dynamic<String>,
    hosts: Option<Vec<String>>,
    session: bool,
    on_navigate: Option<Navigate>,
}

/// A web view at `address`.
///
/// Links to the host of `address` stay inside; every other link opens in the
/// browser. [`keep_inside`](Self::keep_inside) names the hosts instead.
pub fn web(address: impl Into<Dynamic<String>>) -> Web {
    Web {
        address: address.into(),
        hosts: None,
        session: false,
        on_navigate: None,
    }
}

impl Web {
    /// Called on the core thread when the user goes to another address that
    /// stays inside.
    #[must_use]
    pub fn on_navigate(mut self, on_navigate: impl Fn(&str) + 'static) -> Self {
        self.on_navigate = Some(Rc::new(on_navigate));
        self
    }

    /// The hosts that stay inside the web view; every other opens in the
    /// browser.
    #[must_use]
    pub fn keep_inside(mut self, hosts: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.hosts = Some(
            hosts
                .into_iter()
                .map(|host| host.into().trim().to_ascii_lowercase())
                .filter(|host| !host.is_empty())
                .collect(),
        );
        self
    }

    /// Keeps cookies and data across pages, instead of a private store that
    /// goes away with them.
    #[must_use]
    pub fn lasting_session(mut self) -> Self {
        self.session = true;
        self
    }
}

/// The host of `address`, when it names one.
fn host_of(address: &str) -> Option<String> {
    let rest = address.trim().split_once("://")?.1;
    let authority = rest.split(['/', '?', '#']).next()?;
    let authority = authority.rsplit('@').next()?;
    let host = if let Some(literal) = authority.strip_prefix('[') {
        literal.split(']').next()?
    } else {
        authority.split(':').next()?
    };
    (!host.is_empty()).then(|| host.to_ascii_lowercase())
}

impl Describe for Web {
    fn mount(&self, host: &Rc<Host>) -> Mounted {
        let mut node = host.create(Kind::Web);
        node.bind(&self.address, Prop::Address);
        if let Some(hosts) = &self.hosts {
            node.set(Prop::Hosts(hosts.clone()));
        } else {
            let address = self.address.clone();
            let hosts = Dynamic::Live(Rc::new(move || {
                host_of(&address.get()).into_iter().collect()
            }));
            node.bind(&hosts, Prop::Hosts);
        }
        node.set(Prop::Persistent(self.session));
        if let Some(on_navigate) = &self.on_navigate {
            let on_navigate = Rc::clone(on_navigate);
            node.listen(move |event| {
                if let Event::Navigated { address, .. } = event {
                    on_navigate(address);
                }
            });
        }
        node
    }
}
