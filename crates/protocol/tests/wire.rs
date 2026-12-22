//! The wire format: everything survives the trip, nothing else gets in.

use ferrux_protocol::{
    Batch, Color, Coordinate, Date, DecodeError, Drawing, Event, Kind, Moment, NodeId, Op, Prop,
    PropKey, Purpose, Role, Source, Symbol, Time, WIRE_VERSION,
};

fn moments() -> [Moment; 2] {
    [
        Moment::Date(Date::new(2028, 2, 29).unwrap()),
        Moment::Time(Time::new(23, 59).unwrap()),
    ]
}

fn days() -> [Date; 2] {
    [(2026, 12, 31), (2027, 1, 1)].map(|(year, month, day)| Date::new(year, month, day).unwrap())
}

const TEAL: Color = Color {
    red: 0,
    green: 128,
    blue: 255,
};

fn every_prop() -> Vec<Prop> {
    let mut props = vec![
        Prop::Title("Perché no? 🦀".into()),
        Prop::Detail(String::new()),
        Prop::Enabled(false),
        Prop::Opens(true),
        Prop::On(true),
        Prop::Options(vec!["One".into(), "Two".into()]),
        Prop::Selected(200),
        Prop::Range {
            min: -1.5,
            max: 1e9,
            step: Some(0.25),
        },
        Prop::Range {
            min: 0.0,
            max: 1.0,
            step: None,
        },
        Prop::Amount(0.1),
        Prop::Source(Source::Asset("cover".into())),
        Prop::Source(Source::Url("https://example.com/a.png".into())),
        Prop::Text {
            value: "typed".into(),
            revision: u64::MAX,
        },
        Prop::Badge(u32::MAX),
        Prop::Refreshing(true),
        Prop::Tip("Hold to see more".into()),
        Prop::Span {
            from: -0.5,
            to: 0.5,
        },
        Prop::Period {
            from: days()[0],
            to: days()[1],
        },
        Prop::Marked(days().into()),
        Prop::Marked(Vec::new()),
        Prop::Color(TEAL),
        Prop::Font("Avenir Next".into()),
        Prop::Chosen(vec![0, 300]),
        Prop::Address("https://example.com/notes".into()),
        Prop::Hosts(vec!["example.com".into(), "docs.example.com".into()]),
        Prop::Persistent(true),
        Prop::Playing(false),
        Prop::Coordinate(Coordinate::new(45.0703, 7.6869).unwrap()),
        Prop::Drawing {
            value: Drawing::new(vec![0, 1, 2, 3]).unwrap(),
            revision: 7,
        },
    ];
    props.extend(moments().map(Prop::Moment));
    props.extend(Symbol::ALL.iter().copied().map(Prop::Symbol));
    props.extend(Role::ALL.iter().copied().map(Prop::Role));
    props.extend(Purpose::ALL.iter().copied().map(Prop::Purpose));
    props
}

fn every_op() -> Batch {
    let id = NodeId(300);
    let mut ops: Vec<Op> = Kind::ALL
        .iter()
        .map(|&kind| Op::Create { id, kind })
        .collect();
    for prop in every_prop() {
        ops.push(Op::Clear {
            id,
            key: prop.key(),
        });
        ops.push(Op::Set { id, prop });
    }
    ops.push(Op::Place {
        parent: NodeId::ROOT,
        child: id,
        after: None,
    });
    ops.push(Op::Place {
        parent: id,
        child: NodeId(u32::MAX),
        after: Some(NodeId(1)),
    });
    ops.push(Op::Remove { id });
    Batch {
        sequence: 1 << 40,
        ops,
    }
}

fn every_event() -> Vec<Event> {
    let id = NodeId(7);
    let mut events = vec![
        Event::Selected { id, index: 300 },
        Event::Slid { id, amount: -0.5 },
        Event::Activated { id },
        Event::TextEdited {
            id,
            text: "è".into(),
            revision: 129,
        },
        Event::Toggled { id, on: true },
        Event::Left { id },
        Event::Refreshed { id },
        Event::Spanned {
            id,
            from: 0.25,
            to: 0.5,
        },
        Event::PeriodPicked {
            id,
            from: days()[0],
            to: days()[1],
        },
        Event::Chosen {
            id,
            indexes: vec![0, 300],
        },
        Event::TokensEdited {
            id,
            tokens: vec!["draft".into(), "è".into()],
        },
        Event::ColorPicked { id, color: TEAL },
        Event::FontPicked {
            id,
            family: "Georgia".into(),
        },
        Event::Pasted {
            id,
            text: "copied".into(),
        },
        Event::Navigated {
            id,
            address: "https://example.com/next".into(),
        },
        Event::Played { id, playing: true },
        Event::Drawn {
            id,
            drawing: Drawing::new(vec![4, 5, 6]).unwrap(),
            revision: 9,
        },
    ];
    events.extend(moments().map(|moment| Event::Picked { id, moment }));
    events
}

#[test]
fn every_message_survives_the_trip() {
    let batch = every_op();
    assert_eq!(Batch::decode(&batch.encode()), Ok(batch));
    for event in every_event() {
        assert_eq!(Event::decode(&event.encode()), Ok(event));
    }
}

#[test]
fn a_message_cut_anywhere_is_refused() {
    let batch = every_op().encode();
    for end in 0..batch.len() {
        assert_eq!(Batch::decode(&batch[..end]), Err(DecodeError::Truncated));
    }
    for event in every_event() {
        let bytes = event.encode();
        for end in 0..bytes.len() {
            assert_eq!(Event::decode(&bytes[..end]), Err(DecodeError::Truncated));
        }
    }
}

#[test]
fn a_corrupted_message_never_panics() {
    let clean = every_op().encode();
    for position in 0..clean.len() {
        for value in 0..=u8::MAX {
            let mut bytes = clean.clone();
            bytes[position] = value;
            let _ = Batch::decode(&bytes);
        }
    }
}

#[test]
fn foreign_bytes_are_named() {
    assert_eq!(Batch::decode(&[9]), Err(DecodeError::Version(9)));
    assert_eq!(
        Event::decode(&[WIRE_VERSION, 3, 7, 0]),
        Err(DecodeError::TrailingBytes(1))
    );
    assert_eq!(
        Event::decode(&[WIRE_VERSION, 200]),
        Err(DecodeError::UnknownTag {
            what: "event",
            tag: 200
        })
    );
    // An id of 2^35 does not fit in 32 bits.
    assert_eq!(
        Event::decode(&[WIRE_VERSION, 0, 0x80, 0x80, 0x80, 0x80, 0x80, 0x01]),
        Err(DecodeError::Overflow)
    );
    assert_eq!(
        Event::decode(&[WIRE_VERSION, 1, 7, 1, 0xff, 1]),
        Err(DecodeError::Text)
    );
}

#[test]
fn what_does_not_exist_is_refused() {
    assert_eq!(Date::new(2027, 2, 29), None);
    assert_eq!(Date::new(2100, 2, 29), None);
    assert_eq!(Date::new(2026, 13, 1), None);
    assert_eq!(Time::new(24, 0), None);
    assert_eq!(
        Event::decode(&[WIRE_VERSION, 5, 7, 1, 24, 0]),
        Err(DecodeError::Moment)
    );
    assert_eq!(
        Event::decode(&[WIRE_VERSION, 9, 7, 1, 2, 30, 1, 3, 1]),
        Err(DecodeError::Moment)
    );
    let mut nan = vec![WIRE_VERSION, 6, 7];
    nan.extend_from_slice(&f64::NAN.to_le_bytes());
    assert_eq!(Event::decode(&nan), Err(DecodeError::Number));
    assert_eq!(Coordinate::new(91.0, 0.0), None);
    assert_eq!(Coordinate::new(0.0, -181.0), None);
    assert_eq!(Coordinate::new(f64::NAN, 0.0), None);
    assert_eq!(Drawing::new(vec![0; Drawing::MAX_BYTES + 1]), None);
    let mut bad = vec![WIRE_VERSION, 1, 1, 1, 1, 74];
    bad.extend_from_slice(&0_f64.to_le_bytes());
    bad.extend_from_slice(&91_f64.to_le_bytes());
    assert_eq!(Batch::decode(&bad), Err(DecodeError::Coordinate));
    // A drawing length of 1,048,577, one past the limit.
    let huge = vec![WIRE_VERSION, 1, 1, 1, 1, 75, 0x81, 0x80, 0x40];
    assert!(matches!(
        Batch::decode(&huge),
        Err(DecodeError::TooLarge { .. })
    ));
}

#[test]
fn property_tags_are_consistent() {
    for prop in every_prop() {
        assert_eq!(PropKey::from_tag(prop.key().tag()), Some(prop.key()));
    }
}

#[test]
fn messages_cross_threads() {
    fn crosses<T: Send + Sync + 'static>() {}
    crosses::<Batch>();
    crosses::<Event>();
}
