package dev.oxispan

import androidx.compose.foundation.text.input.TextFieldState
import androidx.compose.foundation.text.input.setTextAndPlaceCursorAtEnd
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.referentialEqualityPolicy
import androidx.compose.runtime.setValue

/**
 * One thing the app means. What it says and what is under it are snapshot state, so a composable that
 * reads a node is run again when that node changes, and for no other.
 *
 * Siblings are linked, as in the protocol, so placing and removing cost the same in a list of any
 * length. [children] is what Compose reads: built once per batch, and only where the order changed.
 */
internal class Node(val id: NodeId, val kind: Kind, props: Props = Props(), val typing: Typing? = null) {
    var props by mutableStateOf(props)

    var children by mutableStateOf(emptyList<Node>(), referentialEqualityPolicy())
        private set

    /** The user has left it: it goes from the screen at once, and from the tree when the core says so. */
    var left by mutableStateOf(false)

    var parent: Node? = null
        private set
    private var first: Node? = null
    private var previous: Node? = null
    private var next: Node? = null

    fun child(kind: Kind): Node? = children.firstOrNull { it.kind == kind }

    fun linked(): Sequence<Node> = generateSequence(first) { it.next }

    fun link(under: Node, after: Node?) {
        val follower = if (after == null) under.first else after.next
        parent = under
        previous = after
        next = follower
        follower?.previous = this
        if (after == null) under.first = this else after.next = this
    }

    fun unlink() {
        val (before, after) = previous to next
        if (before == null) parent?.first = after else before.next = after
        after?.previous = before
        parent = null
        previous = null
        next = null
    }

    fun arrange() {
        children = linked().toList()
    }
}

/**
 * The text of a field, which the user owns while typing. It lives as long as its node, so neither
 * scrolling the field away nor turning the device loses a letter.
 */
internal class Typing(private val onEdit: (text: String, revision: ULong) -> Unit) {
    val state = TextFieldState()

    /** The text both sides know about, and how many times the user has changed it. */
    private var known = ""
    private var edits = 0uL
    private var waiting: Op.Write? = null

    fun write(write: Op.Write) {
        waiting = write
        settle()
    }

    /** Reports what the user has typed since the last call, then lets the core's write in, if it still may. */
    fun settle() {
        val typed = state.text.toString()
        if (typed != known) {
            known = typed
            edits += 1uL
            onEdit(typed, edits)
        }
        val write = waiting ?: return
        val late = write.revision < edits
        // Text being composed belongs to the input method: the write waits until that is over.
        if (!late && state.composition != null) return
        waiting = null
        if (late || write.text == known) return
        known = write.text
        state.setTextAndPlaceCursorAtEnd(write.text)
    }
}

/** The app as it is now. It belongs to the main thread. */
internal class Tree(val send: (Event) -> Unit, private val forgot: (Node) -> Unit = {}) {
    val root = Node(0, Kind.App)
    private val nodes = hashMapOf(root.id to root)
    private val fields = linkedMapOf<NodeId, Typing>()
    private var sequence = 0uL

    /** Applies a batch whole. It holds the main thread meanwhile, so no frame shows half of one. */
    fun apply(batch: Batch) {
        check(batch.sequence == ++sequence) { "batch ${batch.sequence} came when $sequence was due" }
        val arranged = mutableSetOf<Node>()
        for (op in batch.ops) {
            when (op) {
                is Op.Create -> create(op)
                is Op.Set -> node(op.id).run { props = op.prop.applyTo(props) }
                is Op.Clear -> node(op.id).run { props = op.key.cleared(props) }
                is Op.Write -> checkNotNull(node(op.id).typing) { "node ${op.id} is not a field" }.write(op)
                is Op.Place -> {
                    val (child, parent) = node(op.child) to node(op.parent)
                    child.parent?.let(arranged::add)
                    child.unlink()
                    val after = op.after?.let(::node)
                    check(after == null || after.parent === parent) { "node ${op.after} is not under ${op.parent}" }
                    child.link(parent, after)
                    arranged += parent
                }
                is Op.Remove -> {
                    val gone = node(op.id)
                    gone.parent?.let(arranged::add)
                    gone.unlink()
                    forget(gone)
                }
            }
        }
        arranged.forEach(Node::arrange)
    }

    private fun create(op: Op.Create) {
        val typing = if (op.kind.carriesText) {
            Typing { text, revision -> send(Event.TextEdited(op.id, text, revision)) }
        } else {
            null
        }
        check(nodes.put(op.id, Node(op.id, op.kind, op.props, typing)) == null) { "node ${op.id} was created twice" }
        if (typing != null) fields[op.id] = typing
    }

    /**
     * Tells the core what is typed in every field, before a save. The fields go in the order the
     * core made them: two may write to one value, and the last one said wins.
     */
    fun settle() {
        fields.values.forEach(Typing::settle)
    }

    private fun node(id: NodeId): Node = checkNotNull(nodes[id]) { "there is no node ${id.toUInt()}" }

    /** Its links stay: what has been removed is still drawn while it leaves the screen. */
    private fun forget(node: Node) {
        nodes -= node.id
        fields -= node.id
        forgot(node)
        node.linked().forEach(::forget)
    }
}
