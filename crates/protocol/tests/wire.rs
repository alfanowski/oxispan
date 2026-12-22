//! The wire format: everything survives the trip, nothing else gets in.

use ferrux_protocol::{
    Batch, DecodeError, Event, Kind, NodeId, Op, Prop, PropKey, Purpose, Role, Symbol, WIRE_VERSION,
};

fn every_prop() -> Vec<Prop> {
    let mut props = vec![
        Prop::Title("Perché no? 🦀".into()),
        Prop::Detail(String::new()),
        Prop::Enabled(false),
        Prop::Opens(true),
        Prop::On(true),
        Prop::Text {
            value: "typed".into(),
            revision: u64::MAX,
        },
    ];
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
    vec![
        Event::Activated { id },
        Event::TextEdited {
            id,
            text: "è".into(),
            revision: 129,
        },
        Event::Toggled { id, on: true },
        Event::Left { id },
    ]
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
