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
        assertEquals(2uL, read.sequence)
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
    fun aKindFromTheFutureIsRefused() {
        refuses(bytes(1, 1, 1, 0, 1, 200))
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
        val ops = mutableListOf<IntArray>()
        fun op(vararg values: Int) = ops.add(values)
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
        val node = Batch.read(bytes(1, 1, ops.size, *ops.flatMap(IntArray::toList).toIntArray())).ops.single() as Op.Create
        val props = node.props
        assertEquals(4_294_967_295L, props.badge)
        assertEquals(true, props.refreshing)
        assertEquals("Hold", props.tip)
        assertEquals(-0.5..0.5, props.span)
        assertEquals(LocalDate.of(2026, 12, 31) to LocalDate.of(2027, 1, 1), props.period!!.from to props.period.to)
        assertEquals(listOf(LocalDate.of(2026, 12, 31), LocalDate.of(2027, 1, 1)), props.marked)
        assertEquals(Rgb(0, 128, 255), props.color)
        assertEquals("Avenir Next", props.font)
        assertEquals(listOf(0L, 300L), props.chosen)
        assertEquals(listOf("draft", "è"), props.tokens)
        assertEquals("https://example.com", props.address)
        assertEquals(listOf("example", "docs.example"), props.hosts)
        assertEquals(true, props.persistent)
        assertEquals(false, props.playing)
        assertEquals(Coordinate(45.0703, 7.6869), props.coordinate)
        assertEquals(DrawingData(byteArrayOf(0, 1, 2, 3), 7uL), props.drawing)
    }

    @Test
    fun clearsEveryPropertyTheProtocolClears() {
        val ops = mutableListOf<IntArray>()
        fun op(vararg values: Int) = ops.add(values)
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
        val node = Batch.read(bytes(1, 1, ops.size, *ops.flatMap(IntArray::toList).toIntArray())).ops.single() as Op.Create
        assertEquals(Props(), node.props)
    }

    @Test
    fun setsEveryPropertyKey() {
        var props = Props()
        for (key in PropKey.entries) {
            val op = readOp(1, 1, key.tag, *payload(key))
            if (key == PropKey.Text) {
                val write = op as Op.Write
                assertEquals("typed", write.text)
                assertEquals(5uL, write.revision)
            } else {
                props = (op as Op.Set).change(props)
            }
        }
        assertEquals(fullProps(), props)
    }

    @Test
    fun clearsEveryPropertyKeyOrRefusesOneTheCoreNeverClears() {
        val full = fullProps()
        for (key in PropKey.entries) {
            val bytes = bytes(1, 1, 1, 2, 1, key.tag)
            if (key in neverCleared) {
                refuses(bytes)
                continue
            }
            val op = Batch.read(bytes).ops.single() as Op.Set
            assertEquals("$key", cleared(full, key), op.change(full))
        }
    }

    @Test
    fun clearingASourceTakesThePictureAway() {
        val op = readOp(2, 1, PropKey.Source.tag) as Op.Set
        assertNull(op.change(Props(source = Source.Url("https://example.com/a.png"))).source)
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
        refuses(bytes(1, 1, 1, 2, 1, 99)) // A property to clear.
        refuses(bytes(1, 1, 1, 2, 1, 0)) // A title taken away.
        refuses(bytes(1, 1, 1, 1, 1, 4, 2)) // A flag that is neither.
        refuses(bytes(1, 1, 1, 1, 1, 3, 9)) // A role.
        refuses(bytes(1, 1, 1, 1, 1, 0, 1, 0xff)) // A text that is not UTF-8.
        refuses(bytes(1, 1, 1, 1, 1, 11, 0, 0xea, 0x0f, 2, 30)) // The thirtieth of February.
        refuses(bytes(1, 1, 1, 1, 1, 18, *double(1.0), *double(0.0))) // A span that ends before it starts.
        refuses(bytes(1, 1, 1, 1, 1, 19, 0xeb, 0x0f, 1, 1, 0xea, 0x0f, 12, 31)) // A period out of order.
        refuses(bytes(1, 1, 1, 1, 1, 21, 0, 0, 0, 0)) // Too many colour bytes.
        refuses(bytes(1, 1, 1, 1, 1, 15, 0x80, 0x80, 0x80, 0x80, 0x10)) // A badge out of u32.
        refuses(bytes(1, 1, 1, 1, 1, 74, *double(91.0), *double(0.0))) // A place off the earth.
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
    fun anIndexOrRevisionWithItsHighBitSetIsNotNegative() {
        val highIndex = intArrayOf(0x80, 0x80, 0x80, 0x80, 0x08) // 2^31
        val selected = Batch.read(bytes(1, 1, 1, 1, 1, 10, *highIndex)).ops.single() as Op.Set
        assertEquals(0x8000_0000L, selected.change(Props()).selected)
        val chosen = Batch.read(bytes(1, 1, 1, 1, 1, 23, 1, *highIndex)).ops.single() as Op.Set
        assertEquals(listOf(0x8000_0000L), chosen.change(Props()).chosen)

        val highRevision = intArrayOf(0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x01)
        assertEquals(1uL shl 63, Batch.read(bytes(1, *highRevision, 0)).sequence)
        val write = Batch.read(bytes(1, 1, 1, 1, 1, 7, 1, 'x'.code, *highRevision)).ops.single() as Op.Write
        assertEquals(1uL shl 63, write.revision)

        writes(Event.Selected(1, 0xffff_ffffL), 1, 4, 1, 0xff, 0xff, 0xff, 0xff, 0x0f)
        writes(Event.Chosen(7, listOf(0x8000_0000L)), 1, 10, 7, 1, *highIndex)
        writes(Event.TextEdited(1, "x", 1uL shl 63), 1, 1, 1, 1, 'x'.code, *highRevision)

        assertThrows(IllegalArgumentException::class.java) { Event.Selected(1, -1L) }
        assertThrows(IllegalArgumentException::class.java) { Event.Selected(1, 0x1_0000_0000L) }
        assertThrows(IllegalArgumentException::class.java) { Event.Chosen(1, listOf(-1L)) }
    }

    @Test
    fun refusesToWriteANumberThatIsNotFinite() {
        val nan = Numbers(1).also { it[0] = Double.NaN }
        assertThrows(IllegalArgumentException::class.java) { Event.Slid(1, Double.NaN).bytes() }
        assertThrows(IllegalArgumentException::class.java) { Event.Spanned(1, 0.0, Double.POSITIVE_INFINITY).bytes() }
        assertThrows(IllegalArgumentException::class.java) { Event.Reported(1, 2, listOf(WireValue.Packed(nan))).bytes() }
        assertThrows(IllegalArgumentException::class.java) { WireValue.Number(Double.NEGATIVE_INFINITY) }
    }

    @Test
    fun writesEveryEvent() {
        writes(Event.Activated(3), 1, 0, 3)
        writes(Event.Activated(-1), 1, 0, 0xff, 0xff, 0xff, 0xff, 0x0f)
        writes(Event.TextEdited(1, "è", 300uL), 1, 1, 1, 2, 0xc3, 0xa8, 0xac, 2)
        writes(Event.Toggled(1, true), 1, 2, 1, 1)
        writes(Event.Left(1), 1, 3, 1)
        writes(Event.Selected(1, 2L), 1, 4, 1, 2)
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
        writes(Event.Chosen(7, listOf(0L, 300L)), 1, 10, 7, 2, 0, 0xac, 2)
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

    private val neverCleared = setOf(
        PropKey.Title, PropKey.Role, PropKey.Enabled, PropKey.Purpose, PropKey.Text,
        PropKey.On, PropKey.Options, PropKey.Moment, PropKey.Range, PropKey.Component,
        PropKey.Data,
    )

    private fun fullProps() = Props(
        title = "Title",
        detail = "Detail",
        symbol = Symbol.Favorite,
        role = Role.Destructive,
        enabled = false,
        opens = true,
        purpose = Purpose.Email,
        on = true,
        options = listOf("One", "Two"),
        selected = 1L,
        moment = Moment.Day(LocalDate.of(2028, 2, 29)),
        range = -1.0..2.0,
        step = 0.5,
        amount = 0.5,
        source = Source.Url("https://example.com/a.png"),
        badge = 7L,
        refreshing = true,
        tip = "Tip",
        span = -0.5..0.5,
        period = Period(LocalDate.of(2026, 12, 31), LocalDate.of(2027, 1, 1)),
        marked = listOf(LocalDate.of(2026, 12, 31)),
        color = Rgb(0, 128, 255),
        font = "Georgia",
        chosen = listOf(0L, 2L),
        tokens = listOf("draft", "è"),
        address = "https://example.com/notes",
        hosts = listOf("example.com"),
        persistent = true,
        playing = true,
        coordinate = Coordinate(45.0703, 7.6869),
        drawing = DrawingData(byteArrayOf(0, 1, 2, 3), 7uL),
        request = AskRequest.CurrentLocation,
        component = "SeatingPlan",
        data = WireValue.Many(listOf(WireValue.Flag(true), WireValue.Text("a"))),
    )

    private fun payload(key: PropKey): IntArray = when (key) {
        PropKey.Title -> text("Title")
        PropKey.Detail -> text("Detail")
        PropKey.Symbol -> intArrayOf(Symbol.Favorite.ordinal)
        PropKey.Role -> intArrayOf(Role.Destructive.ordinal)
        PropKey.Enabled -> intArrayOf(0)
        PropKey.Opens -> intArrayOf(1)
        PropKey.Purpose -> intArrayOf(Purpose.Email.ordinal)
        PropKey.Text -> text("typed") + varint(5)
        PropKey.On -> intArrayOf(1)
        PropKey.Options -> varint(2) + text("One") + text("Two")
        PropKey.Selected -> varint(1)
        PropKey.Moment -> intArrayOf(0) + date(2028, 2, 29)
        PropKey.Range -> double(-1.0) + double(2.0) + intArrayOf(1) + double(0.5)
        PropKey.Amount -> double(0.5)
        PropKey.Source -> intArrayOf(1) + text("https://example.com/a.png")
        PropKey.Badge -> varint(7)
        PropKey.Refreshing -> intArrayOf(1)
        PropKey.Tip -> text("Tip")
        PropKey.Span -> double(-0.5) + double(0.5)
        PropKey.Period -> date(2026, 12, 31) + date(2027, 1, 1)
        PropKey.Marked -> varint(1) + date(2026, 12, 31)
        PropKey.Color -> intArrayOf(0, 128, 255)
        PropKey.Font -> text("Georgia")
        PropKey.Chosen -> varint(2) + varint(0) + varint(2)
        PropKey.Tokens -> varint(2) + text("draft") + text("è")
        PropKey.Request -> intArrayOf(15)
        PropKey.Address -> text("https://example.com/notes")
        PropKey.Hosts -> varint(1) + text("example.com")
        PropKey.Persistent -> intArrayOf(1)
        PropKey.Playing -> intArrayOf(1)
        PropKey.Coordinate -> double(45.0703) + double(7.6869)
        PropKey.Drawing -> varint(4) + intArrayOf(0, 1, 2, 3) + varint(7)
        PropKey.Component -> text("SeatingPlan")
        PropKey.Data -> intArrayOf(4) + varint(2) + intArrayOf(0, 1, 2) + text("a")
    }

    private fun cleared(full: Props, key: PropKey): Props = when (key) {
        PropKey.Detail -> full.copy(detail = null)
        PropKey.Symbol -> full.copy(symbol = null)
        PropKey.Opens -> full.copy(opens = false)
        PropKey.Selected -> full.copy(selected = null)
        PropKey.Amount -> full.copy(amount = 0.0)
        PropKey.Source -> full.copy(source = null)
        PropKey.Badge -> full.copy(badge = 0L)
        PropKey.Refreshing -> full.copy(refreshing = null)
        PropKey.Tip -> full.copy(tip = null)
        PropKey.Span -> full.copy(span = null)
        PropKey.Period -> full.copy(period = null)
        PropKey.Marked -> full.copy(marked = emptyList())
        PropKey.Color -> full.copy(color = null)
        PropKey.Font -> full.copy(font = "")
        PropKey.Chosen -> full.copy(chosen = emptyList())
        PropKey.Tokens -> full.copy(tokens = emptyList())
        PropKey.Request -> full.copy(request = null)
        PropKey.Address -> full.copy(address = null)
        PropKey.Hosts -> full.copy(hosts = emptyList())
        PropKey.Persistent -> full.copy(persistent = false)
        PropKey.Playing -> full.copy(playing = false)
        PropKey.Coordinate -> full.copy(coordinate = null)
        PropKey.Drawing -> full.copy(drawing = null)
        PropKey.Title, PropKey.Role, PropKey.Enabled, PropKey.Purpose, PropKey.Text,
        PropKey.On, PropKey.Options, PropKey.Moment, PropKey.Range, PropKey.Component,
        PropKey.Data -> error("$key cannot be cleared")
    }

    private fun readOp(op: Int, id: Int, key: Int, vararg payload: Int): Op =
        Batch.read(bytes(1, 1, 1, op, id, key, *payload)).ops.single()

    private fun varint(value: Int): IntArray {
        var rest = value
        val out = mutableListOf<Int>()
        while (rest ushr 7 != 0) {
            out += rest and 0x7f or 0x80
            rest = rest ushr 7
        }
        out += rest
        return out.toIntArray()
    }

    private fun text(value: String): IntArray {
        val encoded = value.encodeToByteArray()
        return varint(encoded.size) + IntArray(encoded.size) { encoded[it].toInt() and 0xff }
    }

    private fun date(year: Int, month: Int, day: Int): IntArray = varint(year) + intArrayOf(month, day)

    private fun writes(event: Event, vararg expected: Int) = assertArrayEquals(bytes(*expected), event.bytes())

    private fun refuses(batch: ByteArray) {
        assertThrows(WireError::class.java) { Batch.read(batch) }
    }

    private fun bytes(vararg values: Int) = ByteArray(values.size) { values[it].toByte() }

    private fun double(value: Double): IntArray =
        ByteBuffer.allocate(Double.SIZE_BYTES).order(ByteOrder.LITTLE_ENDIAN).putDouble(value).array()
            .map { it.toInt() and 0xff }.toIntArray()
}
