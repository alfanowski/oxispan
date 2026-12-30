//! One ordinary batch that replaces what the renderer shows.

use ferrux_headless::Headless;
use ferrux_protocol::{Batch, NodeId, Op};

/// Removes the old tree from `tree` and puts `shifted` in its place, as one
/// batch with `sequence`.
pub(crate) fn splice(tree: &Headless, shifted: Batch, sequence: u64) -> Batch {
    let mut ops = Vec::new();
    if let Some(root) = tree.view(NodeId::ROOT) {
        for child in root.children() {
            ops.push(Op::Remove { id: *child });
        }
    }
    ops.extend(shifted.ops);
    Batch { sequence, ops }
}

#[cfg(test)]
mod tests {
    use ferrux_headless::Headless;
    use ferrux_protocol::{Batch, Kind, NodeId, Op};

    use super::splice;

    #[test]
    fn the_old_tree_goes_and_the_new_tree_arrives_in_one_batch() {
        let mut tree = Headless::new();
        tree.apply(&Batch {
            sequence: 1,
            ops: vec![
                Op::Create {
                    id: NodeId(1),
                    kind: Kind::Page,
                },
                Op::Place {
                    parent: NodeId::ROOT,
                    child: NodeId(1),
                    after: None,
                },
            ],
        })
        .expect("an old tree");
        let replacement = Batch {
            sequence: 1,
            ops: vec![
                Op::Create {
                    id: NodeId(11),
                    kind: Kind::Page,
                },
                Op::Place {
                    parent: NodeId::ROOT,
                    child: NodeId(11),
                    after: None,
                },
            ],
        };
        let batch = splice(&tree, replacement, 2);
        assert_eq!(batch.sequence, 2);
        assert_eq!(batch.ops[0], Op::Remove { id: NodeId(1) });
        tree.apply(&batch).expect("the splice is valid");
        assert!(tree.view(NodeId(1)).is_none());
        assert!(tree.view(NodeId(11)).is_some());
    }
}
