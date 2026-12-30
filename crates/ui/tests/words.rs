//! Behaviour of the collection and feedback words.

mod device;

use device::Device;
use oxispan::{
    Load, Role, Row, Signal, Source, Symbol, action, ask, browse, carousel, confirm, empty, failed,
    grid, list, notice, page, pages, progress, row, section, split, stack, tabs,
};
use oxispan_protocol::{Event, Kind, NodeId, Op, Prop, PropKey, Request};

#[derive(Clone, PartialEq)]
struct Tile {
    id: u32,
    title: String,
    symbol: Option<Symbol>,
    source: Option<Source>,
    open: bool,
}

fn tile(id: u32) -> Tile {
    Tile {
        id,
        title: format!("Tile {id}"),
        symbol: Some(Symbol::Document),
        source: None,
        open: false,
    }
}

fn tile_row(tile: &Tile) -> Row {
    let row = match tile.symbol {
        Some(symbol) => row(&tile.title).symbol(symbol),
        None => row(&tile.title),
    };
    let row = match &tile.source {
        Some(source) => row.picture(source.clone()),
        None => row,
    };
    if tile.open { row.on_open(|| {}) } else { row }
}

fn ready(ids: impl IntoIterator<Item = u32>) -> Load<Vec<Tile>> {
    Load::Ready(ids.into_iter().map(tile).collect())
}

fn edit(tiles: &Signal<Load<Vec<Tile>>>, change: impl FnOnce(&mut Vec<Tile>)) {
    tiles.update(|load| {
        if let Load::Ready(tiles) = load {
            change(tiles);
        }
    });
}

#[test]
fn a_grid_is_a_keyed_collection_with_its_stand_ins() {
    let tiles = Signal::new(Load::<Vec<Tile>>::Loading);
    let mut device = Device::page(page("P").content(
        grid(&tiles, |tile| tile.id, tile_row).otherwise(
            empty("Nothing"),
            failed("Couldn't load", action("Try again", || {})),
        ),
    ));
    let grid = device.find(Kind::Grid, "");
    assert!(device.has(Kind::Loading, ""));

    tiles.set(Load::Failed);
    device.turn();
    assert!(device.has(Kind::Failed, "Couldn't load"));

    tiles.set(Load::Ready(Vec::new()));
    device.turn();
    assert!(device.has(Kind::Empty, "Nothing"));

    tiles.set(ready([1, 2]));
    device.turn();
    assert_eq!(device.screen.titles(grid), ["Tile 1", "Tile 2"]);

    edit(&tiles, |tiles| tiles[1].title = "Other".into());
    let ops = device.turn();
    assert!(
        matches!(&ops[..], [Op::Set { prop: Prop::Title(title), .. }] if title == "Other"),
        "{ops:?}"
    );

    edit(&tiles, |tiles| {
        let first = tiles.remove(0);
        tiles.push(first);
    });
    let ops = device.turn();
    assert!(matches!(&ops[..], [Op::Place { .. }]), "{ops:?}");
    assert_eq!(device.screen.titles(grid), ["Other", "Tile 1"]);

    edit(&tiles, |tiles| drop(tiles.remove(0)));
    let ops = device.turn();
    assert!(matches!(&ops[..], [Op::Remove { .. }]), "{ops:?}");
    assert_eq!(device.screen.titles(grid), ["Tile 1"]);
}

#[test]
fn a_carousel_is_the_same_collection_along_one_line() {
    let tiles = Signal::new(ready([1, 2]));
    let opened = Signal::new(0_u32);
    let writes = opened.clone();
    let mut device = Device::page(
        page("P").content(
            carousel(
                &tiles,
                |tile| tile.id,
                move |tile| {
                    let opened = writes.clone();
                    let id = tile.id;
                    row(&tile.title)
                        .symbol(Symbol::Document)
                        .on_open(move || opened.update(|opened| *opened = id))
                },
            )
            .otherwise(
                empty("Nothing"),
                failed("Couldn't load", action("Try again", || {})),
            ),
        ),
    );
    let carousel = device.find(Kind::Carousel, "");
    assert_eq!(device.screen.titles(carousel), ["Tile 1", "Tile 2"]);

    let first = device.screen.view(carousel).unwrap().children()[0];
    assert_eq!(device.send(&Event::Activated { id: first }), []);
    assert_eq!(opened.get(), 1);

    edit(&tiles, |tiles| tiles.reverse());
    let ops = device.turn();
    assert!(matches!(&ops[..], [Op::Place { .. }]), "{ops:?}");
    assert_eq!(device.screen.titles(carousel), ["Tile 2", "Tile 1"]);

    tiles.set(Load::Failed);
    device.turn();
    assert!(device.has(Kind::Failed, "Couldn't load"));
    assert!(!device.has(Kind::Row, "Tile 1"));
}

#[test]
fn pages_follow_their_signal_and_announce_a_swipe() {
    let current = Signal::new(0_usize);
    let mut device = Device::launch(|| pages(&current).page(page("One")).page(page("Two")));
    let id = device.find(Kind::Pages, "");
    assert_eq!(device.screen.titles(id), ["One", "Two"]);
    assert_eq!(device.prop(id, PropKey::Options), None);
    assert_eq!(device.prop(id, PropKey::Selected), Some(&Prop::Selected(0)));

    assert_eq!(device.send(&Event::Selected { id, index: 1 }), []);
    assert_eq!(current.get(), 1);

    current.set(0);
    let selected = Prop::Selected(0);
    assert_eq!(device.turn(), [Op::Set { id, prop: selected }]);

    device.send(&Event::Selected { id, index: 9 });
    assert_eq!(current.get(), 0, "there is no tenth page");
}

#[test]
fn a_split_opens_beside_the_first_and_stands_in_for_nothing() {
    let open = Signal::new(None::<u32>);
    let mut device = Device::launch(|| {
        split(
            page("First"),
            &open,
            |value| page(format!("Detail {value}")),
            empty("Nothing open"),
        )
    });
    let split = device.find(Kind::Split, "");
    assert_eq!(device.screen.titles(split), ["First", "Nothing open"]);
    assert!(!device.has(Kind::Page, "Detail 1"));

    open.set(Some(1));
    device.turn();
    assert!(device.has(Kind::Page, "Detail 1") && !device.has(Kind::Empty, "Nothing open"));

    open.set(Some(2));
    device.turn();
    assert!(device.has(Kind::Page, "Detail 2") && !device.has(Kind::Page, "Detail 1"));

    let detail = device.find(Kind::Page, "Detail 2");
    device.send(&Event::Left { id: detail });
    device.turn();
    assert_eq!(open.get(), None);
    assert!(device.has(Kind::Empty, "Nothing open") && !device.has(Kind::Page, "Detail 2"));
}

#[test]
fn progress_follows_its_fraction_within_none_and_all() {
    let fraction = Signal::new(0.25);
    let mut device =
        Device::page(page("P").content(section().item(progress("Upload", fraction.clone()))));
    let id = device.find(Kind::Progress, "Upload");
    assert_eq!(device.prop(id, PropKey::Amount), Some(&Prop::Amount(0.25)));

    fraction.set(0.5);
    let half = Prop::Amount(0.5);
    assert_eq!(device.turn(), [Op::Set { id, prop: half }]);

    fraction.set(2.0);
    let all = Prop::Amount(1.0);
    assert_eq!(device.turn(), [Op::Set { id, prop: all }]);

    fraction.set(-3.0);
    let none = Prop::Amount(0.0);
    assert_eq!(device.turn(), [Op::Set { id, prop: none }]);
}

#[test]
fn a_list_and_a_grid_are_refreshable_when_they_say_so() {
    let tiles = Signal::new(ready([1, 2]));
    let refreshing = Signal::new(false);
    let asked = Signal::new(0_u32);
    let ask = {
        let (refreshing, asked) = (refreshing.clone(), asked.clone());
        move || {
            asked.update(|count| *count += 1);
            refreshing.set(true);
        }
    };
    let mut device = Device::page(
        page("P").content(
            list(&tiles, |tile| tile.id, tile_row)
                .refresh(&refreshing, ask)
                .otherwise(
                    empty("Nothing"),
                    failed("Couldn't load", action("Try again", || {})),
                ),
        ),
    );
    let id = device.find(Kind::List, "");
    assert_eq!(
        device.prop(id, PropKey::Refreshing),
        Some(&Prop::Refreshing(false))
    );

    let started = Prop::Refreshing(true);
    assert_eq!(
        device.send(&Event::Refreshed { id }),
        [Op::Set { id, prop: started }]
    );
    assert_eq!(asked.get(), 1);

    refreshing.set(false);
    let stopped = Prop::Refreshing(false);
    assert_eq!(device.turn(), [Op::Set { id, prop: stopped }]);

    // Without a refresh, the collection says nothing about being refreshed.
    drop(device);
    let device = Device::page(
        page("P").content(grid(&tiles, |tile| tile.id, tile_row).otherwise(
            empty("Nothing"),
            failed("Couldn't load", action("Try again", || {})),
        )),
    );
    let id = device.find(Kind::Grid, "");
    assert_eq!(device.prop(id, PropKey::Refreshing), None);
}

#[test]
fn a_rows_actions_change_by_difference_and_run() {
    let events = Signal::new(Vec::<&'static str>::new());
    let tiles = Signal::new(ready([1]));
    edit(&tiles, |tiles| {
        tiles[0].open = true;
        tiles[0].symbol = Some(Symbol::Delete);
    });
    let writes = events.clone();
    let mut device = Device::page(
        page("P").content(
            list(
                &tiles,
                |tile| tile.id,
                move |tile| {
                    let Some(symbol) = tile.symbol else {
                        return row(&tile.title);
                    };
                    let name = match symbol {
                        Symbol::Delete => "Delete",
                        Symbol::Edit => "Edit",
                        _ => "Other",
                    };
                    let events = writes.clone();
                    let action = action(name, move || events.update(|events| events.push(name)))
                        .role(Role::Destructive);
                    let action = if tile.open {
                        action.confirm(confirm(format!("{name} it?")))
                    } else {
                        action
                    };
                    row(&tile.title).action(action)
                },
            )
            .otherwise(
                empty("Nothing"),
                failed("Couldn't load", action("Try again", || {})),
            ),
        ),
    );
    device.find(Kind::Confirm, "Delete it?");
    let id = device.find(Kind::Action, "Delete");
    assert_eq!(device.send(&Event::Activated { id }), []);
    assert_eq!(events.get(), ["Delete"]);

    // The same words keep the node and replace its listener.
    edit(&tiles, |tiles| tiles[0].title = "Other".into());
    let ops = device.turn();
    assert!(
        matches!(
            &ops[..],
            [Op::Set {
                prop: Prop::Title(_),
                ..
            }]
        ),
        "{ops:?}"
    );
    assert_eq!(device.find(Kind::Action, "Delete"), id);
    assert_eq!(device.send(&Event::Activated { id }), []);
    assert_eq!(events.get(), ["Delete", "Delete"]);

    // Other words replace the action and its question.
    edit(&tiles, |tiles| tiles[0].symbol = Some(Symbol::Edit));
    let ops = device.turn();
    assert!(
        ops.iter()
            .any(|op| matches!(op, Op::Remove { id: gone } if *gone == id)),
        "{ops:?}"
    );
    assert!(!device.has(Kind::Action, "Delete"));
    let id = device.find(Kind::Action, "Edit");
    assert_eq!(device.send(&Event::Activated { id }), []);
    assert_eq!(events.get(), ["Delete", "Delete", "Edit"]);

    // Taken away, the action and its listener are gone.
    edit(&tiles, |tiles| tiles[0].symbol = None);
    let ops = device.turn();
    assert!(matches!(&ops[..], [Op::Remove { .. }]), "{ops:?}");
    assert!(!device.has(Kind::Action, "Edit"));
    device.send(&Event::Activated { id });
    assert_eq!(events.get(), ["Delete", "Delete", "Edit"]);
}

#[test]
fn badges_show_a_count_and_hide_zero() {
    let tiles = Signal::new(ready([1]));
    edit(&tiles, |tiles| tiles[0].open = true);
    let mut device = Device::page(
        page("P").content(
            list(
                &tiles,
                |tile| tile.id,
                |tile| {
                    let row = row(&tile.title);
                    if tile.open {
                        row.badge(3)
                    } else if tile.symbol.is_some() {
                        row.badge(0)
                    } else {
                        row
                    }
                },
            )
            .otherwise(
                empty("Nothing"),
                failed("Couldn't load", action("Try again", || {})),
            ),
        ),
    );
    let row_id = device.find(Kind::Row, "Tile 1");
    assert_eq!(device.prop(row_id, PropKey::Badge), Some(&Prop::Badge(3)));

    edit(&tiles, |tiles| tiles[0].open = false);
    let none = Prop::Badge(0);
    assert_eq!(
        device.turn(),
        [Op::Set {
            id: row_id,
            prop: none,
        }]
    );

    edit(&tiles, |tiles| tiles[0].symbol = None);
    let key = PropKey::Badge;
    assert_eq!(device.turn(), [Op::Clear { id: row_id, key }]);

    drop(device);
    let open = Signal::new(0);
    let nowhere = Signal::new(Vec::<()>::new());
    let place = |title: &str| {
        stack(
            page(title),
            &nowhere,
            |()| -> oxispan::Page<oxispan::Blank> { unreachable!("nothing is pushed") },
        )
    };
    let device = Device::launch(|| {
        tabs(&open)
            .tab("Home", Symbol::Home, place("Welcome").badge(3))
            .tab("Search", Symbol::Search, place("Find").badge(2))
            .tab("Settings", Symbol::Settings, place("Options").badge(0))
    });
    let home = device.find(Kind::Stack, "Home");
    assert_eq!(device.prop(home, PropKey::Badge), Some(&Prop::Badge(3)));
    let search = device.find(Kind::Stack, "Search");
    assert_eq!(device.prop(search, PropKey::Badge), Some(&Prop::Badge(2)));
    let settings = device.find(Kind::Stack, "Settings");
    assert_eq!(device.prop(settings, PropKey::Badge), Some(&Prop::Badge(0)));
}

#[test]
fn a_tip_follows_its_text_and_clears_when_taken_away() {
    let tip = Signal::new("Keep your changes".to_owned());
    let mut device = Device::page(page("P").action(action("Save", || {}).tip(tip.clone())));
    let id = device.find(Kind::Action, "Save");
    assert_eq!(
        device.prop(id, PropKey::Tip),
        Some(&Prop::Tip("Keep your changes".into()))
    );
    tip.set("Saves the note".into());
    let prop = Prop::Tip("Saves the note".into());
    assert_eq!(device.turn(), [Op::Set { id, prop }]);

    drop(device);
    let tiles = Signal::new(ready([1]));
    edit(&tiles, |tiles| tiles[0].open = true);
    let mut device = Device::page(
        page("P").content(
            list(
                &tiles,
                |tile| tile.id,
                |tile| {
                    let tip = if tile.open {
                        "Changes it"
                    } else {
                        "Changes the note"
                    };
                    row(&tile.title).action(action("Edit", || {}).tip(tip))
                },
            )
            .otherwise(
                empty("Nothing"),
                failed("Couldn't load", action("Try again", || {})),
            ),
        ),
    );
    let id = device.find(Kind::Action, "Edit");
    assert_eq!(
        device.prop(id, PropKey::Tip),
        Some(&Prop::Tip("Changes it".into()))
    );
    edit(&tiles, |tiles| tiles[0].open = false);
    device.turn();
    // A row's action that says something else is another action.
    let changed = device.find(Kind::Action, "Edit");
    assert_ne!(changed, id);
    assert_eq!(
        device.prop(changed, PropKey::Tip),
        Some(&Prop::Tip("Changes the note".into()))
    );
}

#[test]
fn a_notice_follows_its_subject_and_leaves_when_it_goes() {
    let subject = Signal::new(None::<u32>);
    let undone = Signal::new(0_u32);
    let writes = undone.clone();
    let mut device = Device::page(page("P").notice(&subject, move |number| {
        let number = *number;
        let undone = writes.clone();
        notice(format!("Deleted {number}"))
            .action(action("Undo", move || undone.update(|count| *count += 1)))
    }));
    assert!(!device.has(Kind::Notice, "Deleted 2"));

    subject.set(Some(2));
    device.turn();
    let id = device.find(Kind::Notice, "Deleted 2");
    let action_id = device.find(Kind::Action, "Undo");
    assert_eq!(device.send(&Event::Activated { id: action_id }), []);
    assert_eq!(undone.get(), 1);

    let ops = device.send(&Event::Left { id });
    assert_eq!(subject.get(), None);
    assert!(matches!(&ops[..], [Op::Remove { .. }]), "{ops:?}");
    assert!(!device.has(Kind::Notice, "Deleted 2"));

    subject.set(Some(3));
    device.turn();
    device.find(Kind::Notice, "Deleted 3");
}

#[test]
fn a_rows_picture_is_a_source_in_every_collection() {
    let tiles = Signal::new(ready([1]));
    let mut device = Device::page(page("P").content(
        grid(&tiles, |tile| tile.id, tile_row).otherwise(
            empty("Nothing"),
            failed("Couldn't load", action("Try again", || {})),
        ),
    ));
    let collection = device.find(Kind::Grid, "");
    let row = device.screen.view(collection).expect("the grid").children()[0];
    assert_eq!(device.prop(row, PropKey::Source), None);

    edit(&tiles, |tiles| {
        tiles[0].source = Some(Source::Asset("cover".into()));
    });
    let picture = Prop::Source(Source::Asset("cover".into()));
    assert_eq!(
        device.turn(),
        [Op::Set {
            id: row,
            prop: picture.clone(),
        }]
    );

    // The same row says the source in a carousel and in a list too.
    drop(device);
    let tiles = Signal::new(Load::Ready(vec![Tile {
        source: Some(Source::Asset("cover".into())),
        ..tile(1)
    }]));
    let device = Device::page(
        page("P")
            .content(carousel(&tiles, |tile| tile.id, tile_row).otherwise(
                empty("Nothing"),
                failed("Couldn't load", action("Try again", || {})),
            ))
            .content(list(&tiles, |tile| tile.id, tile_row).otherwise(
                empty("Nothing"),
                failed("Couldn't load", action("Try again", || {})),
            )),
    );
    for kind in [Kind::Carousel, Kind::List] {
        let collection = device.find(kind, "");
        let row = device
            .screen
            .view(collection)
            .expect("a collection")
            .children()[0];
        assert_eq!(device.prop(row, PropKey::Source), Some(&picture));
    }
}

#[test]
fn a_pull_always_ends_the_spinner() {
    let tiles = Signal::new(ready([1]));
    let refreshing = Signal::new(false);
    let asked = Signal::new(0_u32);
    let ask = {
        let asked = asked.clone();
        move || asked.update(|count| *count += 1)
    };
    let mut device = Device::page(
        page("P").content(
            list(&tiles, |tile| tile.id, tile_row)
                .refresh(&refreshing, ask)
                .otherwise(
                    empty("Nothing"),
                    failed("Couldn't load", action("Try again", || {})),
                ),
        ),
    );
    let id = device.find(Kind::List, "");
    let ended = Prop::Refreshing(false);
    assert_eq!(
        device.send(&Event::Refreshed { id }),
        [Op::Set {
            id,
            prop: ended.clone(),
        }]
    );
    assert_eq!(asked.get(), 1);

    // Switching it on and off before the turn still answers with its value.
    let flicker = Signal::new(false);
    let ask = {
        let flicker = flicker.clone();
        move || {
            flicker.set(true);
            flicker.set(false);
        }
    };
    drop(device);
    let mut device = Device::page(
        page("P").content(
            list(&tiles, |tile| tile.id, tile_row)
                .refresh(&flicker, ask)
                .otherwise(
                    empty("Nothing"),
                    failed("Couldn't load", action("Try again", || {})),
                ),
        ),
    );
    let id = device.find(Kind::List, "");
    assert_eq!(
        device.send(&Event::Refreshed { id }),
        [Op::Set { id, prop: ended }]
    );
}

#[test]
fn two_refreshable_lists_on_a_page_answer_together() {
    let tiles = Signal::new(ready([1]));
    let (first_refreshing, second_refreshing) = (Signal::new(false), Signal::new(false));
    let (first_asked, second_asked) = (Signal::new(0_u32), Signal::new(0_u32));
    let first_ask = {
        let (refreshing, asked) = (first_refreshing.clone(), first_asked.clone());
        move || {
            asked.update(|count| *count += 1);
            refreshing.set(true);
        }
    };
    let second_ask = {
        let (refreshing, asked) = (second_refreshing.clone(), second_asked.clone());
        move || {
            asked.update(|count| *count += 1);
            refreshing.set(true);
        }
    };
    let mut device = Device::page(
        page("P")
            .content(
                list(&tiles, |tile| tile.id, tile_row)
                    .refresh(&first_refreshing, first_ask)
                    .otherwise(
                        empty("Nothing"),
                        failed("Couldn't load", action("Try again", || {})),
                    ),
            )
            .content(
                list(&tiles, |tile| tile.id, tile_row)
                    .refresh(&second_refreshing, second_ask)
                    .otherwise(
                        empty("Nothing"),
                        failed("Couldn't load", action("Try again", || {})),
                    ),
            ),
    );
    let count = u32::try_from(device.screen.len()).expect("a small tree");
    let lists: Vec<NodeId> = (1..count)
        .map(NodeId)
        .filter(|id| {
            device
                .screen
                .view(*id)
                .is_some_and(|view| view.kind() == Kind::List)
        })
        .collect();
    assert_eq!(lists.len(), 2);
    for id in &lists {
        device.app.dispatch(&Event::Refreshed { id: *id });
    }
    let ops = device.turn();
    assert_eq!((first_asked.get(), second_asked.get()), (1, 1));
    for id in lists {
        assert!(
            ops.contains(&Op::Set {
                id,
                prop: Prop::Refreshing(true),
            }),
            "{ops:?}"
        );
    }
}

#[test]
fn a_tab_badge_follows_a_count() {
    let open = Signal::new(0);
    let count = Signal::new(2_u32);
    let nowhere = Signal::new(Vec::<()>::new());
    let place = |title: &str| {
        stack(
            page(title),
            &nowhere,
            |()| -> oxispan::Page<oxispan::Blank> { unreachable!("nothing is pushed") },
        )
    };
    let mut device = Device::launch(|| {
        tabs(&open)
            .tab("Home", Symbol::Home, place("Welcome").badge(count.clone()))
            .tab("Search", Symbol::Search, place("Find"))
    });
    let home = device.find(Kind::Stack, "Home");
    assert_eq!(device.prop(home, PropKey::Badge), Some(&Prop::Badge(2)));

    count.set(5);
    let five = Prop::Badge(5);
    assert_eq!(
        device.turn(),
        [Op::Set {
            id: home,
            prop: five
        }]
    );

    count.set(0);
    let none = Prop::Badge(0);
    assert_eq!(
        device.turn(),
        [Op::Set {
            id: home,
            prop: none
        }]
    );
}

#[derive(Clone, PartialEq)]
struct Step {
    id: u32,
    title: String,
    actions: usize,
    confirm: bool,
    live: bool,
}

fn step_row(step: &Step) -> Row {
    let mut result = row(&step.title);
    for index in 0..step.actions {
        let title = format!("Action {index}");
        let action = if step.live {
            action(move || title.clone(), || {})
        } else {
            action(title, || {})
        };
        let action = if step.confirm {
            action.confirm(confirm(format!("Sure {index}?")))
        } else {
            action
        };
        result = result.action(action);
    }
    result
}

fn step_device(steps: &Signal<Load<Vec<Step>>>) -> Device {
    Device::page(
        page("P").content(list(steps, |step| step.id, step_row).otherwise(
            empty("Nothing"),
            failed("Couldn't load", action("Try again", || {})),
        )),
    )
}

fn change_step(steps: &Signal<Load<Vec<Step>>>, change: impl FnOnce(&mut Step)) {
    steps.update(|load| {
        if let Load::Ready(steps) = load {
            change(&mut steps[0]);
        }
    });
}

fn step_signal(live: bool) -> Signal<Load<Vec<Step>>> {
    Signal::new(Load::Ready(vec![Step {
        id: 1,
        title: "Step".into(),
        actions: 1,
        confirm: false,
        live,
    }]))
}

#[test]
fn a_fixed_action_keeps_its_node_only_for_the_same_words() {
    let signal = step_signal(false);
    let mut device = step_device(&signal);
    let first = device.find(Kind::Action, "Action 0");

    // A new question is new words: the action is mounted again.
    change_step(&signal, |step| step.confirm = true);
    let ops = device.turn();
    let with = device.find(Kind::Action, "Action 0");
    assert_ne!(with, first);
    assert!(device.has(Kind::Confirm, "Sure 0?"));
    assert!(
        ops.iter()
            .any(|op| matches!(op, Op::Remove { id } if *id == first)),
        "{ops:?}"
    );

    // Removing it mounts it again too.
    change_step(&signal, |step| step.confirm = false);
    let ops = device.turn();
    let bare = device.find(Kind::Action, "Action 0");
    assert_ne!(bare, with);
    assert!(!device.has(Kind::Confirm, "Sure 0?"));
    assert!(
        ops.iter()
            .any(|op| matches!(op, Op::Remove { id } if *id == with)),
        "{ops:?}"
    );

    // The same words keep it.
    change_step(&signal, |step| step.title = "Other".into());
    let ops = device.turn();
    assert_eq!(device.find(Kind::Action, "Action 0"), bare);
    assert!(
        !ops.iter().any(|op| matches!(
            op,
            Op::Remove { .. }
                | Op::Create {
                    kind: Kind::Action,
                    ..
                }
        )),
        "{ops:?}"
    );

    // More actions add one without touching the first.
    change_step(&signal, |step| step.actions = 2);
    let ops = device.turn();
    let second = device.find(Kind::Action, "Action 1");
    assert_eq!(device.find(Kind::Action, "Action 0"), bare);
    assert!(
        ops.iter()
            .any(|op| matches!(op, Op::Create { kind: Kind::Action, id } if *id == second)),
        "{ops:?}"
    );

    // Fewer actions remove the last and keep the first.
    change_step(&signal, |step| step.actions = 1);
    assert_eq!(device.turn(), [Op::Remove { id: second }]);
    assert_eq!(device.find(Kind::Action, "Action 0"), bare);
    assert!(!device.has(Kind::Action, "Action 1"));
}

#[test]
fn an_action_that_asks_the_system_asks_for_the_row_as_it_is_now() {
    let tiles = Signal::new(ready([1]));
    let mut device = Device::page(
        page("P").content(
            list(
                &tiles,
                |tile| tile.id,
                |tile| tile_row(tile).action(ask("Show", browse(&tile.title), |_| {})),
            )
            .otherwise(
                empty("Nothing"),
                failed("Failed", action("Try again", || {})),
            ),
        ),
    );
    device.turn();

    edit(&tiles, |tiles| tiles[0].title = "Other".into());
    let ops = device.turn();
    assert!(
        ops.iter().any(|op| matches!(
            op,
            Op::Set { prop: Prop::Request(Request::Browse { address }), .. } if address == "Other"
        )),
        "{ops:?}"
    );
}

#[test]
fn a_live_action_is_mounted_again() {
    let signal = step_signal(true);
    let mut device = step_device(&signal);
    let live = device.find(Kind::Action, "Action 0");

    change_step(&signal, |step| step.title = "Other".into());
    let ops = device.turn();
    let again = device.find(Kind::Action, "Action 0");
    assert_ne!(again, live);
    assert!(
        ops.iter()
            .any(|op| matches!(op, Op::Remove { id } if *id == live)),
        "{ops:?}"
    );
}

#[test]
fn a_cell_without_a_picture_keeps_its_title() {
    let mut tiles = ready([1]);
    if let Load::Ready(tiles) = &mut tiles {
        tiles[0].symbol = None;
    }
    let tiles = Signal::new(tiles);
    let device = Device::page(
        page("P").content(grid(&tiles, |tile| tile.id, tile_row).otherwise(
            empty("Nothing"),
            failed("Couldn't load", action("Try again", || {})),
        )),
    );
    device.find(Kind::Row, "Tile 1");
}
