import UIKit

/// One thing the app means.
///
/// Siblings are linked, not kept in an array: the protocol names positions by
/// sibling, so placing and removing cost the same in a list of any length.
@MainActor
package final class Node {
    package let id: NodeId
    package let kind: Kind
    package var props = Props()
    /// How many times the user has edited this field.
    package var edits: UInt64 = 0
    /// How many times the user has edited this drawing.
    package var drawingRevision: UInt64 = 0
    /// The controller that shows this node, if it has one of its own.
    weak var owner: (any Owner)?
    /// The view this node owns, for the words an optional target draws.
    var content: (any ViewContent)?
    weak var renderer: Renderer?

    fileprivate(set) unowned var parent: Node?
    fileprivate unowned var first: Node?
    fileprivate unowned var next: Node?
    fileprivate unowned var previous: Node?

    fileprivate init(id: NodeId, kind: Kind) {
        self.id = id
        self.kind = kind
    }

    package var firstChild: Node? { first }

    package var children: some Sequence<Node> {
        sequence(state: first) { next in
            defer { next = next?.next }
            return next
        }
    }

    package func child(_ kind: Kind) -> Node? { children.first { $0.kind == kind } }

    package func send(_ event: Event) { renderer?.send(event) }

    /// The controller that shows this node, or the nearest one above it.
    package var controller: UIViewController? {
        var current: Node? = self
        while let node = current {
            if let owner = node.owner as? UIViewController { return owner }
            current = node.parent
        }
        return nil
    }
}

/// What a batch changed under one owner.
struct Changes {
    /// Nodes that say something new.
    var said: Set<NodeId> = []
    /// Nodes whose children are not the same any more.
    var arranged: Set<NodeId> = []
}

/// A controller that keeps the screen equal to a node and what is under it.
@MainActor
protocol Owner: AnyObject {
    func update(_ changes: Changes)
}

/// The app as it is now.
@MainActor
final class Tree {
    let root = Node(id: 0, kind: .app)
    weak var renderer: Renderer?
    private var nodes: [NodeId: Node]
    private var sequence: UInt64 = 0

    init() { nodes = [0: root] }

    subscript(id: NodeId) -> Node? { nodes[id] }

    /// Applies a batch whole, then tells each owner what changed for it.
    func apply(_ batch: Batch) {
        precondition(batch.sequence == sequence + 1, "Oxispan: a batch was lost")
        sequence = batch.sequence

        var said: Set<NodeId> = []
        var arranged: Set<NodeId> = []
        for op in batch.ops {
            switch op {
            case .create(let id, let kind):
                let node = Node(id: id, kind: kind)
                node.renderer = renderer
                nodes[id] = node
            case .set(let id, _, let change), .clear(let id, _, let change):
                change(&node(id).props)
                said.insert(id)
            case .write(let id, let text, let revision):
                // Written before the core saw the last keystroke: too late.
                let field = node(id)
                guard revision >= field.edits else { continue }
                field.props.text = text
                said.insert(id)
            case .drawing(let id, let data, let revision):
                let canvas = node(id)
                guard revision >= canvas.drawingRevision else { continue }
                canvas.props.drawing = data
                said.insert(id)
            case .place(let parent, let child, let after):
                let child = node(child)
                if let old = child.parent { arranged.insert(old.id) }
                unlink(child)
                link(child, under: node(parent), after: after.map(node))
                arranged.insert(parent)
            case .remove(let id):
                let gone = node(id)
                if let parent = gone.parent { arranged.insert(parent.id) }
                unlink(gone)
                forget(gone)
            }
        }
        tell(said, arranged)
    }

    private func node(_ id: NodeId) -> Node {
        guard let node = nodes[id] else { fatalError("Oxispan: there is no node \(id)") }
        return node
    }

    private func link(_ child: Node, under parent: Node, after: Node?) {
        let next = if let after { after.next } else { parent.first }
        child.parent = parent
        child.previous = after
        child.next = next
        next?.previous = child
        if let after { after.next = child } else { parent.first = child }
    }

    private func unlink(_ node: Node) {
        if let previous = node.previous { previous.next = node.next } else { node.parent?.first = node.next }
        node.next?.previous = node.previous
        (node.parent, node.previous, node.next) = (nil, nil, nil)
    }

    private func forget(_ node: Node) {
        // Collected first: a retained child must never reach a freed parent or sibling.
        let children = Array(node.children)
        (node.parent, node.first, node.previous, node.next) = (nil, nil, nil, nil)
        node.owner = nil
        nodes[node.id] = nil
        renderer?.forgotten(node.id)
        for child in children { forget(child) }
    }

    private func tell(_ said: Set<NodeId>, _ arranged: Set<NodeId>) {
        var updates: [ObjectIdentifier: (owner: any Owner, changes: Changes)] = [:]
        func note(_ id: NodeId, _ change: (inout Changes) -> Void) {
            guard let owner = nodes[id].flatMap(owner(of:)) else { return }
            change(&updates[ObjectIdentifier(owner), default: (owner, Changes())].changes)
        }
        for id in said { note(id) { $0.said.insert(id) } }
        for id in arranged { note(id) { $0.arranged.insert(id) } }
        for (owner, changes) in updates.values { owner.update(changes) }
    }

    private func owner(of node: Node) -> (any Owner)? {
        var node: Node? = node
        while let current = node {
            if let owner = current.owner { return owner }
            node = current.parent
        }
        return nil
    }
}
