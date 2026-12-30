//! The wire format: everything survives the trip, nothing else gets in.

use oxispan_protocol::{
    Answer, Batch, Color, Contact, Coordinate, Credential, Date, DateTime, DecodeError, Event,
    File, Kind, Moment, NodeId, Op, Place, Prop, Purpose, Range, Refusal, Request, Role, Source,
    Span, Symbol, Time, Value, WIRE_VERSION,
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
        path: format!("/tmp/oxispan/{name}"),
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
        Prop::Range(Range::new(-1.5, 1e9, Some(0.25)).expect("a valid range")),
        Prop::Range(Range::new(0.0, 1.0, None).expect("a valid range")),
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
        Prop::Span(Span::new(-0.5, 0.5).expect("a valid span")),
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
        if prop.key().clearable() {
            ops.push(Op::Clear {
                id,
                key: prop.key(),
            });
        }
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
            span: Span::new(0.25, 0.5).expect("a valid span"),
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
                if let Ok(decoded) = Batch::decode(&bytes) {
                    assert_eq!(
                        decoded.encode(),
                        bytes,
                        "a batch decodes only its own spelling"
                    );
                }
            }
        }
    }
    for event in every_event() {
        let clean = event.encode();
        for position in 0..clean.len() {
            let mut bytes = clean.clone();
            for value in 0..=u8::MAX {
                bytes[position] = value;
                if let Ok(decoded) = Event::decode(&bytes) {
                    assert_eq!(
                        decoded.encode(),
                        bytes,
                        "an event decodes only its own spelling"
                    );
                }
            }
        }
    }
}

#[test]
fn an_overlong_integer_is_refused() {
    assert_eq!(
        Event::decode(&[WIRE_VERSION, 0, 0x81, 0x00]),
        Err(DecodeError::Overlong)
    );
    assert_eq!(
        Batch::decode(&[WIRE_VERSION, 0x81, 0x00]),
        Err(DecodeError::Overlong)
    );
    assert_eq!(
        Event::decode(&[WIRE_VERSION, 0, 0x01]),
        Ok(Event::Activated { id: NodeId(1) })
    );
}

fn range_bytes(min: f64, max: f64, step: Option<f64>) -> Vec<u8> {
    let mut bytes = vec![WIRE_VERSION, 1, 1, 1, 1, 12];
    bytes.extend_from_slice(&min.to_le_bytes());
    bytes.extend_from_slice(&max.to_le_bytes());
    bytes.push(u8::from(step.is_some()));
    if let Some(step) = step {
        bytes.extend_from_slice(&step.to_le_bytes());
    }
    bytes
}

#[test]
fn an_empty_or_reversed_range_is_refused() {
    assert!(Range::new(1.0, 1.0, None).is_none());
    assert!(Range::new(2.0, 1.0, None).is_none());
    assert!(Range::new(0.0, 1.0, Some(0.0)).is_none());
    assert!(Range::new(0.0, 1.0, Some(-0.5)).is_none());
    assert!(Range::new(0.0, 1.0, Some(0.5)).is_some());
    assert_eq!(
        Batch::decode(&range_bytes(2.5, 2.5, None)),
        Err(DecodeError::Value)
    );
    assert_eq!(
        Batch::decode(&range_bytes(3.5, 1.5, None)),
        Err(DecodeError::Value)
    );
    assert_eq!(
        Batch::decode(&range_bytes(1.5, 2.5, Some(0.0))),
        Err(DecodeError::Value)
    );
}

#[test]
fn a_reversed_span_is_refused() {
    assert!(Span::new(0.75, 0.25).is_none());
    assert!(Span::new(0.5, 0.5).is_some());
    let mut prop = vec![WIRE_VERSION, 1, 1, 1, 1, 18];
    prop.extend_from_slice(&0.75_f64.to_le_bytes());
    prop.extend_from_slice(&0.25_f64.to_le_bytes());
    assert_eq!(Batch::decode(&prop), Err(DecodeError::Value));
    let mut event = vec![WIRE_VERSION, 8, 7];
    event.extend_from_slice(&0.75_f64.to_le_bytes());
    event.extend_from_slice(&0.25_f64.to_le_bytes());
    assert_eq!(Event::decode(&event), Err(DecodeError::Value));
}

#[test]
fn what_does_not_exist_is_refused() {
    assert_eq!(Date::new(2027, 2, 29), None);
    assert_eq!(Date::new(2100, 2, 29), None);
    assert_eq!(Date::new(2026, 13, 1), None);
    assert_eq!(Time::new(24, 0), None);
    assert_eq!(Coordinate::new(91.0, 0.0), None);
    assert_eq!(Coordinate::new(0.0, -181.0), None);
    assert_eq!(Coordinate::new(f64::NAN, 0.0), None);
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
fn messages_cross_threads() {
    fn crosses<T: Send + Sync + 'static>() {}
    crosses::<Batch>();
    crosses::<Event>();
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
