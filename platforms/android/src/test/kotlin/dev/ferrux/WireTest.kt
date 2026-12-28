package dev.ferrux

import dev.ferrux.custom.Numbers
import dev.ferrux.custom.WireValue
import java.nio.ByteBuffer
import java.nio.ByteOrder
import java.time.LocalDate
import java.time.LocalTime
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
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
    fun readsEveryKindTheProtocolKnows() {
        val names = listOf(
            "App", "Tabs", "Stack", "Page", "Sheet", "Section", "List", "Row", "Text", "Image",
            "Field", "Toggle", "Choice", "DatePicker", "Slider", "Action", "Menu", "Confirm",
            "Loading", "Empty", "Failed", "Elsewhere", "Grid", "Carousel", "Pages", "Split",
            "Editor", "Search", "Stepper", "RangeSlider", "DateRange", "Calendar", "ColorPicker",
            "FontPicker", "Filters", "Tokens", "Progress", "Notice", "Paste",
        )
        for ((tag, name) in names.withIndex()) {
            val node = Batch.read(bytes(1, 1, 1, 0, 1, tag)).ops.single() as Op.Create
            assertEquals(name, node.kind.name)
        }
        val views = listOf(
            "Web" to 70, "Video" to 71, "Map" to 72, "LinkPreview" to 73, "Drawing" to 74, "Pin" to 75,
        )
        for ((name, tag) in views) {
            val node = Batch.read(bytes(1, 1, 1, 0, 1, tag)).ops.single() as Op.Create
            assertEquals(name, node.kind.name)
        }
        assertEquals(false, Kind.LinkPreview.hasAndroidComponent)
        assertEquals(false, Kind.Drawing.hasAndroidComponent)
        assertEquals(true, Kind.Web.hasAndroidComponent)
        assertEquals(true, Kind.Video.hasAndroidComponent)
        assertEquals(true, Kind.Map.hasAndroidComponent)
        assertEquals(true, Kind.Pin.hasAndroidComponent)
    }

    @Test
    fun aKindFromTheFutureIsForeign() {
        val node = Batch.read(bytes(1, 1, 1, 0, 1, 200)).ops.single() as Op.Create
        assertEquals(Kind.Foreign, node.kind)
    }

    /** A flag, a text, packed numbers and a list, as crates/protocol writes them. */
    private val one = intArrayOf(0, 0, 0, 0, 0, 0, 0xf0, 0x3f)
    private val packed = intArrayOf(4, 4, 0, 1, 2, 1, 0x61, 3, 1) + one + intArrayOf(4, 1, 1) + one
    private val value = WireValue.Many(
        listOf(
            WireValue.Flag(true),
            WireValue.Text("a"),
            WireValue.Packed(Numbers(1).also { it[0] = 1.0 }),
            WireValue.Many(listOf(WireValue.Number(1.0))),
        ),
    )

    @Test
    fun aCustomComponentComesWithItsData() {
        val create = intArrayOf(1, 1, 3, 0, 1, 100, 1, 1, 90, 1, 0x41, 1, 1, 91) + packed
        val node = Batch.read(bytes(*create)).ops.single() as Op.Create
        assertEquals(Kind.Custom, node.kind)
        assertEquals("A", node.props.component)
        assertEquals(value, node.props.data)
        for (length in create.indices) refuses(bytes(*create).copyOf(length))
    }

    @Test
    fun refusesDataThatIsNone() {
        val data = intArrayOf(1, 1, 1, 1, 1, 91)
        val deepest = IntArray(32) { if (it % 2 == 0) 4 else 1 }
        assertEquals(1, Batch.read(bytes(*data, *deepest, 0, 1)).ops.size)
        refuses(bytes(*data, *deepest, 4, 1, 0, 1)) // One list too many.
        refuses(bytes(*data, 5)) // A value.
        refuses(bytes(*data, 3, 0xff, 0xff, 0xff, 0xff, 7)) // More numbers than there are bytes.
        refuses(bytes(*data, 3, 1, 0, 0, 0, 0, 0, 0, 0xf0, 0x7f)) // An infinite number.
    }

    @Test
    fun readsEveryPropertyTheProtocolKnows() {
        val ops = mutableListOf<Int>()
        fun op(vararg values: Int) = ops.addAll(values.toList())
        op(0, 1, 7) // Create node 1.
        op(1, 1, 15, 0xff, 0xff, 0xff, 0xff, 0x0f) // Badge u32::MAX.
        op(1, 1, 16, 1) // Refreshing.
        op(1, 1, 17, 4, 'H'.code, 'o'.code, 'l'.code, 'd'.code) // Tip.
        op(1, 1, 18, *double(-0.5), *double(0.5)) // Span.
        op(1, 1, 19, 0xea, 0x0f, 12, 31, 0xeb, 0x0f, 1, 1) // Period.
        op(1, 1, 20, 2, 0xea, 0x0f, 12, 31, 0xeb, 0x0f, 1, 1) // Marked.
        op(1, 1, 21, 0, 128, 255) // Color.
        op(1, 1, 22, 11, *"Avenir Next".map { it.code }.toIntArray()) // Font.
        op(1, 1, 23, 2, 0, 0xac, 2) // Chosen [0, 300].
        op(1, 1, 40, 2, 5, *"draft".map { it.code }.toIntArray(), 2, 0xc3, 0xa8) // Tokens.
        op(1, 1, 70, 19, *"https://example.com".map { it.code }.toIntArray()) // Address.
        op(1, 1, 71, 2, 7, *"example".map { it.code }.toIntArray(), 12, *"docs.example".map { it.code }.toIntArray())
        op(1, 1, 72, 1) // Persistent.
        op(1, 1, 73, 0) // Playing.
        op(1, 1, 74, *double(45.0703), *double(7.6869)) // Coordinate.
        op(1, 1, 75, 4, 0, 1, 2, 3, 7) // Drawing.
        val node = Batch.read(bytes(*(intArrayOf(1, 1, ops.size) + ops.toIntArray()))).ops.single() as Op.Create
        val props = node.props
        assertEquals(4_294_967_295L, props.badge)
        assertEquals(true, props.refreshing)
        assertEquals("Hold", props.tip)
        assertEquals(-0.5..0.5, props.span)
        assertEquals(LocalDate.of(2026, 12, 31) to LocalDate.of(2027, 1, 1), props.period!!.from to props.period.to)
        assertEquals(listOf(LocalDate.of(2026, 12, 31), LocalDate.of(2027, 1, 1)), props.marked)
        assertEquals(Rgb(0, 128, 255), props.color)
        assertEquals("Avenir Next", props.font)
        assertEquals(listOf(0, 300), props.chosen)
        assertEquals(listOf("draft", "è"), props.tokens)
        assertEquals("https://example.com", props.address)
        assertEquals(listOf("example", "docs.example"), props.hosts)
        assertEquals(true, props.persistent)
        assertEquals(false, props.playing)
        assertEquals(Coordinate(45.0703, 7.6869), props.coordinate)
        assertEquals(DrawingData(byteArrayOf(0, 1, 2, 3), 7), props.drawing)
    }

    @Test
    fun clearsEveryPropertyTheProtocolClears() {
        val ops = mutableListOf<Int>()
        fun op(vararg values: Int) = ops.addAll(values.toList())
        op(0, 1, 7)
        op(1, 1, 15, 1)
        op(1, 1, 16, 1)
        op(1, 1, 17, 1, 'x'.code)
        op(1, 1, 18, *double(0.0), *double(1.0))
        op(1, 1, 19, 0xea, 0x0f, 12, 31, 0xeb, 0x0f, 1, 1)
        op(1, 1, 20, 1, 0xea, 0x0f, 12, 31)
        op(1, 1, 21, 0, 128, 255)
        op(1, 1, 22, 1, 'x'.code)
        op(1, 1, 23, 1, 0)
        op(1, 1, 40, 1, 1, 'x'.code)
        op(1, 1, 70, 1, 'x'.code)
        op(1, 1, 71, 1, 1, 'x'.code)
        op(1, 1, 72, 1)
        op(1, 1, 73, 1)
        op(1, 1, 74, *double(1.0), *double(2.0))
        op(1, 1, 75, 1, 7, 1)
        for (key in listOf(15, 16, 17, 18, 19, 20, 21, 22, 23, 40, 70, 71, 72, 73, 74, 75)) op(2, 1, key)
        val node = Batch.read(bytes(*(intArrayOf(1, 1, ops.size) + ops.toIntArray()))).ops.single() as Op.Create
        assertEquals(Props(), node.props)
    }

    @Test
    fun refreshingSaysWhetherACollectionCanBeRefreshed() {
        val absent = Batch.read(bytes(1, 1, 1, 0, 1, 6)).ops.single() as Op.Create
        assertNull(absent.props.refreshing)
        val present = Batch.read(bytes(1, 1, 2, 0, 1, 6, 1, 1, 16, 0)).ops.single() as Op.Create
        assertEquals(false, present.props.refreshing)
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
        refuses(bytes(1, 1, 1, 1, 1, 18, *double(1.0), *double(0.0))) // A span that ends before it starts.
        refuses(bytes(1, 1, 1, 1, 1, 19, 0xeb, 0x0f, 1, 1, 0xea, 0x0f, 12, 31)) // A period out of order.
        refuses(bytes(1, 1, 1, 1, 1, 21, 0, 0, 0, 0)) // Too many colour bytes.
        refuses(bytes(1, 1, 1, 1, 1, 15, 0x80, 0x80, 0x80, 0x80, 0x10)) // A badge out of u32.
        refuses(bytes(1, 1, 1, 1, 1, 74, *double(0.0), *double(91.0))) // A place off the earth.
        refuses(bytes(1, 1, 1, 1, 1, 74, *double(0.0), *double(0.0), *double(0.0))) // Coordinates have two numbers.
        refuses(bytes(1, 1, 1, 1, 1, 75, 0x81, 0x80, 0x40)) // A drawing longer than the bytes left.
        refuses(bytes(1, 1, 1, 1, 1, 75, 2, 0, 1)) // A drawing without its revision.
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
        writes(Event.Refreshed(7), 1, 7, 7)
        writes(
            Event.Spanned(7, 0.25, 0.5),
            1, 8, 7, 0, 0, 0, 0, 0, 0, 0xd0, 0x3f, 0, 0, 0, 0, 0, 0, 0xe0, 0x3f,
        )
        writes(
            Event.PeriodPicked(7, LocalDate.of(2026, 12, 31), LocalDate.of(2027, 1, 1)),
            1, 9, 7, 0xea, 0x0f, 12, 31, 0xeb, 0x0f, 1, 1,
        )
        writes(Event.Chosen(7, listOf(0, 300)), 1, 10, 7, 2, 0, 0xac, 2)
        writes(
            Event.TokensEdited(7, listOf("draft", "è")),
            1, 11, 7, 2, 5, 100, 114, 97, 102, 116, 2, 0xc3, 0xa8,
        )
        writes(Event.ColorPicked(7, Rgb(0, 128, 255)), 1, 12, 7, 0, 128, 255)
        writes(Event.FontPicked(7, "Georgia"), 1, 13, 7, 7, 71, 101, 111, 114, 103, 105, 97)
        writes(Event.Pasted(7, "copied"), 1, 14, 7, 6, 99, 111, 112, 105, 101, 100)
        writes(Event.Navigated(7, "https://example.com"), 1, 45, 7, 19, *"https://example.com".map { it.code }.toIntArray())
        writes(Event.Played(7, true), 1, 46, 7, 1)
        writes(Event.Played(7, false), 1, 46, 7, 0)
        writes(Event.Reported(1, 2, listOf(value)), 1, 60, 1, 2, 1, *packed)
    }

    @Test
    fun refusesToWriteNonFiniteNumbers() {
        for (number in listOf(Double.NaN, Double.POSITIVE_INFINITY, Double.NEGATIVE_INFINITY)) {
            assertThrows(WireError::class.java) { Event.Slid(1, number).bytes() }
            assertThrows(WireError::class.java) { Event.Spanned(1, number, 1.0).bytes() }
            assertThrows(WireError::class.java) {
                Event.Reported(1, 0, listOf(WireValue.Number(number))).bytes()
            }
            assertThrows(WireError::class.java) {
                Event.Reported(1, 0, listOf(WireValue.Packed(Numbers(1).also { it[0] = number }))).bytes()
            }
        }
    }

    private fun writes(event: Event, vararg expected: Int) = assertArrayEquals(bytes(*expected), event.bytes())

    private fun refuses(batch: ByteArray) {
        assertThrows(WireError::class.java) { Batch.read(batch) }
    }

    private fun bytes(vararg values: Int) = ByteArray(values.size) { values[it].toByte() }

    private fun double(value: Double): IntArray =
        ByteBuffer.allocate(Double.SIZE_BYTES).order(ByteOrder.LITTLE_ENDIAN).putDouble(value).array()
            .map { it.toInt() and 0xff }.toIntArray()
}
