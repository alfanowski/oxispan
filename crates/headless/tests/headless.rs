//! What the reference renderer refuses and keeps.

use oxispan_headless::{Headless, Violation};
use oxispan_protocol::{Batch, Event, Kind, NodeId, Op, Prop, PropKey};

fn batch(sequence: u64, ops: Vec<Op>) -> Batch {
    Batch { sequence, ops }
}

#[test]
fn a_removed_id_is_never_created_again() {
    let mut screen = Headless::new();
    screen
        .apply(&batch(
            1,
            vec![
                Op::Create {
                    id: NodeId(1),
                    kind: Kind::Page,
                },
                Op::Remove { id: NodeId(1) },
            ],
        ))
        .expect("a created and removed node");
    assert_eq!(
        screen.apply(&batch(
            2,
            vec![Op::Create {
                id: NodeId(1),
                kind: Kind::Page,
            }],
        )),
        Err(Violation::Duplicate(NodeId(1)))
    );
}

#[test]
fn a_screen_is_empty_until_something_is_created() {
    let mut screen = Headless::new();
    assert!(screen.is_empty());
    let created = Op::Create {
        id: NodeId(1),
        kind: Kind::Page,
    };
    screen
        .apply(&batch(1, vec![created]))
        .expect("a created node");
    assert!(!screen.is_empty());
}

#[test]
fn the_root_cannot_be_removed() {
    let mut screen = Headless::new();
    assert_eq!(
        screen.apply(&batch(1, vec![Op::Remove { id: NodeId::ROOT }])),
        Err(Violation::Root(NodeId::ROOT))
    );
}

#[test]
fn the_root_cannot_be_moved() {
    let mut screen = Headless::new();
    screen
        .apply(&batch(
            1,
            vec![Op::Create {
                id: NodeId(1),
                kind: Kind::Page,
            }],
        ))
        .expect("a node to move the root under");
    assert_eq!(
        screen.apply(&batch(
            2,
            vec![Op::Place {
                parent: NodeId(1),
                child: NodeId::ROOT,
                after: None,
            }],
        )),
        Err(Violation::Root(NodeId::ROOT))
    );
}

#[test]
fn a_clear_names_a_property_the_core_clears() {
    let id = NodeId(1);
    let create = Op::Create {
        id,
        kind: Kind::Page,
    };
    let mut screen = Headless::new();
    screen
        .apply(&batch(
            1,
            vec![
                create.clone(),
                Op::Set {
                    id,
                    prop: Prop::Detail("note".into()),
                },
            ],
        ))
        .expect("a page with a detail");
    assert_eq!(
        screen.apply(&batch(
            2,
            vec![Op::Clear {
                id,
                key: PropKey::Title,
            }]
        )),
        Err(Violation::NeverCleared(id, PropKey::Title))
    );
    let mut screen = Headless::new();
    screen
        .apply(&batch(
            1,
            vec![
                create,
                Op::Set {
                    id,
                    prop: Prop::Detail("note".into()),
                },
            ],
        ))
        .expect("a page with a detail");
    screen
        .apply(&batch(
            2,
            vec![Op::Clear {
                id,
                key: PropKey::Detail,
            }],
        ))
        .expect("the core clears a detail");
    assert_eq!(screen.view(id).unwrap().prop(PropKey::Detail), None);
}

#[test]
fn a_drawing_drops_a_write_older_than_its_last_stroke() {
    let mut screen = Headless::new();
    let id = NodeId(1);
    screen
        .apply(&batch(
            1,
            vec![
                Op::Create {
                    id,
                    kind: Kind::Drawing,
                },
                Op::Set {
                    id,
                    prop: Prop::Drawing {
                        value: vec![0],
                        revision: 0,
                    },
                },
            ],
        ))
        .expect("a drawing");
    for stroke in 1_u8..=4 {
        let event = screen.type_drawing(id, &[stroke]);
        assert_eq!(
            event,
            Event::Drawn {
                id,
                drawing: vec![stroke],
                revision: u64::from(stroke),
            }
        );
    }
    screen
        .apply(&batch(
            2,
            vec![Op::Set {
                id,
                prop: Prop::Drawing {
                    value: vec![9],
                    revision: 3,
                },
            }],
        ))
        .expect("an older write is ignored");
    assert_eq!(
        screen.view(id).unwrap().prop(PropKey::Drawing),
        Some(&Prop::Drawing {
            value: vec![4],
            revision: 4,
        })
    );
}
