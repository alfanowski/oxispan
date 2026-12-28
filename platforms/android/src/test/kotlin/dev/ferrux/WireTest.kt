package dev.ferrux

import dev.ferrux.custom.Numbers
import dev.ferrux.custom.WireValue
import java.io.File
import java.time.LocalDate
import java.time.LocalDateTime
import java.time.LocalTime
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertThrows
import org.junit.Assert.fail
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
        assertEquals("3 notes", set.prop.applyTo(Props()).title)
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
    fun kindsKnowWhichAndroidHas() {
        assertEquals(false, Kind.LinkPreview.hasAndroidComponent)
        assertEquals(false, Kind.Drawing.hasAndroidComponent)
        assertEquals(true, Kind.Web.hasAndroidComponent)
        assertEquals(true, Kind.Video.hasAndroidComponent)
        assertEquals(true, Kind.Map.hasAndroidComponent)
        assertEquals(true, Kind.Pin.hasAndroidComponent)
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
    fun refusesPackedNumbersThatDoNotFit() {
        val data = intArrayOf(1, 1, 1, 1, 1, 91)
        refuses(bytes(*data, 3, 0xff, 0xff, 0xff, 0xff, 7)) // More numbers than there are bytes.
        refuses(bytes(*data, 3, 1, 0, 0, 0, 0, 0, 0, 0xf0, 0x7f)) // An infinite number.
    }

    @Test
    fun aClearGivesBackWhatANodeThatNeverHadItSays() {
        val full = fullProps()
        for (key in PropKey.entries.filter { it.clearable }) {
            val message = bytes(1, 1, 1, 2, 1, key.tag)
            val clear = Batch.read(message).ops.single() as Op.Clear
            assertEquals(key, clear.key)
            assertEquals(reset(full, key), key.cleared(full))
        }
    }

    @Test
    fun aClearInsideTheBatchThatCreatesTheNodeLeavesItAsNew() {
        val node = Batch.read(hexBytes("01010300010701010e00016102010e")).ops.single() as Op.Create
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
    fun refusesNumbersThatDoNotFit() {
        val huge = IntArray(9) { 0xff }
        refuses(bytes(1, *huge, 2, 0)) // A sequence of 65 bits.
        refuses(bytes(1, 1, 1, 4, 0x80, 0x80, 0x80, 0x80, 0x10)) // An id of 33 bits.
        refuses(bytes(1, 1, 1, 1, 1, 0, *huge, 1)) // A text longer than memory.
    }

    @Test
    fun aSequenceAboveLongIsNotNegative() {
        val high = intArrayOf(0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x01)
        assertEquals(1uL shl 63, Batch.read(bytes(1, *high, 0)).sequence)
    }

    @Test
    fun refusesToBuildAnIndexOutsideU32() {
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
    fun readsWritesAndRefusesEveryWireVector() {
        val lines = wireLines()
        val specimens = linkedMapOf<String, Event>()
        for (event in eventSpecimens()) {
            val meaning = showEvent(event)
            check(specimens.put(meaning, event) == null) { "two specimens print $meaning" }
        }
        val seen = mutableSetOf<String>()
        val failures = mutableListOf<String>()
        for (line in lines) {
            when (line.kind) {
                "read" -> try {
                    val printed = showBatch(Batch.read(hexBytes(line.hex)))
                    if (printed != line.meaning) {
                        failures += "line ${line.number}: read ${line.hex}\n  expected ${line.meaning}\n  actual   $printed"
                    }
                } catch (error: Exception) {
                    failures += "line ${line.number}: read ${line.hex} threw $error"
                }
                "write" -> {
                    val event = specimens[line.meaning]
                    if (event == null) {
                        failures += "line ${line.number}: no specimen for ${line.meaning}"
                    } else {
                        seen += line.meaning
                        val expected = hexBytes(line.hex)
                        val actual = event.bytes()
                        if (!expected.contentEquals(actual)) {
                            failures += "line ${line.number}: write ${line.hex}\n  expected ${line.meaning}\n  actual   ${hexOf(actual)} ${showEvent(event)}"
                        }
                    }
                }
                "refuse" -> try {
                    Batch.read(hexBytes(line.hex))
                    failures += "line ${line.number}: refuse ${line.hex} (${line.meaning}) was accepted"
                } catch (_: WireError) {
                } catch (error: Exception) {
                    failures += "line ${line.number}: refuse ${line.hex} (${line.meaning}) threw $error, not WireError"
                }
                else -> failures += "line ${line.number}: unknown kind ${line.kind}"
            }
        }
        for (meaning in specimens.keys) {
            if (meaning !in seen) failures += "no write line matches specimen $meaning"
        }
        if (failures.isNotEmpty()) fail(failures.joinToString("\n"))
    }

    private data class VectorLine(val number: Int, val kind: String, val hex: String, val meaning: String)

    private fun wireLines(): List<VectorLine> {
        val start = File(System.getProperty("user.dir") ?: ".").absoluteFile
        val file = generateSequence(start) { it.parentFile }
            .map { File(it, "crates/protocol/vectors/wire.txt") }
            .firstOrNull(File::isFile)
            ?: error("crates/protocol/vectors/wire.txt is not above $start")
        return file.readLines().mapIndexedNotNull { index, line ->
            if (line.isEmpty() || line.startsWith('#')) return@mapIndexedNotNull null
            val parts = line.split(' ', limit = 3)
            check(parts.size == 3) { "${file.name}:${index + 1}: malformed line: $line" }
            VectorLine(index + 1, parts[0], parts[1], parts[2])
        }
    }

    @OptIn(ExperimentalStdlibApi::class)
    private fun hexBytes(hex: String): ByteArray = hex.hexToByteArray()

    private fun hexOf(bytes: ByteArray): String =
        bytes.joinToString("") { (it.toInt() and 0xff).toString(16).padStart(2, '0') }

    private fun call(name: String, vararg fields: Pair<String, String>): String =
        if (fields.isEmpty()) name
        else "$name(${fields.joinToString(", ") { "${it.first}=${it.second}" }})"

    private fun one(name: String, field: String, value: String) = call(name, field to value)

    private fun withId(name: String, id: NodeId, vararg fields: Pair<String, String>) =
        call(name, *arrayOf("id" to showId(id), *fields))

    private fun quote(text: String): String = buildString {
        append('"')
        for (ch in text) {
            when (ch) {
                '"' -> append("\\\"")
                '\\' -> append("\\\\")
                '\n' -> append("\\n")
                '\r' -> append("\\r")
                '\t' -> append("\\t")
                else -> append(ch)
            }
        }
        append('"')
    }

    private fun showDouble(value: Double): String =
        "x" + value.toRawBits().toULong().toString(16).padStart(16, '0')

    private fun <T> showOption(value: T?, show: (T) -> String): String =
        value?.let(show) ?: "none"

    private fun <T> showList(items: List<T>, show: (T) -> String): String =
        "[${items.joinToString(", ", transform = show)}]"

    private fun showBytes(bytes: ByteArray): String =
        "[${bytes.joinToString(", ") { (it.toInt() and 0xff).toString() }}]"

    private fun showId(id: NodeId): String = id.toUInt().toString()

    private fun showDate(date: LocalDate) =
        call("Date", "year" to date.year.toString(), "month" to date.monthValue.toString(), "day" to date.dayOfMonth.toString())

    private fun showTime(time: LocalTime) = call("Time", "hour" to time.hour.toString(), "minute" to time.minute.toString())

    private fun showDateTime(datetime: LocalDateTime) =
        call("DateTime", "date" to showDate(datetime.toLocalDate()), "time" to showTime(datetime.toLocalTime()))

    private fun showMoment(moment: Moment): String = when (moment) {
        is Moment.Day -> showDate(moment.date)
        is Moment.Hour -> showTime(moment.time)
    }

    private fun showCoordinate(coordinate: Coordinate) =
        call("Coordinate", "latitude" to showDouble(coordinate.latitude), "longitude" to showDouble(coordinate.longitude))

    private fun showRange(range: ClosedFloatingPointRange<Double>, step: Double?) =
        call("Range", "min" to showDouble(range.start), "max" to showDouble(range.endInclusive), "step" to showOption(step, ::showDouble))

    private fun showSpan(from: Double, to: Double) =
        call("Span", "from" to showDouble(from), "to" to showDouble(to))

    private fun showColor(color: Rgb) =
        call("Color", "red" to color.red.toString(), "green" to color.green.toString(), "blue" to color.blue.toString())

    private fun showSource(source: Source): String = when (source) {
        is Source.Asset -> one("Asset", "name", quote(source.name))
        is Source.Url -> one("Url", "address", quote(source.address))
    }

    private fun showValue(value: WireValue): String = when (value) {
        is WireValue.Flag -> one("Flag", "flag", value.flag.toString())
        is WireValue.Number -> one("Number", "number", showDouble(value.number))
        is WireValue.Text -> one("Text", "text", quote(value.text))
        is WireValue.Packed -> one("Numbers", "numbers", showList((0 until value.numbers.size).map { value.numbers[it] }, ::showDouble))
        is WireValue.Many -> one("List", "values", showList(value.values, ::showValue))
    }

    private fun showFile(file: AskFile) =
        call("File", "path" to quote(file.path), "content_type" to quote(file.contentType), "name" to quote(file.name))

    private fun showContact(contact: AskContact) = call(
        "Contact", "identifier" to quote(contact.identifier), "name" to quote(contact.name),
        "phone_numbers" to showList(contact.phoneNumbers, ::quote), "addresses" to showList(contact.addresses, ::quote),
    )

    private fun showPlace(place: AskPlace) =
        call("Place", "name" to quote(place.name), "coordinate" to showCoordinate(place.coordinate))

    private fun showCredential(credential: AskCredential) = call(
        "Credential", "identifier" to quote(credential.identifier), "name" to showOption(credential.name, ::quote),
        "email" to showOption(credential.email, ::quote), "token" to showOption(credential.token, ::quote),
        "code" to showOption(credential.code, ::quote),
    )

    private fun showRequest(request: AskRequest): String = when (request) {
        is AskRequest.Share -> call("Share", "text" to showOption(request.text, ::quote), "address" to showOption(request.address, ::quote), "files" to showList(request.files, ::showFile))
        is AskRequest.Browse -> one("Browse", "address", quote(request.address))
        is AskRequest.PickMedia -> one("PickMedia", "limit", request.limit.toString())
        AskRequest.TakePhoto -> "TakePhoto"
        is AskRequest.PickFile -> one("PickFile", "multiple", request.multiple.toString())
        AskRequest.Scan -> "Scan"
        is AskRequest.ComposeMail -> call("ComposeMail", "to" to showList(request.to, ::quote), "subject" to showOption(request.subject, ::quote), "body" to showOption(request.body, ::quote))
        is AskRequest.ComposeMessage -> call("ComposeMessage", "to" to showList(request.to, ::quote), "body" to showOption(request.body, ::quote))
        AskRequest.PickContact -> "PickContact"
        is AskRequest.ShowContact -> one("ShowContact", "contact", showContact(request.contact))
        is AskRequest.AddEvent -> call("AddEvent", "title" to quote(request.title), "start" to showDateTime(request.start), "end" to showDateTime(request.end), "notes" to showOption(request.notes, ::quote))
        is AskRequest.Preview -> one("Preview", "files", showList(request.files, ::showFile))
        is AskRequest.SignIn -> one("SignIn", "nonce", quote(request.nonce))
        is AskRequest.AddPass -> one("AddPass", "file", showFile(request.file))
        is AskRequest.Define -> one("Define", "term", quote(request.term))
        AskRequest.CurrentLocation -> "CurrentLocation"
        is AskRequest.EditVideo -> one("EditVideo", "file", showFile(request.file))
        is AskRequest.ShowPlace -> one("ShowPlace", "place", showPlace(request.place))
        is AskRequest.LookAround -> one("LookAround", "place", showPlace(request.place))
    }

    private fun showAnswer(answer: AskAnswer): String = when (answer) {
        AskAnswer.Nothing -> "Nothing"
        is AskAnswer.Files -> one("Files", "files", showList(answer.files, ::showFile))
        is AskAnswer.Contact -> one("Contact", "contact", showContact(answer.contact))
        is AskAnswer.Place -> one("Place", "place", showPlace(answer.place))
        is AskAnswer.Credential -> one("Credential", "credential", showCredential(answer.credential))
        AskAnswer.Cancelled -> "Cancelled"
        is AskAnswer.Refused -> one("Refused", "refusal", answer.refusal.name)
        is AskAnswer.File -> one("File", "file", showFile(answer.file))
    }

    private fun showProp(key: PropKey, props: Props, write: Op.Write? = null): String = when (key) {
        PropKey.Title -> one("Title", "text", quote(props.title))
        PropKey.Detail -> one("Detail", "text", quote(requireNotNull(props.detail)))
        PropKey.Symbol -> one("Symbol", "symbol", requireNotNull(props.symbol).name)
        PropKey.Role -> one("Role", "role", props.role.name)
        PropKey.Enabled -> one("Enabled", "enabled", props.enabled.toString())
        PropKey.Opens -> one("Opens", "opens", props.opens.toString())
        PropKey.Purpose -> one("Purpose", "purpose", props.purpose.name)
        PropKey.Text -> call(
            "Text", "value" to quote(requireNotNull(write).text), "revision" to write.revision.toString(),
        )
        PropKey.On -> one("On", "on", requireNotNull(props.on).toString())
        PropKey.Options -> one("Options", "options", showList(props.options, ::quote))
        PropKey.Selected -> one("Selected", "index", requireNotNull(props.selected).toString())
        PropKey.Moment -> one("Moment", "moment", showMoment(requireNotNull(props.moment)))
        PropKey.Range -> showRange(props.range, props.step)
        PropKey.Amount -> one("Amount", "amount", showDouble(props.amount))
        PropKey.Source -> one("Source", "source", showSource(requireNotNull(props.source)))
        PropKey.Badge -> one("Badge", "count", props.badge.toString())
        PropKey.Refreshing -> one("Refreshing", "refreshing", requireNotNull(props.refreshing).toString())
        PropKey.Tip -> one("Tip", "text", quote(requireNotNull(props.tip)))
        PropKey.Span -> requireNotNull(props.span).let { showSpan(it.start, it.endInclusive) }
        PropKey.Period -> requireNotNull(props.period).let {
            call("Period", "from" to showDate(it.from), "to" to showDate(it.to))
        }
        PropKey.Marked -> one("Marked", "days", showList(props.marked, ::showDate))
        PropKey.Color -> showColor(requireNotNull(props.color))
        PropKey.Font -> one("Font", "family", quote(props.font))
        PropKey.Chosen -> one("Chosen", "indexes", showList(props.chosen) { it.toString() })
        PropKey.Tokens -> one("Tokens", "tokens", showList(props.tokens, ::quote))
        PropKey.Request -> one("Request", "request", showRequest(requireNotNull(props.request)))
        PropKey.Address -> one("Address", "address", quote(requireNotNull(props.address)))
        PropKey.Hosts -> one("Hosts", "hosts", showList(props.hosts, ::quote))
        PropKey.Persistent -> one("Persistent", "persistent", props.persistent.toString())
        PropKey.Playing -> one("Playing", "playing", props.playing.toString())
        PropKey.Coordinate -> showCoordinate(requireNotNull(props.coordinate))
        PropKey.Drawing -> requireNotNull(props.drawing).let {
            call("Drawing", "value" to showBytes(it.bytes), "revision" to it.revision.toString())
        }
        PropKey.Component -> one("Component", "name", quote(props.component))
        PropKey.Data -> one("Data", "value", showValue(props.data))
    }

    private fun keyOf(prop: Prop): PropKey = when (prop) {
        is Prop.Title -> PropKey.Title
        is Prop.Detail -> PropKey.Detail
        is Prop.Symbol -> PropKey.Symbol
        is Prop.Role -> PropKey.Role
        is Prop.Enabled -> PropKey.Enabled
        is Prop.Opens -> PropKey.Opens
        is Prop.Purpose -> PropKey.Purpose
        is Prop.On -> PropKey.On
        is Prop.Options -> PropKey.Options
        is Prop.Selected -> PropKey.Selected
        is Prop.Moment -> PropKey.Moment
        is Prop.Range -> PropKey.Range
        is Prop.Amount -> PropKey.Amount
        is Prop.Source -> PropKey.Source
        is Prop.Badge -> PropKey.Badge
        is Prop.Refreshing -> PropKey.Refreshing
        is Prop.Tip -> PropKey.Tip
        is Prop.Span -> PropKey.Span
        is Prop.Period -> PropKey.Period
        is Prop.Marked -> PropKey.Marked
        is Prop.Color -> PropKey.Color
        is Prop.Font -> PropKey.Font
        is Prop.Chosen -> PropKey.Chosen
        is Prop.Tokens -> PropKey.Tokens
        is Prop.Request -> PropKey.Request
        is Prop.Address -> PropKey.Address
        is Prop.Hosts -> PropKey.Hosts
        is Prop.Persistent -> PropKey.Persistent
        is Prop.Playing -> PropKey.Playing
        is Prop.Coordinate -> PropKey.Coordinate
        is Prop.Drawing -> PropKey.Drawing
        is Prop.Component -> PropKey.Component
        is Prop.Data -> PropKey.Data
    }

    /** Applies [prop] to both a blank and a full state, checks the rest is untouched and prints the field from there. */
    private fun showSet(prop: Prop): String {
        val key = keyOf(prop)
        val starts = listOf(Props(), fullProps())
        val applied = starts.map(prop::applyTo)
        check(applied[0] != starts[0] || applied[1] != starts[1]) { "$key changed nothing" }
        for (index in starts.indices) {
            assertEquals("$key changed another field", reset(starts[index], key), reset(applied[index], key))
        }
        val printed = applied.map { showProp(key, it) }
        assertEquals(printed[0], printed[1])
        return printed[0]
    }

    private fun showOp(op: Op): String = when (op) {
        is Op.Create -> withId("Create", op.id, "kind" to op.kind.name)
        is Op.Set -> withId("Set", op.id, "prop" to showSet(op.prop))
        is Op.Clear -> withId("Clear", op.id, "key" to op.key.name)
        is Op.Write -> withId("Set", op.id, "prop" to showProp(PropKey.Text, Props(), op))
        is Op.Place -> call("Place", "parent" to showId(op.parent), "child" to showId(op.child), "after" to showOption(op.after, ::showId))
        is Op.Remove -> withId("Remove", op.id)
    }

    private fun showBatch(batch: Batch): String =
        call("Batch", "sequence" to batch.sequence.toString(), "ops" to showList(batch.ops, ::showOp))

    private fun showEvent(event: Event): String = when (event) {
        is Event.Activated -> withId("Activated", event.id)
        is Event.TextEdited -> withId("TextEdited", event.id, "text" to quote(event.text), "revision" to event.revision.toString())
        is Event.Toggled -> withId("Toggled", event.id, "on" to event.on.toString())
        is Event.Left -> withId("Left", event.id)
        is Event.Selected -> withId("Selected", event.id, "index" to event.index.toString())
        is Event.Picked -> withId("Picked", event.id, "moment" to showMoment(event.moment))
        is Event.Slid -> withId("Slid", event.id, "amount" to showDouble(event.amount))
        is Event.Refreshed -> withId("Refreshed", event.id)
        is Event.Spanned -> withId("Spanned", event.id, "span" to showSpan(event.from, event.to))
        is Event.PeriodPicked -> withId("PeriodPicked", event.id, "from" to showDate(event.from), "to" to showDate(event.to))
        is Event.Chosen -> withId("Chosen", event.id, "indexes" to showList(event.indexes) { it.toString() })
        is Event.TokensEdited -> withId("TokensEdited", event.id, "tokens" to showList(event.tokens, ::quote))
        is Event.ColorPicked -> withId("ColorPicked", event.id, "color" to showColor(event.color))
        is Event.FontPicked -> withId("FontPicked", event.id, "family" to quote(event.family))
        is Event.Pasted -> withId("Pasted", event.id, "text" to quote(event.text))
        is Event.Answered -> withId("Answered", event.id, "answer" to showAnswer(event.answer))
        is Event.Navigated -> withId("Navigated", event.id, "address" to quote(event.address))
        is Event.Played -> withId("Played", event.id, "playing" to event.playing.toString())
        is Event.Drawn -> withId("Drawn", event.id, "drawing" to showBytes(event.drawing), "revision" to event.revision.toString())
        is Event.Reported -> withId("Reported", event.id, "event" to event.event.toString(), "values" to showList(event.values, ::showValue))
    }

    private fun label(text: String) = "$text è \"quoted\"\nline"

    private fun file(prefix: String) = AskFile(label("$prefix path"), label("$prefix type"), label("$prefix name"))

    private fun eventSpecimens(): List<Event> {
        val id = 7
        val contact = AskContact(
            label("contact identifier"), label("contact name"),
            listOf(label("phone one"), label("phone two")), listOf(label("address one"), label("address two")),
        )
        val place = AskPlace(label("place name"), Coordinate(45.125, 9.5))
        val credential = AskCredential(
            label("credential identifier"), label("credential name"),
            null, label("credential token"), label("credential code"),
        )
        return listOf(
            Event.Activated(id),
            Event.TextEdited(id, label("edited text"), (1uL shl 63) + 5uL),
            Event.Toggled(id, true),
            Event.Toggled(id, false),
            Event.Left(id),
            Event.Selected(id, 0x8000_0003L),
            Event.Picked(id, Moment.Day(LocalDate.of(2028, 2, 29))),
            Event.Picked(id, Moment.Hour(LocalTime.of(23, 59))),
            Event.Slid(id, -0.5),
            Event.Refreshed(id),
            Event.Spanned(id, 0.25, 0.75),
            Event.PeriodPicked(id, LocalDate.of(2026, 12, 31), LocalDate.of(2027, 1, 9)),
            Event.Chosen(id, listOf(2L, 300L, 0x8000_0004L)),
            Event.Chosen(id, emptyList()),
            Event.TokensEdited(id, listOf(label("token first"), label("token second"))),
            Event.ColorPicked(id, Rgb(18, 52, 86)),
            Event.FontPicked(id, label("font family")),
            Event.Pasted(id, label("pasted text")),
            Event.Answered(id, AskAnswer.Nothing),
            Event.Answered(id, AskAnswer.Files(listOf(file("first answer"), file("second answer")))),
            Event.Answered(id, AskAnswer.Files(emptyList())),
            Event.Answered(id, AskAnswer.Contact(contact)),
            Event.Answered(id, AskAnswer.Contact(contact.copy(phoneNumbers = emptyList(), addresses = emptyList()))),
            Event.Answered(id, AskAnswer.Place(place)),
            Event.Answered(id, AskAnswer.Credential(credential)),
            Event.Answered(id, AskAnswer.Credential(AskCredential(credential.identifier, null, label("someone@mail.example"), null, null))),
            Event.Answered(id, AskAnswer.Cancelled),
            Event.Answered(id, AskAnswer.Refused(Refusal.Denied)),
            Event.Answered(id, AskAnswer.Refused(Refusal.Unavailable)),
            Event.Answered(id, AskAnswer.Refused(Refusal.Failed)),
            Event.Answered(id, AskAnswer.File(file("one answer"))),
            Event.Navigated(id, label("https://navigated.example")),
            Event.Played(id, true),
            Event.Played(id, false),
            Event.Drawn(id, byteArrayOf(4, 5, 6, 8), 9uL),
            Event.Reported(
                id, 3,
                listOf(
                    WireValue.Flag(true), WireValue.Number(3.5), WireValue.Text(label("reported text")),
                    WireValue.Packed(numbers(4.5, -5.75)), WireValue.Many(listOf(WireValue.Number(9.25))),
                ),
            ),
        )
    }

    private fun numbers(vararg values: Double): Numbers =
        Numbers(values.size).also { numbers -> values.forEachIndexed { index, value -> numbers[index] = value } }

    /** Every field of [Props] holds a value other than the one [Props] starts with. */
    private fun fullProps() = Props(
        title = "Title", detail = "Detail", symbol = Symbol.Favorite, role = Role.Destructive,
        enabled = false, opens = true, purpose = Purpose.Email, on = true,
        options = listOf("One", "Two"), selected = 1L, moment = Moment.Day(LocalDate.of(2028, 2, 29)),
        range = -1.0..2.0, step = 0.5, amount = 0.5, source = Source.Url("https://example.com/a.png"),
        badge = 7L, refreshing = true, tip = "Tip", span = -0.5..0.5,
        period = Period(LocalDate.of(2026, 12, 31), LocalDate.of(2027, 1, 1)),
        marked = listOf(LocalDate.of(2026, 12, 31)), color = Rgb(0, 128, 255), font = "Georgia",
        chosen = listOf(0L, 2L), tokens = listOf("draft", "è"), address = "https://example.com/notes",
        hosts = listOf("example.com"), persistent = true, playing = true, coordinate = Coordinate(45.0703, 7.6869),
        drawing = DrawingData(byteArrayOf(0, 1, 2, 3), 7uL), request = AskRequest.CurrentLocation,
        component = "SeatingPlan", data = WireValue.Many(listOf(WireValue.Flag(true), WireValue.Text("a"))),
    )

    /** [props] with the one field [key] names returned to what a fresh [Props] says. */
    private fun reset(props: Props, key: PropKey): Props {
        val blank = Props()
        return when (key) {
            PropKey.Title -> props.copy(title = blank.title)
            PropKey.Detail -> props.copy(detail = blank.detail)
            PropKey.Symbol -> props.copy(symbol = blank.symbol)
            PropKey.Role -> props.copy(role = blank.role)
            PropKey.Enabled -> props.copy(enabled = blank.enabled)
            PropKey.Opens -> props.copy(opens = blank.opens)
            PropKey.Purpose -> props.copy(purpose = blank.purpose)
            PropKey.Text -> error("a field's text is not in Props")
            PropKey.On -> props.copy(on = blank.on)
            PropKey.Options -> props.copy(options = blank.options)
            PropKey.Selected -> props.copy(selected = blank.selected)
            PropKey.Moment -> props.copy(moment = blank.moment)
            PropKey.Range -> props.copy(range = blank.range, step = blank.step)
            PropKey.Amount -> props.copy(amount = blank.amount)
            PropKey.Source -> props.copy(source = blank.source)
            PropKey.Badge -> props.copy(badge = blank.badge)
            PropKey.Refreshing -> props.copy(refreshing = blank.refreshing)
            PropKey.Tip -> props.copy(tip = blank.tip)
            PropKey.Span -> props.copy(span = blank.span)
            PropKey.Period -> props.copy(period = blank.period)
            PropKey.Marked -> props.copy(marked = blank.marked)
            PropKey.Color -> props.copy(color = blank.color)
            PropKey.Font -> props.copy(font = blank.font)
            PropKey.Chosen -> props.copy(chosen = blank.chosen)
            PropKey.Tokens -> props.copy(tokens = blank.tokens)
            PropKey.Request -> props.copy(request = blank.request)
            PropKey.Address -> props.copy(address = blank.address)
            PropKey.Hosts -> props.copy(hosts = blank.hosts)
            PropKey.Persistent -> props.copy(persistent = blank.persistent)
            PropKey.Playing -> props.copy(playing = blank.playing)
            PropKey.Coordinate -> props.copy(coordinate = blank.coordinate)
            PropKey.Drawing -> props.copy(drawing = blank.drawing)
            PropKey.Component -> props.copy(component = blank.component)
            PropKey.Data -> props.copy(data = blank.data)
        }
    }

    private fun refuses(batch: ByteArray) {
        assertThrows(WireError::class.java) { Batch.read(batch) }
    }

    private fun bytes(vararg values: Int) = ByteArray(values.size) { values[it].toByte() }
}
