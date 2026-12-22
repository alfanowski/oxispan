package dev.ferrux

import java.time.LocalDate
import java.time.LocalTime
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertThrows
import org.junit.Test

class WireTest {
    /** The batch of docs/spec/protocol.md: the second one, with a new title for node 2. */
    private val batch = bytes(1, 2, 1, 1, 2, 0, 7, 0x33, 0x20, 0x6e, 0x6f, 0x74, 0x65, 0x73)

    @Test
    fun readsTheBatchOfTheSpec() {
        val read = Batch.read(batch)
        val set = read.ops.single() as Op.Set
        assertEquals(2L, read.sequence)
        assertEquals(2, set.id)
        assertEquals("3 notes", set.change(Props()).title)
    }

    @Test
    fun aNewNodeComesWithWhatIsSaidOfIt() {
        // Create node 1, a slider; set its range from 0 to 1 with no step, then its amount.
        val zero = IntArray(8)
        val one = intArrayOf(0, 0, 0, 0, 0, 0, 0xf0, 0x3f)
        val create = intArrayOf(1, 1, 3, 0, 1, 14, 1, 1, 12) + zero + one + intArrayOf(0, 1, 1, 13) + one
        val node = Batch.read(bytes(*create)).ops.single() as Op.Create
        assertEquals(Kind.Slider, node.kind)
        assertEquals(0.0..1.0, node.props.range)
        assertEquals(1.0, node.props.amount, 0.0)
    }

    @Test
    fun aKindFromTheFutureIsForeign() {
        val node = Batch.read(bytes(1, 1, 1, 0, 1, 200)).ops.single() as Op.Create
        assertEquals(Kind.Foreign, node.kind)
    }

    @Test
    fun refusesEveryBatchThatIsCutShort() {
        for (length in batch.indices) refuses(batch.copyOf(length))
    }

    @Test
    fun refusesWhatTheProtocolDoesNotHave() {
        refuses(batch.copyOf(batch.size + 1)) // Something after the end.
        refuses(bytes(2, 1, 0)) // Another version.
        refuses(bytes(1, 1, 1, 9)) // An op.
        refuses(bytes(1, 1, 1, 1, 1, 99)) // A property.
        refuses(bytes(1, 1, 1, 2, 1, 0)) // A title taken away.
        refuses(bytes(1, 1, 1, 1, 1, 4, 2)) // A flag that is neither.
        refuses(bytes(1, 1, 1, 1, 1, 3, 9)) // A role.
        refuses(bytes(1, 1, 1, 1, 1, 0, 1, 0xff)) // A text that is not UTF-8.
        refuses(bytes(1, 1, 1, 1, 1, 11, 0, 0xea, 0x0f, 2, 30)) // The thirtieth of February.
    }

    @Test
    fun refusesNumbersThatDoNotFit() {
        val huge = IntArray(9) { 0xff }
        refuses(bytes(1, *huge, 2, 0)) // A sequence of 65 bits.
        refuses(bytes(1, 1, 1, 4, 0x80, 0x80, 0x80, 0x80, 0x10)) // An id of 33 bits.
        refuses(bytes(1, 1, 1, 1, 1, 0, *huge, 1)) // A text longer than memory.
    }

    @Test
    fun writesEveryEvent() {
        writes(Event.Activated(3), 1, 0, 3)
        writes(Event.Activated(-1), 1, 0, 0xff, 0xff, 0xff, 0xff, 0x0f)
        writes(Event.TextEdited(1, "è", 300), 1, 1, 1, 2, 0xc3, 0xa8, 0xac, 2)
        writes(Event.Toggled(1, true), 1, 2, 1, 1)
        writes(Event.Left(1), 1, 3, 1)
        writes(Event.Selected(1, 2), 1, 4, 1, 2)
        writes(Event.Picked(1, Moment.Day(LocalDate.of(2026, 2, 28))), 1, 5, 1, 0, 0xea, 0x0f, 2, 28)
        writes(Event.Picked(1, Moment.Hour(LocalTime.of(9, 30))), 1, 5, 1, 1, 9, 30)
        writes(Event.Slid(1, 1.0), 1, 6, 1, 0, 0, 0, 0, 0, 0, 0xf0, 0x3f)
    }

    private fun writes(event: Event, vararg expected: Int) = assertArrayEquals(bytes(*expected), event.bytes())

    private fun refuses(batch: ByteArray) {
        assertThrows(WireError::class.java) { Batch.read(batch) }
    }

    private fun bytes(vararg values: Int) = ByteArray(values.size) { values[it].toByte() }
}
