//! The wire format: everything survives the trip, nothing else gets in.

use ferrux_protocol::{
    Answer, Batch, Color, Contact, Coordinate, Credential, Date, DateTime, DecodeError, Event,
    File, Kind, Moment, NodeId, Op, Place, Prop, PropKey, Purpose, Refusal, Request, Role, Source,
    Symbol, Time, Value, WIRE_VERSION,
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

/// One of each value, a list inside a list included.
fn values() -> Vec<Value> {
    vec![
        Value::Flag(true),
        Value::Number(-0.5),
        Value::Text("è".into()),
        Value::Numbers(vec![1.0, 1e300]),
        Value::List(vec![Value::List(Vec::new()), Value::Flag(false)]),
    ]
}

fn file(name: &str) -> File {
    File {
        path: format!("/tmp/ferrux/{name}"),
        content_type: "public.jpeg".into(),
        name: name.into(),
    }
}

fn place() -> Place {
    Place {
        name: "The harbour".into(),
        coordinate: Coordinate::new(45.4642, 9.19).expect("a point on the earth"),
    }
}

fn contact() -> Contact {
    Contact {
        identifier: "contact-1".into(),
        name: "Ada Lovelace".into(),
        phone_numbers: vec!["+1 555 0100".into()],
        addresses: vec!["1 Main Street".into()],
    }
}

fn credential() -> Credential {
    Credential {
        identifier: "user-1".into(),
        name: Some("Ada".into()),
        email: None,
        token: Some("token".into()),
        code: Some("code".into()),
    }
}

fn at(day: u8, hour: u8) -> DateTime {
    DateTime::new(
        Date::new(2026, 12, day).expect("a day"),
        Time::new(hour, 0).expect("a time"),
    )
}

fn every_request() -> Vec<Request> {
    vec![
        Request::Share {
            text: Some("Look at this".into()),
            address: Some("https://example.com".into()),
            files: vec![file("note.txt")],
        },
        Request::Share {
            text: None,
            address: None,
            files: Vec::new(),
        },
        Request::Browse {
            address: "https://example.com".into(),
        },
        Request::PickMedia { limit: 5 },
        Request::TakePhoto,
        Request::PickFile { multiple: true },
        Request::PickFile { multiple: false },
        Request::Scan,
        Request::ComposeMail {
            to: vec!["ada@example.com".into()],
            subject: Some("Hello".into()),
            body: Some("Body".into()),
        },
        Request::ComposeMessage {
            to: vec!["+15550100".into()],
            body: Some("Body".into()),
        },
        Request::PickContact,
        Request::ShowContact { contact: contact() },
        Request::AddEvent {
            title: "Dinner".into(),
            start: at(24, 19),
            end: at(24, 21),
            notes: Some("Bring bread".into()),
        },
        Request::Preview {
            files: vec![file("a.png"), file("b.png")],
        },
        Request::SignIn {
            nonce: "challenge".into(),
        },
        Request::AddPass {
            file: file("pass.pkpass"),
        },
        Request::Define {
            term: "serendipity".into(),
        },
        Request::CurrentLocation,
        Request::EditVideo {
            file: file("clip.mov"),
        },
        Request::ShowPlace { place: place() },
        Request::LookAround { place: place() },
    ]
}

fn every_answer() -> Vec<Answer> {
    vec![
        Answer::Nothing,
        Answer::Files(vec![file("a.png"), file("b.png")]),
        Answer::Files(Vec::new()),
        Answer::File(file("only.png")),
        Answer::Contact(contact()),
        Answer::Place(place()),
        Answer::Credential(credential()),
        Answer::Credential(Credential {
            identifier: "user-2".into(),
            name: None,
            email: Some("a@b.c".into()),
            token: None,
            code: None,
        }),
        Answer::Cancelled,
        Answer::Refused(Refusal::Denied),
        Answer::Refused(Refusal::Unavailable),
        Answer::Refused(Refusal::Failed),
    ]
}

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
        Prop::Component("SeatingPlan".into()),
        Prop::Data(Value::List(values())),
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
        Prop::Tokens(vec!["draft".into(), "è".into()]),
        Prop::Address("https://example.com/notes".into()),
        Prop::Hosts(vec!["example.com".into(), "docs.example.com".into()]),
        Prop::Persistent(true),
        Prop::Playing(false),
        Prop::Coordinate(Coordinate::new(45.0703, 7.6869).unwrap()),
        Prop::Drawing {
            value: vec![0, 1, 2, 3],
            revision: 7,
        },
    ];
    props.extend(moments().map(Prop::Moment));
    props.extend(Symbol::ALL.iter().copied().map(Prop::Symbol));
    props.extend(Role::ALL.iter().copied().map(Prop::Role));
    props.extend(Purpose::ALL.iter().copied().map(Prop::Purpose));
    props.extend(every_request().into_iter().map(Prop::Request));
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
            drawing: vec![4, 5, 6],
            revision: 9,
        },
        Event::Reported {
            id,
            event: 3,
            values: values(),
        },
    ];
    events.extend(moments().map(|moment| Event::Picked { id, moment }));
    events.extend(
        every_answer()
            .into_iter()
            .map(|answer| Event::Answered { id, answer }),
    );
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
    // One op at a time: every byte takes every value, and each try reads the whole message.
    for op in every_op().ops {
        let clean = Batch {
            sequence: 1,
            ops: vec![op],
        }
        .encode();
        for position in 0..clean.len() {
            let mut bytes = clean.clone();
            for value in 0..=u8::MAX {
                bytes[position] = value;
                let _ = Batch::decode(&bytes);
            }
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
    let mut bad = vec![WIRE_VERSION, 1, 1, 1, 1, 74];
    bad.extend_from_slice(&91_f64.to_le_bytes());
    bad.extend_from_slice(&0_f64.to_le_bytes());
    assert_eq!(Batch::decode(&bad), Err(DecodeError::Coordinate));
    // A drawing length larger than the bytes that are left is cut short.
    let huge = vec![WIRE_VERSION, 1, 1, 1, 1, 75, 0x81, 0x80, 0x40];
    assert_eq!(Batch::decode(&huge), Err(DecodeError::Truncated));
}

#[test]
fn a_value_is_refused_after_sixteen_lists() {
    fn reported_lists(depth: usize, leaf: Option<bool>) -> Vec<u8> {
        let mut bytes = vec![WIRE_VERSION, 60, 7, 0, 1];
        let lists = if leaf.is_some() { depth } else { depth - 1 };
        for _ in 0..lists {
            bytes.extend([4, 1]);
        }
        match leaf {
            Some(flag) => bytes.extend([0, u8::from(flag)]),
            None => bytes.extend([4, 0]),
        }
        bytes
    }
    assert!(Event::decode(&reported_lists(16, Some(true))).is_ok());
    assert!(Event::decode(&reported_lists(16, None)).is_ok());
    assert_eq!(
        Event::decode(&reported_lists(17, Some(true))),
        Err(DecodeError::Depth)
    );
    assert_eq!(
        Event::decode(&reported_lists(17, None)),
        Err(DecodeError::Depth)
    );
}

#[test]
fn a_bottomless_value_is_refused() {
    let mut bytes = vec![WIRE_VERSION, 60, 7, 0, 1];
    bytes.extend([4, 1].repeat(100_000));
    assert_eq!(Event::decode(&bytes), Err(DecodeError::Depth));
}

#[test]
fn a_long_value_is_printed_short() {
    let numbers = Value::Numbers((0..100).map(f64::from).collect());
    let value = Value::List(vec![Value::Flag(true), numbers]);
    assert_eq!(
        value.to_string(),
        "[yes, [0, 1, 2, 3, 4, 5, 6, 7, … 100 in all]]"
    );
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

#[test]
fn ask_payloads_are_closed_and_bounded() {
    // A request tag outside the set is refused.
    assert_eq!(
        Batch::decode(&[WIRE_VERSION, 1, 1, 1, 1, 50, 200]),
        Err(DecodeError::UnknownTag {
            what: "request",
            tag: 200
        })
    );
    // A tag outside either answer set is refused.
    assert!(matches!(
        Event::decode(&[WIRE_VERSION, 30, 7, 200]),
        Err(DecodeError::UnknownTag {
            what: "answer",
            tag: 200
        })
    ));
    assert!(matches!(
        Event::decode(&[WIRE_VERSION, 30, 7, 6, 200]),
        Err(DecodeError::UnknownTag {
            what: "refusal",
            tag: 200
        })
    ));
    // A place off the earth is refused.
    let mut place = vec![WIRE_VERSION, 30, 7, 3, 0];
    place.extend_from_slice(&91.0_f64.to_le_bytes());
    place.extend_from_slice(&0.0_f64.to_le_bytes());
    assert_eq!(Event::decode(&place), Err(DecodeError::Value));
    // Zero photos has no meaning.
    assert_eq!(
        Batch::decode(&[WIRE_VERSION, 1, 1, 1, 1, 50, 2, 0]),
        Err(DecodeError::Value)
    );
}

#[test]
fn long_texts_and_many_files_cross_the_wire() {
    let text = "a".repeat(1 << 20);
    let files: Vec<File> = (0..100).map(|i| file(&format!("{i}.txt"))).collect();
    let batch = Batch {
        sequence: 1,
        ops: vec![Op::Set {
            id: NodeId(1),
            prop: Prop::Request(Request::Share {
                text: Some(text),
                address: None,
                files: files.clone(),
            }),
        }],
    };
    assert_eq!(Batch::decode(&batch.encode()), Ok(batch));
    let event = Event::Answered {
        id: NodeId(1),
        answer: Answer::Files(files),
    };
    assert_eq!(Event::decode(&event.encode()), Ok(event));
}

#[test]
fn a_drawing_has_no_size_limit() {
    let bytes = vec![7; (1 << 20) + 1];
    let batch = Batch {
        sequence: 1,
        ops: vec![
            Op::Create {
                id: NodeId(2),
                kind: Kind::Drawing,
            },
            Op::Set {
                id: NodeId(2),
                prop: Prop::Drawing {
                    value: bytes,
                    revision: 1,
                },
            },
        ],
    };
    assert_eq!(Batch::decode(&batch.encode()), Ok(batch));
}
