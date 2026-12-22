//! Whole applications, driven through the wire and checked by the reference
//! renderer.

use ferrux::{
    App, Load, Page, Row, Signal, Stack, action, empty, failed, field, list, page, row, section,
    stack, toggle,
};
use ferrux_headless::Headless;
use ferrux_protocol::{Batch, Event, Kind, NodeId, Op, Prop, PropKey};

/// An application and its renderer, talking in bytes as on a device.
struct Device {
    app: App,
    screen: Headless,
}

impl Device {
    fn launch(stack: &Stack) -> Self {
        let mut device = Self {
            app: App::launch(stack),
            screen: Headless::new(),
        };
        device.turn();
        device
    }

    fn page(page: Page) -> Self {
        Self::launch(&stack(page, &Signal::new(Vec::<()>::new()), |()| {
            unreachable!("nothing is pushed")
        }))
    }

    /// Runs one turn and returns the ops it took.
    fn turn(&mut self) -> Vec<Op> {
        let Some(batch) = self.app.turn() else {
            return Vec::new();
        };
        let batch = Batch::decode(&batch.encode()).expect("the batch is well formed");
        self.screen
            .apply(&batch)
            .unwrap_or_else(|violation| panic!("{violation}"));
        batch.ops
    }

    fn send(&mut self, event: &Event) -> Vec<Op> {
        let event = Event::decode(&event.encode()).expect("the event is well formed");
        self.app.dispatch(&event);
        self.turn()
    }

    fn find(&self, kind: Kind, title: &str) -> NodeId {
        self.screen
            .find(kind, title)
            .unwrap_or_else(|| panic!("no {kind:?} {title:?} in:\n{}", self.screen))
    }

    fn has(&self, kind: Kind, title: &str) -> bool {
        self.screen.find(kind, title).is_some()
    }
}

#[derive(Clone, PartialEq)]
struct Item {
    id: u32,
    name: String,
    note: Option<String>,
}

fn item(id: u32) -> Item {
    Item {
        id,
        name: format!("Item {id}"),
        note: None,
    }
}

fn item_row(item: &Item) -> Row {
    let row = row(&item.name);
    match &item.note {
        Some(note) => row.detail(note),
        None => row,
    }
}

type Items = Signal<Load<Vec<Item>>>;

fn items_page(items: &Items) -> Page {
    let retry = {
        let items = items.clone();
        move || items.set(Load::Loading)
    };
    page("Items").content(list(items, |item| item.id, item_row).otherwise(
        empty("Nothing yet"),
        failed("Couldn't load", action("Try again", retry)),
    ))
}

fn ready(ids: impl IntoIterator<Item = u32>) -> Load<Vec<Item>> {
    Load::Ready(ids.into_iter().map(item).collect())
}

fn edit(items: &Items, change: impl FnOnce(&mut Vec<Item>)) {
    items.update(|load| match load {
        Load::Ready(items) => change(items),
        _ => panic!("the items are not here"),
    });
}

#[test]
fn a_list_goes_through_all_its_states() {
    let items = Items::new(Load::Loading);
    let mut device = Device::page(items_page(&items));
    assert!(device.has(Kind::Loading, ""));

    items.set(Load::Failed);
    device.turn();
    assert!(device.has(Kind::Failed, "Couldn't load") && !device.has(Kind::Loading, ""));

    let id = device.find(Kind::Action, "Try again");
    device.send(&Event::Activated { id });
    assert!(device.has(Kind::Loading, "") && !device.has(Kind::Action, "Try again"));

    items.set(ready([]));
    device.turn();
    assert!(device.has(Kind::Empty, "Nothing yet"));

    items.set(ready([1, 2]));
    device.turn();
    let list = device.find(Kind::List, "");
    assert_eq!(device.screen.titles(list), ["Item 1", "Item 2"]);

    items.set(ready([]));
    device.turn();
    assert!(device.has(Kind::Empty, "Nothing yet") && !device.has(Kind::Row, "Item 1"));
}

#[test]
fn one_change_among_ten_thousand_rows_is_one_op() {
    let items = Items::new(ready(0..10_000));
    let mut device = Device::page(items_page(&items));

    edit(&items, |items| items[5_000].name = "Changed".into());
    let ops = device.turn();
    assert!(
        matches!(&ops[..], [Op::Set { prop: Prop::Title(title), .. }] if title == "Changed"),
        "{ops:?}"
    );

    edit(&items, |items| {
        let first = items.remove(0);
        items.push(first);
    });
    let ops = device.turn();
    assert!(matches!(&ops[..], [Op::Place { .. }]), "{ops:?}");

    edit(&items, |items| drop(items.remove(5_000)));
    let ops = device.turn();
    assert!(matches!(&ops[..], [Op::Remove { .. }]), "{ops:?}");
}

#[test]
fn a_detail_that_goes_away_is_cleared() {
    let items = Items::new(ready([1]));
    let mut device = Device::page(items_page(&items));
    edit(&items, |items| items[0].note = Some("new".into()));
    device.turn();
    edit(&items, |items| items[0].note = None);
    let id = device.find(Kind::Row, "Item 1");
    let key = PropKey::Detail;
    assert_eq!(device.turn(), [Op::Clear { id, key }]);
}

/// A small deterministic generator: xorshift.
struct Dice(u32);

impl Dice {
    fn below(&mut self, limit: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0 as usize % limit
    }
}

#[test]
fn any_edit_leaves_the_screen_equal_to_the_state() {
    let items = Items::new(ready(0..20));
    let mut device = Device::page(items_page(&items));
    let mut dice = Dice(0x2545_F491);
    let mut next_id = 20;
    for _ in 0..2_000 {
        edit(&items, |items| {
            for _ in 0..=dice.below(6) {
                let at = dice.below(items.len() + 1);
                match dice.below(4) {
                    0 | 1 if at < items.len() => {
                        let moved = items.remove(at);
                        items.insert(dice.below(items.len() + 1), moved);
                    }
                    2 if at < items.len() => drop(items.remove(at)),
                    _ if items.len() < 40 => {
                        items.insert(at, item(next_id));
                        next_id += 1;
                    }
                    _ => items.reverse(),
                }
            }
        });
        device.turn();
        let list = device.find(Kind::List, "");
        items.with(|load| {
            let Load::Ready(items) = load else { return };
            let expected: Vec<&str> = items.iter().map(|item| item.name.as_str()).collect();
            if !expected.is_empty() {
                assert_eq!(device.screen.titles(list), expected);
                // App, stack, page, list and the rows: nothing leaks.
                assert_eq!(device.screen.len(), 4 + expected.len());
            }
        });
    }
}

#[test]
fn typing_is_never_echoed_nor_undone() {
    let name = Signal::new(String::new());
    let mut device = Device::page(page("Profile").content(section().item(field("Name", &name))));
    let id = device.find(Kind::Field, "Name");

    let typed = device.screen.type_text(id, "Ad");
    assert_eq!(device.send(&typed), [], "an echo would move the cursor");
    assert_eq!(name.get(), "Ad");

    // The application writes while the user types on: the write is late, and
    // the keystroke wins on both sides.
    name.set("Grace".into());
    let typed = device.screen.type_text(id, "Ada");
    device.turn();
    assert_eq!(device.screen.view(id).unwrap().text(), "Ada");
    device.send(&typed);
    assert_eq!(name.get(), "Ada");

    // Nothing in flight: the application's write goes through.
    name.set(String::new());
    device.turn();
    assert_eq!(device.screen.view(id).unwrap().text(), "");
}

#[test]
fn a_toggle_and_its_signal_follow_each_other() {
    let on = Signal::new(false);
    let mut device = Device::page(page("Settings").content(section().item(toggle("Sounds", &on))));
    let id = device.find(Kind::Toggle, "Sounds");
    assert_eq!(device.send(&Event::Toggled { id, on: true }), []);
    assert!(on.get());
    on.set(false);
    let prop = Prop::On(false);
    assert_eq!(device.turn(), [Op::Set { id, prop }]);
}

#[test]
fn a_tap_that_crosses_a_disable_does_nothing() {
    let (enabled, saved) = (Signal::new(true), Signal::new(0));
    let save = {
        let saved = saved.clone();
        move || saved.update(|saved| *saved += 1)
    };
    let mut device =
        Device::page(page("Edit").action(action("Save", save).enabled(enabled.clone())));
    let id = device.find(Kind::Action, "Save");
    device.send(&Event::Activated { id });
    enabled.set(false);
    device.send(&Event::Activated { id });
    assert_eq!(saved.get(), 1);
}

#[test]
fn the_path_and_the_stack_follow_each_other() {
    let path = Signal::new(Vec::new());
    let mut device = Device::launch(&stack(page("Home"), &path, |route: &&str| page(*route)));
    let pages = |device: &Device| {
        let stack = device.find(Kind::Stack, "");
        device.screen.titles(stack).join(" > ")
    };

    path.update(|path| path.extend(["Album", "Photo"]));
    device.turn();
    assert_eq!(pages(&device), "Home > Album > Photo");

    // Back by hand.
    let id = device.find(Kind::Page, "Photo");
    let ops = device.send(&Event::Left { id });
    assert_eq!((path.get(), ops), (vec!["Album"], vec![Op::Remove { id }]));

    // Back by hand again, with the event sent twice.
    let id = device.find(Kind::Page, "Album");
    device.send(&Event::Left { id });
    device.send(&Event::Left { id });
    assert_eq!(pages(&device), "Home");

    path.set(vec!["Album"]);
    device.turn();
    path.set(vec!["Settings"]);
    device.turn();
    assert_eq!(pages(&device), "Home > Settings");
}

#[test]
fn a_live_title_sends_only_real_changes() {
    let count = Signal::new(1);
    let title = {
        let count = count.clone();
        move || if count.get() > 9 { "Many" } else { "Few" }.to_owned()
    };
    let mut device = Device::page(page(title));
    count.set(2);
    assert_eq!(device.turn(), []);
    count.set(10);
    assert_eq!(device.turn().len(), 1);
    assert!(device.has(Kind::Page, "Many"));
}
