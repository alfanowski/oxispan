//! The views the system draws: what they say, what they hear, and what they
//! send when something changes.

mod device;

use std::cell::RefCell;
use std::rc::Rc;

use device::Device;
use ferrux::{
    Coordinate, Drawing, Signal, Source, Symbol, drawing, field, link_preview, map, page, pin,
    section, text, video, web,
};
use ferrux_protocol::{Event, Kind, Op, Prop, PropKey};

#[test]
fn a_web_view_keeps_its_host_inside_and_hears_navigation() {
    let heard = Rc::new(RefCell::new(Vec::new()));
    let on_navigate = {
        let heard = Rc::clone(&heard);
        move |address: &str| heard.borrow_mut().push(address.to_owned())
    };
    let mut device =
        Device::page(page("P").content(
            section().item(web("https://Example.com:8443/start").on_navigate(on_navigate)),
        ));
    let id = device.find(Kind::Web, "");
    assert_eq!(
        device.prop(id, PropKey::Address),
        Some(&Prop::Address("https://Example.com:8443/start".into()))
    );
    assert_eq!(
        device.prop(id, PropKey::Hosts),
        None,
        "the host of the address is the renderer's, not a rule sent by the core"
    );
    assert_eq!(
        device.prop(id, PropKey::Persistent),
        Some(&Prop::Persistent(false))
    );

    let event = Event::Navigated {
        id,
        address: "https://example.com/next".into(),
    };
    assert_eq!(device.send(&event), []);
    assert_eq!(heard.borrow().as_slice(), ["https://example.com/next"]);
}

#[test]
fn a_web_view_names_only_its_additional_hosts_and_persists() {
    let address = Signal::new("https://example.com".to_owned());
    let mut device = Device::page(
        page("P").content(
            section().item(
                web(address.clone())
                    .keep_inside(["Example.com", "docs.example.com"])
                    .persistent(),
            ),
        ),
    );
    let id = device.find(Kind::Web, "");
    assert_eq!(
        device.prop(id, PropKey::Hosts),
        Some(&Prop::Hosts(vec![
            "example.com".into(),
            "docs.example.com".into()
        ]))
    );
    assert_eq!(
        device.prop(id, PropKey::Persistent),
        Some(&Prop::Persistent(true))
    );

    address.set("https://notes.example.org/a".into());
    let ops = device.turn();
    assert!(ops.iter().any(|op| matches!(
        op,
        Op::Set {
            id: changed,
            prop: Prop::Address(value),
        } if *changed == id && value == "https://notes.example.org/a"
    )));
    assert_eq!(
        device.prop(id, PropKey::Hosts),
        Some(&Prop::Hosts(vec![
            "example.com".into(),
            "docs.example.com".into()
        ])),
        "moving to another address does not rewrite the additional hosts"
    );
}

#[test]
fn a_video_plays_both_ways() {
    let playing = Signal::new(false);
    let mut device = Device::page(page("P").content(section().item(
        video(Source::Url("https://example.com/clip.mp4".into()), "A clip").playing(&playing),
    )));
    let id = device.find(Kind::Video, "A clip");
    assert_eq!(
        device.prop(id, PropKey::Source),
        Some(&Prop::Source(Source::Url(
            "https://example.com/clip.mp4".into()
        )))
    );
    assert_eq!(
        device.prop(id, PropKey::Playing),
        Some(&Prop::Playing(false))
    );

    assert_eq!(device.send(&Event::Played { id, playing: true }), []);
    assert!(playing.get());
    playing.set(false);
    assert_eq!(
        device.turn(),
        [Op::Set {
            id,
            prop: Prop::Playing(false),
        }]
    );
}

#[test]
fn a_map_reconciles_places_by_key_and_reports_a_choice() {
    #[derive(Clone, PartialEq)]
    struct Place {
        id: u32,
        name: String,
        at: Coordinate,
        symbol: Symbol,
    }

    let place = |id, name: &str, latitude, longitude, symbol| Place {
        id,
        name: name.into(),
        at: Coordinate::new(latitude, longitude).unwrap(),
        symbol,
    };
    let places = Signal::new(vec![
        place(1, "First", 45.0, 9.0, Symbol::Location),
        place(2, "Second", 46.0, 10.0, Symbol::Favorite),
        place(3, "Third", 47.0, 11.0, Symbol::Info),
    ]);
    let chosen = Rc::new(RefCell::new(Vec::new()));
    let on_select = {
        let chosen = Rc::clone(&chosen);
        move |place: &Place| chosen.borrow_mut().push(place.id)
    };
    let mut device = Device::page(
        page("P").content(
            section().item(
                map(
                    "Places",
                    &places,
                    |place| place.id,
                    |place| pin(place.at, place.name.clone()).symbol(place.symbol),
                )
                .on_select(on_select),
            ),
        ),
    );
    device.find(Kind::Map, "Places");
    let first = device.find(Kind::Pin, "First");
    assert_eq!(
        device.prop(first, PropKey::Coordinate),
        Some(&Prop::Coordinate(Coordinate::new(45.0, 9.0).unwrap()))
    );
    assert_eq!(
        device.prop(first, PropKey::Symbol),
        Some(&Prop::Symbol(Symbol::Location))
    );

    assert_eq!(device.send(&Event::Activated { id: first }), []);
    assert_eq!(chosen.borrow().as_slice(), [1]);

    places.update(|places| places[0].name = "Renamed".into());
    let ops = device.turn();
    assert!(
        matches!(&ops[..], [Op::Set { id, prop: Prop::Title(title) }] if *id == first && title == "Renamed"),
        "{ops:?}"
    );

    places.update(|places| {
        let moved = places.remove(0);
        places.push(moved);
    });
    let ops = device.turn();
    assert!(matches!(&ops[..], [Op::Place { .. }]), "{ops:?}");

    places.update(|places| drop(places.remove(0)));
    let ops = device.turn();
    assert!(matches!(&ops[..], [Op::Remove { .. }]), "{ops:?}");
    assert!(!device.has(Kind::Pin, "Second"));
    assert!(device.has(Kind::Pin, "Renamed"));
}

#[test]
fn a_link_preview_carries_its_address_and_what_stands_in_for_it() {
    let address = Signal::new("https://example.com".to_owned());
    let mut device =
        Device::page(page("P").content(
            section().item(link_preview(address.clone()).elsewhere(text("Open the link"))),
        ));
    let id = device.find(Kind::LinkPreview, "");
    assert_eq!(
        device.prop(id, PropKey::Address),
        Some(&Prop::Address("https://example.com".into()))
    );
    let elsewhere = device.find(Kind::Elsewhere, "");
    assert_eq!(
        device
            .screen
            .view(elsewhere)
            .map(|view| view.children().len()),
        Some(1)
    );

    address.set("https://example.org".into());
    let prop = Prop::Address("https://example.org".into());
    assert_eq!(device.turn(), [Op::Set { id, prop }]);
}

#[test]
fn views_can_fill_a_page() {
    let ink = Signal::new(Drawing::empty());
    let places = Signal::new(Vec::<String>::new());
    let pages = [
        (
            "Web",
            Kind::Web,
            "",
            page("Web").content(web("https://example.com")),
        ),
        (
            "Video",
            Kind::Video,
            "A clip",
            page("Video").content(video(
                Source::Url("https://example.com/clip.mp4".into()),
                "A clip",
            )),
        ),
        (
            "Map",
            Kind::Map,
            "Places",
            page("Map").content(map("Places", &places, String::clone, |_| {
                unreachable!("no places")
            })),
        ),
        (
            "Drawing",
            Kind::Drawing,
            "Sketch",
            page("Drawing").content(drawing("Sketch", &ink).nowhere_else()),
        ),
    ];
    for (title, kind, content_title, page) in pages {
        let device = Device::page(page);
        let content = device.find(kind, content_title);
        let page = device.find(Kind::Page, title);
        assert!(
            device
                .screen
                .view(page)
                .is_some_and(|view| view.children().contains(&content)),
            "{kind:?} is not directly under the page"
        );
    }
}

#[test]
fn a_field_and_a_canvas_share_the_revision_rule() {
    let name = Signal::new(String::new());
    let ink = Signal::new(Drawing::empty());
    let mut device = Device::page(
        page("P").content(
            section()
                .item(field("Name", &name))
                .item(drawing("Sketch", &ink).nowhere_else()),
        ),
    );

    let field = device.find(Kind::Field, "Name");
    assert_eq!(
        device.send(&Event::TextEdited {
            id: field,
            text: "Ada".into(),
            revision: 3,
        }),
        []
    );
    name.set("Grace".into());
    assert_eq!(
        device.turn(),
        [Op::Set {
            id: field,
            prop: Prop::Text {
                value: "Grace".into(),
                revision: 3,
            },
        }]
    );

    let canvas = device.find(Kind::Drawing, "Sketch");
    let stroke = Drawing::new(vec![1, 2]).unwrap();
    assert_eq!(
        device.send(&Event::Drawn {
            id: canvas,
            drawing: stroke.clone(),
            revision: 4,
        }),
        []
    );
    let next = Drawing::new(vec![3]).unwrap();
    ink.set(next.clone());
    assert_eq!(
        device.turn(),
        [Op::Set {
            id: canvas,
            prop: Prop::Drawing {
                value: next,
                revision: 4,
            },
        }]
    );
}

#[test]
fn a_drawing_goes_both_ways_with_its_revision() {
    let first = Drawing::new(vec![1, 2, 3]).unwrap();
    let ink = Signal::new(first.clone());
    let mut device =
        Device::page(page("P").content(section().item(drawing("Sketch", &ink).nowhere_else())));
    let id = device.find(Kind::Drawing, "Sketch");
    assert_eq!(
        device.prop(id, PropKey::Drawing),
        Some(&Prop::Drawing {
            value: first,
            revision: 0,
        })
    );

    let second = Drawing::new(vec![4, 5]).unwrap();
    let event = Event::Drawn {
        id,
        drawing: second.clone(),
        revision: 1,
    };
    assert_eq!(device.send(&event), []);
    assert_eq!(ink.get(), second);

    let third = Drawing::new(vec![6]).unwrap();
    ink.set(third.clone());
    assert_eq!(
        device.turn(),
        [Op::Set {
            id,
            prop: Prop::Drawing {
                value: third,
                revision: 1,
            },
        }]
    );
    assert!(Drawing::new(vec![0; Drawing::MAX_BYTES + 1]).is_none());
    assert_eq!(Coordinate::new(91.0, 0.0), None);
}
