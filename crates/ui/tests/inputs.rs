//! The input words: what each one says, what it hears, and what the other
//! system shows when only one has the component.

mod device;

use device::Device;
use ferrux::{
    Color, Date, Signal, Symbol, Time, action, calendar, color_picker, confirm, date_range, editor,
    filters, font_picker, menu, page, paste, range_slider, section, stepper, text, toggle_action,
    tokens,
};
use ferrux_protocol::{Event, Kind, Moment, Op, Prop, PropKey, Range, Span};

fn day(year: u16, month: u8, day: u8) -> Date {
    Date::new(year, month, day).expect("a real day")
}

#[test]
fn an_editor_keeps_the_revision_rule_of_a_field() {
    let body = Signal::new("First line\nsecond line".to_owned());
    let mut device = Device::page(page("P").content(section().item(editor("Body", &body))));
    let id = device.find(Kind::Editor, "Body");
    assert_eq!(
        device.prop(id, PropKey::Text),
        Some(&Prop::Text {
            value: "First line\nsecond line".into(),
            revision: 0,
        })
    );

    let typed = device
        .screen
        .type_text(id, "First line\nsecond line\nthird");
    assert_eq!(device.send(&typed), [], "an echo would move the cursor");
    assert_eq!(body.get(), "First line\nsecond line\nthird");

    body.set("From the core".into());
    let prop = Prop::Text {
        value: "From the core".into(),
        revision: 1,
    };
    assert_eq!(device.turn(), [Op::Set { id, prop }]);

    // A write made before the renderer's next keystroke is dropped.
    let typed = device.screen.type_text(id, "Typed on");
    body.set("Late".into());
    device.turn();
    assert_eq!(device.screen.view(id).unwrap().text(), "Typed on");
    device.send(&typed);
    assert_eq!(body.get(), "Typed on");
}

#[test]
fn a_page_search_follows_its_query_and_cancelling_empties_it() {
    let query = Signal::new(String::new());
    let mut device = Device::page(page("Find").search(&query));
    let id = device.find(Kind::Search, "");
    assert_eq!(
        device.send(&Event::TextEdited {
            id,
            text: "notes".into(),
            revision: 1,
        }),
        []
    );
    assert_eq!(query.get(), "notes");

    query.set("drafts".into());
    let prop = Prop::Text {
        value: "drafts".into(),
        revision: 1,
    };
    assert_eq!(device.turn(), [Op::Set { id, prop }]);

    assert_eq!(
        device.send(&Event::TextEdited {
            id,
            text: String::new(),
            revision: 2,
        }),
        []
    );
    assert_eq!(query.get(), "", "cancelling empties the query");
}

#[test]
fn a_stepper_changes_an_integer_by_its_step_within_its_range() {
    let count = Signal::new(2);
    let mut device = Device::page(
        page("P").content(section().item(stepper("Count", 0..=10, &count).step(2).nowhere_else())),
    );
    let id = device.find(Kind::Stepper, "Count");
    assert_eq!(
        device.prop(id, PropKey::Range),
        Some(&Prop::Range(
            Range::new(0.0, 10.0, Some(2.0)).expect("a valid range")
        ))
    );
    assert_eq!(device.prop(id, PropKey::Amount), Some(&Prop::Amount(2.0)));

    assert_eq!(device.send(&Event::Slid { id, amount: 6.0 }), []);
    assert_eq!(count.get(), 6);
    for bad in [12.0, 5.0, 4.5] {
        assert_eq!(device.send(&Event::Slid { id, amount: bad }), []);
        assert_eq!(count.get(), 6, "{bad} is not a step in the range");
    }

    count.set(100);
    let prop = Prop::Amount(10.0);
    assert_eq!(device.turn(), [Op::Set { id, prop }]);
}

#[test]
fn a_range_slider_moves_a_span_and_ignores_what_is_outside_its_bounds() {
    let span = Signal::new((0.25, 0.75));
    let mut device = Device::page(page("P").content(
        section().item(range_slider("Price", 0.0..=1.0, &span).elsewhere(text("Not on iOS"))),
    ));
    let id = device.find(Kind::RangeSlider, "Price");
    assert_eq!(
        device.prop(id, PropKey::Span),
        Some(&Prop::Span(Span::new(0.25, 0.75).expect("a valid span")))
    );
    assert!(device.has(Kind::Text, "Not on iOS"));

    assert_eq!(
        device.send(&Event::Spanned {
            id,
            span: Span::new(0.2, 0.8).expect("a valid span"),
        }),
        []
    );
    assert_eq!(span.get(), (0.2, 0.8));
    for (from, to) in [(0.0, 1.5), (-0.1, 0.5)] {
        let event = Event::Spanned {
            id,
            span: Span::new(from, to).expect("an ordered span"),
        };
        assert_eq!(device.send(&event), []);
        assert_eq!(span.get(), (0.2, 0.8), "{from}..{to} is not a span");
    }

    span.set((1.5, -0.5));
    let prop = Prop::Span(Span::new(0.0, 1.0).expect("a valid span"));
    assert_eq!(device.turn(), [Op::Set { id, prop }]);
}

#[test]
fn a_date_range_moves_a_period_and_keeps_the_order() {
    let period = Signal::new((day(2026, 12, 1), day(2026, 12, 10)));
    let mut device =
        Device::page(page("P").content(section().item(date_range("Trip", &period).nowhere_else())));
    let id = device.find(Kind::DateRange, "Trip");
    assert_eq!(
        device.prop(id, PropKey::Period),
        Some(&Prop::Period {
            from: day(2026, 12, 1),
            to: day(2026, 12, 10),
        })
    );

    let (from, to) = (day(2026, 12, 2), day(2026, 12, 9));
    assert_eq!(device.send(&Event::PeriodPicked { id, from, to }), []);
    assert_eq!(period.get(), (from, to));
    assert_eq!(
        device.send(&Event::PeriodPicked {
            id,
            from: to,
            to: from,
        }),
        []
    );
    assert_eq!(period.get(), (from, to), "the last day cannot come first");

    period.set((day(2026, 12, 20), day(2026, 12, 5)));
    let prop = Prop::Period {
        from: day(2026, 12, 5),
        to: day(2026, 12, 20),
    };
    assert_eq!(device.turn(), [Op::Set { id, prop }]);
}

#[test]
fn a_calendar_chooses_a_gregorian_day_and_marks_days_once() {
    let chosen = Signal::new(day(2026, 12, 22));
    let mut device = Device::page(
        page("P").content(
            section().item(
                calendar(&chosen)
                    .marked([day(2026, 12, 25), day(2026, 12, 1), day(2026, 12, 25)])
                    .nowhere_else(),
            ),
        ),
    );
    let id = device.find(Kind::Calendar, "");
    assert_eq!(
        device.prop(id, PropKey::Moment),
        Some(&Prop::Moment(Moment::Date(day(2026, 12, 22))))
    );
    assert_eq!(
        device.prop(id, PropKey::Marked),
        Some(&Prop::Marked(vec![day(2026, 12, 1), day(2026, 12, 25)]))
    );

    let picked = day(2026, 12, 24);
    assert_eq!(
        device.send(&Event::Picked {
            id,
            moment: Moment::Date(picked),
        }),
        []
    );
    assert_eq!(chosen.get(), picked);
    assert_eq!(
        device.send(&Event::Picked {
            id,
            moment: Moment::Time(Time::new(12, 0).unwrap()),
        }),
        []
    );
    assert_eq!(chosen.get(), picked, "a calendar has no time");

    chosen.set(day(2027, 1, 1));
    let prop = Prop::Moment(Moment::Date(day(2027, 1, 1)));
    assert_eq!(device.turn(), [Op::Set { id, prop }]);
}

#[test]
fn colour_and_font_pickers_follow_their_signals() {
    let ink = Signal::new(Color {
        red: 10,
        green: 20,
        blue: 30,
    });
    let family = Signal::new("Avenir Next".to_owned());
    let mut device = Device::page(
        page("P").content(
            section()
                .item(color_picker("Ink", &ink).nowhere_else())
                .item(font_picker("Type", &family).nowhere_else()),
        ),
    );
    let color = device.find(Kind::ColorPicker, "Ink");
    let font = device.find(Kind::FontPicker, "Type");
    let teal = Color {
        red: 0,
        green: 128,
        blue: 255,
    };
    assert_eq!(
        device.send(&Event::ColorPicked {
            id: color,
            color: teal
        }),
        []
    );
    assert_eq!(ink.get(), teal);
    assert_eq!(
        device.send(&Event::FontPicked {
            id: font,
            family: "Georgia".into(),
        }),
        []
    );
    assert_eq!(family.get(), "Georgia");

    ink.set(Color {
        red: 255,
        green: 255,
        blue: 255,
    });
    family.set("Avenir Next".into());
    assert_eq!(
        device.turn(),
        [
            Op::Set {
                id: color,
                prop: Prop::Color(Color {
                    red: 255,
                    green: 255,
                    blue: 255,
                }),
            },
            Op::Set {
                id: font,
                prop: Prop::Font("Avenir Next".into()),
            },
        ]
    );
}

#[test]
fn filters_choose_any_number_of_typed_values() {
    let chosen = Signal::new(vec![1_u8]);
    let options = [(1_u8, "One"), (2, "Two"), (3, "Three")];
    let mut device =
        Device::page(page("P").content(section().item(filters("Tags", options, &chosen))));
    let id = device.find(Kind::Filters, "Tags");
    assert_eq!(
        device.prop(id, PropKey::Options),
        Some(&Prop::Options(vec![
            "One".into(),
            "Two".into(),
            "Three".into(),
        ]))
    );
    assert_eq!(
        device.prop(id, PropKey::Chosen),
        Some(&Prop::Chosen(vec![0]))
    );

    assert_eq!(
        device.send(&Event::Chosen {
            id,
            indexes: vec![1, 2],
        }),
        []
    );
    assert_eq!(chosen.get(), vec![2, 3]);
    assert_eq!(
        device.send(&Event::Chosen {
            id,
            indexes: vec![0, 9],
        }),
        []
    );
    assert_eq!(chosen.get(), vec![2, 3], "an unknown index is ignored");

    chosen.set(vec![3, 1]);
    let prop = Prop::Chosen(vec![0, 2]);
    assert_eq!(device.turn(), [Op::Set { id, prop }]);
}

#[test]
fn tokens_are_added_and_taken_away() {
    let texts = Signal::new(vec!["draft".to_owned()]);
    let mut device = Device::page(page("P").content(section().item(tokens("Keywords", &texts))));
    let id = device.find(Kind::Tokens, "Keywords");
    assert_eq!(
        device.prop(id, PropKey::Tokens),
        Some(&Prop::Tokens(vec!["draft".into()]))
    );

    let more = vec!["draft".to_owned(), "notes".to_owned()];
    assert_eq!(
        device.send(&Event::TokensEdited {
            id,
            tokens: more.clone(),
        }),
        []
    );
    assert_eq!(texts.get(), more);

    texts.set(Vec::new());
    let prop = Prop::Tokens(Vec::new());
    assert_eq!(device.turn(), [Op::Set { id, prop }]);
}

#[test]
fn a_toggle_action_stays_on_or_off_everywhere_an_action_does() {
    let favourite = Signal::new(false);
    let pinned = Signal::new(true);
    let locked = Signal::new(false);
    let mut device = Device::page(
        page("Note")
            .action(toggle_action("Favourite", &favourite).symbol(Symbol::Favorite))
            .action(menu("More").action(toggle_action("Pin", &pinned)))
            .content(
                section()
                    .item(toggle_action("Lock", &locked).enabled(false))
                    .item(text("Body")),
            ),
    );
    let favourite_id = device.find(Kind::Action, "Favourite");
    let pin_id = device.find(Kind::Action, "Pin");
    let lock_id = device.find(Kind::Action, "Lock");
    assert_eq!(
        device.prop(favourite_id, PropKey::Symbol),
        Some(&Prop::Symbol(Symbol::Favorite))
    );
    assert_eq!(
        device.prop(favourite_id, PropKey::On),
        Some(&Prop::On(false))
    );
    assert_eq!(device.prop(pin_id, PropKey::On), Some(&Prop::On(true)));

    assert_eq!(
        device.send(&Event::Toggled {
            id: favourite_id,
            on: true,
        }),
        []
    );
    assert!(favourite.get());
    assert_eq!(
        device.send(&Event::Toggled {
            id: pin_id,
            on: false
        }),
        []
    );
    assert!(!pinned.get());
    assert_eq!(
        device.send(&Event::Toggled {
            id: lock_id,
            on: true
        }),
        []
    );
    assert!(!locked.get(), "a disabled action answers nothing");

    favourite.set(false);
    let prop = Prop::On(false);
    assert_eq!(
        device.turn(),
        [Op::Set {
            id: favourite_id,
            prop,
        }]
    );
}

#[test]
fn a_toggle_action_keeps_its_question() {
    let pinned = Signal::new(false);
    let mut device = Device::page(
        page("P").action(toggle_action("Pin", &pinned).confirm(confirm("Pin this note?"))),
    );
    let id = device.find(Kind::Action, "Pin");
    device.find(Kind::Confirm, "Pin this note?");
    assert_eq!(device.send(&Event::Toggled { id, on: true }), []);
    assert!(pinned.get());
}

#[test]
fn an_action_runs_and_a_toggle_action_toggles_each_its_own_way() {
    let ran = Signal::new(false);
    let toggled = Signal::new(false);
    let run = {
        let ran = ran.clone();
        move || ran.set(true)
    };
    let mut device = Device::page(
        page("P").action(
            menu("More")
                .action(action("Run", run))
                .action(toggle_action("Toggle", &toggled)),
        ),
    );
    let run_id = device.find(Kind::Action, "Run");
    let toggle_id = device.find(Kind::Action, "Toggle");
    assert_eq!(
        device.send(&Event::Toggled {
            id: run_id,
            on: true,
        }),
        []
    );
    assert!(!ran.get(), "a run action does not toggle");
    assert_eq!(device.send(&Event::Activated { id: toggle_id }), []);
    assert!(!toggled.get(), "a toggle action does not run");
    assert_eq!(device.send(&Event::Activated { id: run_id }), []);
    assert!(ran.get());
    assert_eq!(
        device.send(&Event::Toggled {
            id: toggle_id,
            on: true,
        }),
        []
    );
    assert!(toggled.get());
}

#[test]
fn paste_hands_over_what_the_user_pasted() {
    let pasted = Signal::new(String::new());
    let run = {
        let pasted = pasted.clone();
        move |copied| pasted.set(copied)
    };
    let mut device =
        Device::page(page("P").content(section().item(paste(run).elsewhere(text("Paste on iOS")))));
    let id = device.find(Kind::Paste, "");
    assert!(device.has(Kind::Text, "Paste on iOS"));

    assert_eq!(
        device.send(&Event::Pasted {
            id,
            text: "copied words".into(),
        }),
        []
    );
    assert_eq!(pasted.get(), "copied words");
    assert_eq!(device.send(&Event::Activated { id }), []);
    assert_eq!(pasted.get(), "copied words");
}

#[test]
fn a_calendar_marks_days_from_state_sorted_and_once() {
    let chosen = Signal::new(day(2026, 12, 22));
    let marked = Signal::new(vec![day(2026, 12, 25), day(2026, 12, 1), day(2026, 12, 25)]);
    let mut device = Device::page(
        page("P").content(section().item(calendar(&chosen).marked(marked.clone()).nowhere_else())),
    );
    let id = device.find(Kind::Calendar, "");
    assert_eq!(
        device.prop(id, PropKey::Marked),
        Some(&Prop::Marked(vec![day(2026, 12, 1), day(2026, 12, 25)]))
    );

    marked.set(vec![day(2027, 1, 2), day(2026, 12, 31), day(2027, 1, 2)]);
    let prop = Prop::Marked(vec![day(2026, 12, 31), day(2027, 1, 2)]);
    assert_eq!(device.turn(), [Op::Set { id, prop }]);
}

#[test]
fn a_stepper_refuses_what_is_not_a_whole_number_inside_its_range() {
    let count = Signal::new(0);
    let mut device = Device::page(
        page("P").content(section().item(stepper("Count", 0..=i32::MAX, &count).nowhere_else())),
    );
    let id = device.find(Kind::Stepper, "Count");
    // What is not a number never gets here: the protocol refuses it.
    for bad in [0.5, -1.0, 1e20, 2_147_483_648.0] {
        assert_eq!(device.send(&Event::Slid { id, amount: bad }), []);
        assert_eq!(count.get(), 0, "{bad} is not a whole number in the range");
    }
    assert_eq!(
        device.send(&Event::Slid {
            id,
            amount: f64::from(i32::MAX),
        }),
        []
    );
    assert_eq!(count.get(), i32::MAX);
}

#[test]
fn a_word_one_system_lacks_keeps_its_elsewhere_child() {
    let period = Signal::new((day(2026, 1, 1), day(2026, 1, 2)));
    let device =
        Device::page(page("P").content(
            section().item(date_range("Trip", &period).elsewhere(text("Only on Android"))),
        ));
    let wrapper = device.find(Kind::DateRange, "Trip");
    let elsewhere = device.find(Kind::Elsewhere, "");
    assert_eq!(
        device.screen.view(wrapper).unwrap().children().last(),
        Some(&elsewhere)
    );
    let child = device.screen.view(elsewhere).unwrap().children();
    assert_eq!(child.len(), 1);
    assert_eq!(device.screen.view(child[0]).unwrap().kind(), Kind::Text);

    let empty =
        Device::page(page("P").content(section().item(date_range("Trip", &period).nowhere_else())));
    let elsewhere = empty.find(Kind::Elsewhere, "");
    assert!(empty.screen.view(elsewhere).unwrap().children().is_empty());
}
