use std::hash::Hash;
use std::rc::Rc;

use oxispan_core::{Effect, Signal};
use oxispan_protocol::{Coordinate, Event, Kind, Prop, Symbol};

use crate::dynamic::Dynamic;
use crate::host::{Describe, Host, Mounted};
use crate::keyed::{Keyed, Value};

/// One place on a map.
#[derive(Clone)]
pub struct Pin {
    coordinate: Coordinate,
    title: String,
    symbol: Option<Symbol>,
    select: Option<Rc<dyn Fn()>>,
}

/// A pin at `coordinate`, called `title`.
pub fn pin(coordinate: Coordinate, title: impl Into<String>) -> Pin {
    Pin {
        coordinate,
        title: title.into(),
        symbol: None,
        select: None,
    }
}

impl Pin {
    /// The idea its icon stands for.
    #[must_use]
    pub fn symbol(mut self, symbol: Symbol) -> Self {
        self.symbol = Some(symbol);
        self
    }
}

impl Pin {
    /// Says what the pin is onto `node`, compared with `previous` when it is
    /// an update. One description serves both paths.
    fn describe(&self, node: &Mounted, previous: Option<Self>) {
        let (coordinate, title, symbol) = match previous {
            Some(Pin {
                coordinate,
                title,
                symbol,
                ..
            }) => (Some(coordinate), Some(title), symbol),
            None => (None, None, None),
        };
        node.say(coordinate, &self.coordinate, Prop::Coordinate);
        node.say(title, &self.title, Prop::Title);
        node.say(symbol, self.symbol.as_ref(), Prop::Symbol);
    }

    fn listen(&self, node: &Mounted) {
        let select = self.select.clone();
        node.listen(move |event| {
            if matches!(event, Event::Activated { .. })
                && let Some(select) = &select
            {
                select();
            }
        });
    }
}

impl Value for Pin {
    fn mount(&self, host: &Rc<Host>) -> Mounted {
        let node = host.create(Kind::Pin);
        self.describe(&node, None);
        self.listen(&node);
        node
    }

    fn update(&self, node: &mut Mounted, previous: Self) {
        self.describe(node, Some(previous));
        self.listen(node);
    }
}

/// Who hears that a place was chosen.
type Select<T> = Rc<dyn Fn(&T)>;

/// Places on a map, told apart by key.
#[derive(Clone)]
pub struct Map<T, K> {
    description: Dynamic<String>,
    places: Signal<Vec<T>>,
    key: Rc<dyn Fn(&T) -> K>,
    pin: Rc<dyn Fn(&T) -> Pin>,
    select: Option<Select<T>>,
}

/// A map described by `description`, with one pin for each of `places`.
///
/// `key` says that an item is the same place even if it moved or changed, and
/// has to be unique. The visible region belongs to the renderer: it fits the
/// places at first, and then belongs to the user.
pub fn map<T, K>(
    description: impl Into<Dynamic<String>>,
    places: &Signal<Vec<T>>,
    key: impl Fn(&T) -> K + 'static,
    pin: impl Fn(&T) -> Pin + 'static,
) -> Map<T, K> {
    Map {
        description: description.into(),
        places: places.clone(),
        key: Rc::new(key),
        pin: Rc::new(pin),
        select: None,
    }
}

impl<T, K> Map<T, K> {
    /// Called on the core thread when the user chooses a place.
    #[must_use]
    pub fn on_select(mut self, select: impl Fn(&T) + 'static) -> Self {
        self.select = Some(Rc::new(select));
        self
    }
}

impl<T, K> Describe for Map<T, K>
where
    T: Clone + PartialEq + 'static,
    K: Clone + Eq + Hash + 'static,
{
    fn mount(&self, host: &Rc<Host>) -> Mounted {
        let mut node = host.create(Kind::Map);
        node.bind(&self.description, Prop::Title);

        let pin = Rc::clone(&self.pin);
        let select = self.select.clone();
        let build = Rc::new(move |item: &T| -> Pin {
            let mut value = pin(item);
            if let Some(select) = &select {
                let (select, item) = (Rc::clone(select), item.clone());
                value.select = Some(Rc::new(move || select(&item)));
            }
            value
        });
        let mut pins = Keyed::new(Rc::clone(host), node.id, Rc::clone(&self.key), build);
        let places = self.places.clone();
        node.keep(Effect::new(move || {
            places.with(|places| pins.show(places));
        }));
        node
    }
}
