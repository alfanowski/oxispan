//! Each component on its own: what it says, what it hears, and that it never
//! repeats to the renderer what the renderer just said.

mod device;

use device::Device;
use oxispan::{
    Date, Moment, Signal, Source, Symbol, Time, action, choice, confirm, date_picker, image, menu,
    page, section, slider, stack, tabs, text, time_picker,
};
use oxispan_protocol::{Event, Kind, Op, Prop, PropKey};

#[test]
fn a_choice_follows_its_signal_both_ways() {
    let size = Signal::new(None);
    let options = [(Some(1), "Small"), (Some(2), "Large")];
    let mut device =
        Device::page(page("P").content(section().item(choice("Size", options, &size))));
    let id = device.find(Kind::Choice, "Size");
    assert_eq!(device.prop(id, PropKey::Selected), None);

    assert_eq!(device.send(&Event::Selected { id, index: 1 }), []);
    assert_eq!(size.get(), Some(2));

    size.set(Some(1));
    let selected = Prop::Selected(0);
    assert_eq!(device.turn(), [Op::Set { id, prop: selected }]);

    size.set(None);
    let key = PropKey::Selected;
    assert_eq!(device.turn(), [Op::Clear { id, key }]);

    device.send(&Event::Selected { id, index: 9 });
    assert_eq!(size.get(), None, "there is no tenth option");
}

#[test]
fn pickers_hear_only_what_they_ask_for() {
    let day = Signal::new(Date::new(2026, 1, 31).unwrap());
    let hour = Signal::new(Time::new(9, 30).unwrap());
    let mut device = Device::page(
        page("P").content(
            section()
                .item(date_picker("Day", &day))
                .item(time_picker("Hour", &hour)),
        ),
    );
    let noon = Moment::Time(Time::new(12, 0).unwrap());
    for title in ["Day", "Hour"] {
        let id = device.find(Kind::DatePicker, title);
        assert_eq!(device.send(&Event::Picked { id, moment: noon }), []);
    }
    assert_eq!(day.get(), Date::new(2026, 1, 31).unwrap());
    assert_eq!(hour.get(), Time::new(12, 0).unwrap());
}

#[test]
fn a_slider_ignores_a_slid_amount_outside_its_range() {
    let volume = Signal::new(0.5);
    let mut device =
        Device::page(page("P").content(section().item(slider("Volume", 0.0..=1.0, &volume))));
    let id = device.find(Kind::Slider, "Volume");
    for bad in [-0.5, 1.5, 50.0] {
        assert_eq!(device.send(&Event::Slid { id, amount: bad }), []);
        assert!(
            (volume.get() - 0.5).abs() < f64::EPSILON,
            "{bad} is not on the slider"
        );
    }
}

#[test]
fn a_slider_stays_within_its_range() {
    let volume = Signal::new(0.5);
    let mut device =
        Device::page(page("P").content(section().item(slider("Volume", 0.0..=1.0, &volume))));
    let id = device.find(Kind::Slider, "Volume");
    assert_eq!(device.send(&Event::Slid { id, amount: 0.25 }), []);
    assert!((volume.get() - 0.25).abs() < f64::EPSILON);

    volume.set(7.0);
    let prop = Prop::Amount(1.0);
    assert_eq!(device.turn(), [Op::Set { id, prop }]);
}

#[test]
fn an_action_carries_its_question() {
    let done = Signal::new(false);
    let delete = {
        let done = done.clone();
        move || done.set(true)
    };
    let mut device = Device::page(page("P").action(menu("More").symbol(Symbol::More).action(
        action("Delete", delete).confirm(confirm("Delete it?").detail("It cannot come back.")),
    )));
    device.find(Kind::Menu, "More");
    device.find(Kind::Confirm, "Delete it?");
    let id = device.find(Kind::Action, "Delete");
    device.send(&Event::Activated { id });
    assert!(done.get());
}

#[test]
fn text_and_images_say_what_they_show() {
    let words = Signal::new("Before".to_owned());
    let mut device = Device::page(
        page("P").content(
            section()
                .item(text({
                    let words = words.clone();
                    move || words.get()
                }))
                .item(image(Source::Asset("cover".into()), "A red door")),
        ),
    );
    let id = device.find(Kind::Text, "Before");
    device.find(Kind::Image, "A red door");
    words.set("After".into());
    let prop = Prop::Title("After".into());
    assert_eq!(device.turn(), [Op::Set { id, prop }]);
}

#[test]
fn a_sheet_lives_as_long_as_its_subject() {
    let editing = Signal::new(None::<u32>);
    let mut device =
        Device::page(page("P").sheet(&editing, |number| page(format!("Edit {number}"))));
    let before = device.screen.len();

    editing.set(Some(1));
    device.turn();
    device.find(Kind::Page, "Edit 1");

    editing.set(Some(2));
    device.turn();
    assert!(!device.has(Kind::Page, "Edit 1"));

    let id = device.find(Kind::Sheet, "");
    device.send(&Event::Left { id });
    assert_eq!(editing.get(), None);
    assert_eq!(device.screen.len(), before);
}

#[test]
fn tabs_open_from_either_side() {
    let open = Signal::new(0);
    let empty = Signal::new(Vec::<()>::new());
    let place = |title: &str| {
        stack(page(title), &empty, |()| -> oxispan::Page<oxispan::Blank> {
            unreachable!("nothing is pushed")
        })
    };
    let mut device = Device::launch(|| {
        tabs(&open).tab("Home", Symbol::Home, place("Welcome")).tab(
            "Search",
            Symbol::Search,
            place("Find"),
        )
    });
    device.find(Kind::Stack, "Search");
    let id = device.find(Kind::Tabs, "");

    assert_eq!(device.send(&Event::Selected { id, index: 1 }), []);
    assert_eq!(open.get(), 1);
    assert_eq!(device.send(&Event::Selected { id, index: 9 }), []);
    assert_eq!(open.get(), 1, "there is no tenth tab");
    open.set(0);
    let prop = Prop::Selected(0);
    assert_eq!(device.turn(), [Op::Set { id, prop }]);
}
