package dev.oxispan

import androidx.compose.foundation.text.input.setTextAndPlaceCursorAtEnd
import org.junit.Assert.assertEquals
import org.junit.Assert.assertSame
import org.junit.Assert.assertThrows
import org.junit.Test

class TreeTest {
    private val sent = mutableListOf<Event>()
    private val tree = Tree(sent::add)
    private var sequence = 0uL

    private val children get() = tree.root.children.map(Node::id)

    @Test
    fun placesMovesAndRemoves() {
        apply(create(1), create(2), create(3), place(1), place(2, after = 1), place(3))
        assertEquals(listOf(3, 1, 2), children)
        apply(place(3, after = 2), place(1, after = 3))
        assertEquals(listOf(2, 3, 1), children)
        apply(Op.Remove(3))
        assertEquals(listOf(2, 1), children)
    }

    @Test
    fun aNodeKeepsItsIdentityWhenItMovesOrChanges() {
        apply(create(1), create(2), place(1), place(2, after = 1))
        val node = tree.root.children.first()
        apply(place(1, after = 2), Op.Set(1, Prop.Title("Packing")))
        assertSame(node, tree.root.children.last())
        assertEquals("Packing", node.props.title)
    }

    @Test
    fun whatIsRemovedGoesWithAllItHolds() {
        apply(create(1), create(2), place(1), Op.Place(1, 2, null))
        val page = tree.root.children.single()
        apply(Op.Remove(1))
        // It can still be drawn while it leaves, but nobody can speak of it.
        assertEquals(listOf(2), page.children.map(Node::id))
        assertThrows(IllegalStateException::class.java) { apply(Op.Set(2, Prop.Title("Missing"))) }
    }

    @Test
    fun refusesABatchOutOfTurnAndASiblingFromElsewhere() {
        assertThrows(IllegalStateException::class.java) { tree.apply(Batch(2uL, emptyList())) }
        sequence = 1uL
        assertThrows(IllegalStateException::class.java) { apply(create(1), place(1, after = 1)) }
    }

    @Test
    fun everyKindThatCarriesTextGetsTyping() {
        apply(
            Op.Create(1, Kind.Field), Op.Create(2, Kind.Editor), Op.Create(3, Kind.Search), Op.Create(4, Kind.Toggle),
            Op.Place(0, 1, null), Op.Place(0, 2, 1), Op.Place(0, 3, 2), Op.Place(0, 4, 3),
        )
        val typed = tree.root.children.map { it.kind to (it.typing != null) }
        assertEquals(
            listOf(Kind.Field to true, Kind.Editor to true, Kind.Search to true, Kind.Toggle to false),
            typed,
        )
    }

    @Test
    fun aWriteThatHasNotSeenTheLastEditIsDropped() {
        apply(Op.Create(1, Kind.Field), place(1), Op.Write(1, "Pack", 0uL))
        val typing = checkNotNull(tree.root.children.single().typing)
        assertEquals("Pack", typing.state.text.toString())
        assertEquals(0, sent.size)

        typing.state.setTextAndPlaceCursorAtEnd("Packing")
        apply(Op.Write(1, "", 0uL))
        assertEquals("Packing", typing.state.text.toString())
        assertEquals(1, sent.size)

        apply(Op.Write(1, "", 1uL))
        assertEquals("", typing.state.text.toString())
        assertEquals(1, sent.size)
    }

    @Test
    fun settlingReportsEveryFieldsTypedTextOnce() {
        apply(Op.Create(1, Kind.Field), Op.Create(2, Kind.Editor), place(1), place(2, after = 1))
        val fields = tree.root.children
        fields[0].typing!!.state.setTextAndPlaceCursorAtEnd("one")
        fields[1].typing!!.state.setTextAndPlaceCursorAtEnd("two")
        tree.settle()
        assertEquals(
            listOf(Event.TextEdited(1, "one", 1uL).bytes().toList(), Event.TextEdited(2, "two", 1uL).bytes().toList()),
            sent.map { it.bytes().toList() },
        )
        tree.settle()
        assertEquals(2, sent.size)
    }

    @Test
    fun settlingKeepsCreationOrderWhenIdsAreOutOfOrder() {
        apply(
            Op.Create(4, Kind.Row),
            Op.Create(2, Kind.Field),
            Op.Create(1, Kind.Field),
            place(2),
            place(1, after = 2),
        )
        val fields = tree.root.children
        fields[0].typing!!.state.setTextAndPlaceCursorAtEnd("two")
        fields[1].typing!!.state.setTextAndPlaceCursorAtEnd("one")
        tree.settle()
        assertEquals(
            listOf(Event.TextEdited(2, "two", 1uL).bytes().toList(), Event.TextEdited(1, "one", 1uL).bytes().toList()),
            sent.map { it.bytes().toList() },
        )
    }

    @Test
    fun aWriteWithItsHighestBitSetIsNotLate() {
        apply(Op.Create(1, Kind.Field), place(1))
        val typing = checkNotNull(tree.root.children.single().typing)
        typing.state.setTextAndPlaceCursorAtEnd("typed")
        apply(Op.Write(1, "from core", 1uL shl 63))
        assertEquals("from core", typing.state.text.toString())
    }

    @Test
    fun anElsewhereChildStandsInForAWordAndroidLacks() {
        apply(
            Op.Create(1, Kind.LinkPreview),
            Op.Create(2, Kind.Elsewhere),
            Op.Create(3, Kind.Text, Props(title = "Open the link")),
            Op.Place(0, 1, null),
            Op.Place(1, 2, null),
            Op.Place(2, 3, null),
        )
        val preview = tree.root.children.single()
        assertEquals(Kind.Text, preview.presented?.kind)
        assertEquals("Open the link", preview.presented?.props?.title)

        apply(Op.Create(4, Kind.Drawing), Op.Place(0, 4, 1))
        val drawing = tree.root.children.last()
        assertEquals(null, drawing.presented)
    }

    @Test
    fun whatIsForgottenIsToldOnce() {
        val forgotten = mutableListOf<NodeId>()
        val local = Tree(sent::add) { forgotten += it.id }
        var sequence = 0uL
        fun applyLocal(vararg ops: Op) = local.apply(Batch(++sequence, ops.toList()))
        applyLocal(Op.Create(1, Kind.Page), Op.Place(0, 1, null), Op.Create(2, Kind.Web), Op.Place(1, 2, null))
        applyLocal(Op.Remove(1))
        assertEquals(listOf(1, 2), forgotten)
    }

    private fun create(id: NodeId) = Op.Create(id, Kind.Row)

    private fun place(id: NodeId, after: NodeId? = null) = Op.Place(0, id, after)

    private fun apply(vararg ops: Op) = tree.apply(Batch(++sequence, ops.toList()))
}
