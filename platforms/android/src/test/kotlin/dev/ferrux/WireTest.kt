package dev.ferrux

import dev.ferrux.custom.Numbers
import dev.ferrux.custom.WireValue
import java.io.File
import java.nio.ByteBuffer
import java.nio.ByteOrder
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
    fun refusesDataThatIsNone() {
        val data = intArrayOf(1, 1, 1, 1, 1, 91)
        val deepest = IntArray(32) { if (it % 2 == 0) 4 else 1 }
        assertEquals(1, Batch.read(bytes(*data, *deepest, 0, 1)).ops.size)
        refuses(bytes(*data, *deepest, 4, 1, 0, 1)) // One list too many.
        val seventeenEmptyLists = IntArray(34) { if (it % 2 == 0) 4 else if (it < 32) 1 else 0 }
        refuses(bytes(*data, *seventeenEmptyLists)) // The seventeenth list is refused even when empty.
        refuses(bytes(*data, 5)) // A value.
        refuses(bytes(*data, 3, 0xff, 0xff, 0xff, 0xff, 7)) // More numbers than there are bytes.
        refuses(bytes(*data, 3, 1, 0, 0, 0, 0, 0, 0, 0xf0, 0x7f)) // An infinite number.
    }

    @Test
    fun anOverlongIntegerIsRefused() {
        refuses(bytes(1, 0x80, 0x00, 0x00)) // Sequence 0 written in two bytes.
    }

    @Test
    fun aClearGivesBackWhatANodeThatNeverHadItSays() {
        val full = fullProps()
        for (key in PropKey.entries) {
            val message = bytes(1, 1, 1, 2, 1, key.tag)
            if (!key.clearable) {
                refuses(message)
                continue
            }
            val clear = Batch.read(message).ops.single() as Op.Clear
            assertEquals(key, clear.key)
            assertEquals("$key", cleared(full, key), key.cleared(full))
        }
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

    private fun hexBytes(hex: String): ByteArray {
        check(hex.length % 2 == 0) { "hex has whole bytes: $hex" }
        return ByteArray(hex.length / 2) { hex.substring(it * 2, it * 2 + 2).toInt(16).toByte() }
    }

    private fun hexOf(bytes: ByteArray): String =
        bytes.joinToString("") { (it.toInt() and 0xff).toString(16).padStart(2, '0') }

    private fun showKind(kind: Kind): String = when (kind) {
        Kind.App -> "App"
        Kind.Tabs -> "Tabs"
        Kind.Stack -> "Stack"
        Kind.Page -> "Page"
        Kind.Sheet -> "Sheet"
        Kind.Section -> "Section"
        Kind.List -> "List"
        Kind.Row -> "Row"
        Kind.Text -> "Text"
        Kind.Image -> "Image"
        Kind.Field -> "Field"
        Kind.Toggle -> "Toggle"
        Kind.Choice -> "Choice"
        Kind.DatePicker -> "DatePicker"
        Kind.Slider -> "Slider"
        Kind.Action -> "Action"
        Kind.Menu -> "Menu"
        Kind.Confirm -> "Confirm"
        Kind.Loading -> "Loading"
        Kind.Empty -> "Empty"
        Kind.Failed -> "Failed"
        Kind.Elsewhere -> "Elsewhere"
        Kind.Grid -> "Grid"
        Kind.Carousel -> "Carousel"
        Kind.Pages -> "Pages"
        Kind.Split -> "Split"
        Kind.Editor -> "Editor"
        Kind.Search -> "Search"
        Kind.Stepper -> "Stepper"
        Kind.RangeSlider -> "RangeSlider"
        Kind.DateRange -> "DateRange"
        Kind.Calendar -> "Calendar"
        Kind.ColorPicker -> "ColorPicker"
        Kind.FontPicker -> "FontPicker"
        Kind.Filters -> "Filters"
        Kind.Tokens -> "Tokens"
        Kind.Progress -> "Progress"
        Kind.Notice -> "Notice"
        Kind.Paste -> "Paste"
        Kind.Web -> "Web"
        Kind.Video -> "Video"
        Kind.Map -> "Map"
        Kind.LinkPreview -> "LinkPreview"
        Kind.Drawing -> "Drawing"
        Kind.Pin -> "Pin"
        Kind.Ask -> "Ask"
        Kind.Custom -> "Custom"
    }

    private fun showSymbol(symbol: Symbol): String = when (symbol) {
        Symbol.Add -> "Add"
        Symbol.Edit -> "Edit"
        Symbol.Delete -> "Delete"
        Symbol.Search -> "Search"
        Symbol.Share -> "Share"
        Symbol.Settings -> "Settings"
        Symbol.Person -> "Person"
        Symbol.Retry -> "Retry"
        Symbol.Home -> "Home"
        Symbol.Document -> "Document"
        Symbol.Calendar -> "Calendar"
        Symbol.Favorite -> "Favorite"
        Symbol.Notifications -> "Notifications"
        Symbol.Camera -> "Camera"
        Symbol.More -> "More"
        Symbol.Done -> "Done"
        Symbol.Info -> "Info"
        Symbol.Download -> "Download"
        Symbol.Link -> "Link"
        Symbol.Location -> "Location"
    }

    private fun showRole(role: Role): String = when (role) {
        Role.Primary -> "Primary"
        Role.Secondary -> "Secondary"
        Role.Destructive -> "Destructive"
    }

    private fun showPurpose(purpose: Purpose): String = when (purpose) {
        Purpose.Plain -> "Plain"
        Purpose.Email -> "Email"
        Purpose.Password -> "Password"
        Purpose.OneTimeCode -> "OneTimeCode"
        Purpose.Number -> "Number"
        Purpose.Search -> "Search"
    }

    private fun showRefusal(refusal: Refusal): String = when (refusal) {
        Refusal.Denied -> "Denied"
        Refusal.Unavailable -> "Unavailable"
        Refusal.Failed -> "Failed"
    }

    private fun showPropKey(key: PropKey): String = when (key) {
        PropKey.Title -> "Title"
        PropKey.Detail -> "Detail"
        PropKey.Symbol -> "Symbol"
        PropKey.Role -> "Role"
        PropKey.Enabled -> "Enabled"
        PropKey.Opens -> "Opens"
        PropKey.Purpose -> "Purpose"
        PropKey.Text -> "Text"
        PropKey.On -> "On"
        PropKey.Options -> "Options"
        PropKey.Selected -> "Selected"
        PropKey.Moment -> "Moment"
        PropKey.Range -> "Range"
        PropKey.Amount -> "Amount"
        PropKey.Source -> "Source"
        PropKey.Badge -> "Badge"
        PropKey.Refreshing -> "Refreshing"
        PropKey.Tip -> "Tip"
        PropKey.Span -> "Span"
        PropKey.Period -> "Period"
        PropKey.Marked -> "Marked"
        PropKey.Color -> "Color"
        PropKey.Font -> "Font"
        PropKey.Chosen -> "Chosen"
        PropKey.Tokens -> "Tokens"
        PropKey.Request -> "Request"
        PropKey.Address -> "Address"
        PropKey.Hosts -> "Hosts"
        PropKey.Persistent -> "Persistent"
        PropKey.Playing -> "Playing"
        PropKey.Coordinate -> "Coordinate"
        PropKey.Drawing -> "Drawing"
        PropKey.Component -> "Component"
        PropKey.Data -> "Data"
    }

    private fun call(name: String, vararg fields: Pair<String, String>): String =
        if (fields.isEmpty()) name
        else "$name(${fields.joinToString(", ") { "${it.first}=${it.second}" }})"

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

    private fun showDate(date: LocalDate): String = call(
        "Date",
        "year" to date.year.toString(),
        "month" to date.monthValue.toString(),
        "day" to date.dayOfMonth.toString(),
    )

    private fun showTime(time: LocalTime): String = call(
        "Time",
        "hour" to time.hour.toString(),
        "minute" to time.minute.toString(),
    )

    private fun showDateTime(datetime: LocalDateTime): String = call(
        "DateTime",
        "date" to showDate(datetime.toLocalDate()),
        "time" to showTime(datetime.toLocalTime()),
    )

    private fun showMoment(moment: Moment): String = when (moment) {
        is Moment.Day -> showDate(moment.date)
        is Moment.Hour -> showTime(moment.time)
    }

    private fun showCoordinate(coordinate: Coordinate): String = call(
        "Coordinate",
        "latitude" to showDouble(coordinate.latitude),
        "longitude" to showDouble(coordinate.longitude),
    )

    private fun showRange(range: ClosedFloatingPointRange<Double>, step: Double?): String = call(
        "Range",
        "min" to showDouble(range.start),
        "max" to showDouble(range.endInclusive),
        "step" to showOption(step, ::showDouble),
    )

    private fun showSpan(from: Double, to: Double): String = call(
        "Span",
        "from" to showDouble(from),
        "to" to showDouble(to),
    )

    private fun showColor(color: Rgb): String = call(
        "Color",
        "red" to color.red.toString(),
        "green" to color.green.toString(),
        "blue" to color.blue.toString(),
    )

    private fun showSource(source: Source): String = when (source) {
        is Source.Asset -> call("Asset", "name" to quote(source.name))
        is Source.Url -> call("Url", "address" to quote(source.address))
    }

    private fun showValue(value: WireValue): String = when (value) {
        is WireValue.Flag -> call("Flag", "flag" to value.flag.toString())
        is WireValue.Number -> call("Number", "number" to showDouble(value.number))
        is WireValue.Text -> call("Text", "text" to quote(value.text))
        is WireValue.Packed -> call(
            "Numbers",
            "numbers" to showList((0 until value.numbers.size).map { value.numbers[it] }, ::showDouble),
        )
        is WireValue.Many -> call("List", "values" to showList(value.values, ::showValue))
    }

    private fun showFile(file: AskFile): String = call(
        "File",
        "path" to quote(file.path),
        "content_type" to quote(file.contentType),
        "name" to quote(file.name),
    )

    private fun showContact(contact: AskContact): String = call(
        "Contact",
        "identifier" to quote(contact.identifier),
        "name" to quote(contact.name),
        "phone_numbers" to showList(contact.phoneNumbers, ::quote),
        "addresses" to showList(contact.addresses, ::quote),
    )

    private fun showPlace(place: AskPlace): String = call(
        "Place",
        "name" to quote(place.name),
        "coordinate" to showCoordinate(place.coordinate),
    )

    private fun showCredential(credential: AskCredential): String = call(
        "Credential",
        "identifier" to quote(credential.identifier),
        "name" to showOption(credential.name, ::quote),
        "email" to showOption(credential.email, ::quote),
        "token" to showOption(credential.token, ::quote),
        "code" to showOption(credential.code, ::quote),
    )

    private fun showRequest(request: AskRequest): String = when (request) {
        is AskRequest.Share -> call(
            "Share",
            "text" to showOption(request.text, ::quote),
            "address" to showOption(request.address, ::quote),
            "files" to showList(request.files, ::showFile),
        )
        is AskRequest.Browse -> call("Browse", "address" to quote(request.address))
        is AskRequest.PickMedia -> call("PickMedia", "limit" to request.limit.toString())
        AskRequest.TakePhoto -> call("TakePhoto")
        is AskRequest.PickFile -> call("PickFile", "multiple" to request.multiple.toString())
        AskRequest.Scan -> call("Scan")
        is AskRequest.ComposeMail -> call(
            "ComposeMail",
            "to" to showList(request.to, ::quote),
            "subject" to showOption(request.subject, ::quote),
            "body" to showOption(request.body, ::quote),
        )
        is AskRequest.ComposeMessage -> call(
            "ComposeMessage",
            "to" to showList(request.to, ::quote),
            "body" to showOption(request.body, ::quote),
        )
        AskRequest.PickContact -> call("PickContact")
        is AskRequest.ShowContact -> call("ShowContact", "contact" to showContact(request.contact))
        is AskRequest.AddEvent -> call(
            "AddEvent",
            "title" to quote(request.title),
            "start" to showDateTime(request.start),
            "end" to showDateTime(request.end),
            "notes" to showOption(request.notes, ::quote),
        )
        is AskRequest.Preview -> call("Preview", "files" to showList(request.files, ::showFile))
        is AskRequest.SignIn -> call("SignIn", "nonce" to quote(request.nonce))
        is AskRequest.AddPass -> call("AddPass", "file" to showFile(request.file))
        is AskRequest.Define -> call("Define", "term" to quote(request.term))
        AskRequest.CurrentLocation -> call("CurrentLocation")
        is AskRequest.EditVideo -> call("EditVideo", "file" to showFile(request.file))
        is AskRequest.ShowPlace -> call("ShowPlace", "place" to showPlace(request.place))
        is AskRequest.LookAround -> call("LookAround", "place" to showPlace(request.place))
    }

    private fun showAnswer(answer: AskAnswer): String = when (answer) {
        AskAnswer.Nothing -> call("Nothing")
        is AskAnswer.Files -> call("Files", "files" to showList(answer.files, ::showFile))
        is AskAnswer.Contact -> call("Contact", "contact" to showContact(answer.contact))
        is AskAnswer.Place -> call("Place", "place" to showPlace(answer.place))
        is AskAnswer.Credential -> call("Credential", "credential" to showCredential(answer.credential))
        AskAnswer.Cancelled -> call("Cancelled")
        is AskAnswer.Refused -> call("Refused", "refusal" to showRefusal(answer.refusal))
        is AskAnswer.File -> call("File", "file" to showFile(answer.file))
    }

    private fun showProp(prop: Prop): String = when (prop) {
        is Prop.Title -> call("Title", "text" to quote(prop.text))
        is Prop.Detail -> call("Detail", "text" to quote(prop.text))
        is Prop.Symbol -> call("Symbol", "symbol" to showSymbol(prop.symbol))
        is Prop.Role -> call("Role", "role" to showRole(prop.role))
        is Prop.Enabled -> call("Enabled", "enabled" to prop.enabled.toString())
        is Prop.Opens -> call("Opens", "opens" to prop.opens.toString())
        is Prop.Purpose -> call("Purpose", "purpose" to showPurpose(prop.purpose))
        is Prop.On -> call("On", "on" to prop.on.toString())
        is Prop.Options -> call("Options", "options" to showList(prop.options, ::quote))
        is Prop.Selected -> call("Selected", "index" to prop.index.toString())
        is Prop.Moment -> call("Moment", "moment" to showMoment(prop.moment))
        is Prop.Range -> showRange(prop.range, prop.step)
        is Prop.Amount -> call("Amount", "amount" to showDouble(prop.amount))
        is Prop.Source -> call("Source", "source" to showSource(prop.source))
        is Prop.Badge -> call("Badge", "count" to prop.count.toString())
        is Prop.Refreshing -> call("Refreshing", "refreshing" to prop.refreshing.toString())
        is Prop.Tip -> call("Tip", "text" to quote(prop.text))
        is Prop.Span -> showSpan(prop.span.start, prop.span.endInclusive)
        is Prop.Period -> call(
            "Period",
            "from" to showDate(prop.period.from),
            "to" to showDate(prop.period.to),
        )
        is Prop.Marked -> call("Marked", "days" to showList(prop.days, ::showDate))
        is Prop.Color -> showColor(prop.color)
        is Prop.Font -> call("Font", "family" to quote(prop.family))
        is Prop.Chosen -> call("Chosen", "indexes" to showList(prop.indexes) { it.toString() })
        is Prop.Tokens -> call("Tokens", "tokens" to showList(prop.tokens, ::quote))
        is Prop.Request -> call("Request", "request" to showRequest(prop.request))
        is Prop.Address -> call("Address", "address" to quote(prop.address))
        is Prop.Hosts -> call("Hosts", "hosts" to showList(prop.hosts, ::quote))
        is Prop.Persistent -> call("Persistent", "persistent" to prop.persistent.toString())
        is Prop.Playing -> call("Playing", "playing" to prop.playing.toString())
        is Prop.Coordinate -> showCoordinate(prop.coordinate)
        is Prop.Drawing -> call(
            "Drawing",
            "value" to showBytes(prop.drawing.bytes),
            "revision" to prop.drawing.revision.toString(),
        )
        is Prop.Component -> call("Component", "name" to quote(prop.name))
        is Prop.Data -> call("Data", "value" to showValue(prop.value))
    }

    private fun showOp(op: Op): String = when (op) {
        is Op.Create -> call("Create", "id" to showId(op.id), "kind" to showKind(op.kind))
        is Op.Set -> call("Set", "id" to showId(op.id), "prop" to showProp(op.prop))
        is Op.Clear -> call("Clear", "id" to showId(op.id), "key" to showPropKey(op.key))
        is Op.Write -> call(
            "Set",
            "id" to showId(op.id),
            "prop" to call(
                "Text",
                "value" to quote(op.text),
                "revision" to op.revision.toString(),
            ),
        )
        is Op.Place -> call(
            "Place",
            "parent" to showId(op.parent),
            "child" to showId(op.child),
            "after" to showOption(op.after, ::showId),
        )
        is Op.Remove -> call("Remove", "id" to showId(op.id))
    }

    private fun showBatch(batch: Batch): String = call(
        "Batch",
        "sequence" to batch.sequence.toString(),
        "ops" to showList(batch.ops, ::showOp),
    )

    private fun showEvent(event: Event): String = when (event) {
        is Event.Activated -> call("Activated", "id" to showId(event.id))
        is Event.TextEdited -> call(
            "TextEdited",
            "id" to showId(event.id),
            "text" to quote(event.text),
            "revision" to event.revision.toString(),
        )
        is Event.Toggled -> call(
            "Toggled",
            "id" to showId(event.id),
            "on" to event.on.toString(),
        )
        is Event.Left -> call("Left", "id" to showId(event.id))
        is Event.Selected -> call(
            "Selected",
            "id" to showId(event.id),
            "index" to event.index.toString(),
        )
        is Event.Picked -> call(
            "Picked",
            "id" to showId(event.id),
            "moment" to showMoment(event.moment),
        )
        is Event.Slid -> call(
            "Slid",
            "id" to showId(event.id),
            "amount" to showDouble(event.amount),
        )
        is Event.Refreshed -> call("Refreshed", "id" to showId(event.id))
        is Event.Spanned -> call(
            "Spanned",
            "id" to showId(event.id),
            "span" to showSpan(event.from, event.to),
        )
        is Event.PeriodPicked -> call(
            "PeriodPicked",
            "id" to showId(event.id),
            "from" to showDate(event.from),
            "to" to showDate(event.to),
        )
        is Event.Chosen -> call(
            "Chosen",
            "id" to showId(event.id),
            "indexes" to showList(event.indexes) { it.toString() },
        )
        is Event.TokensEdited -> call(
            "TokensEdited",
            "id" to showId(event.id),
            "tokens" to showList(event.tokens, ::quote),
        )
        is Event.ColorPicked -> call(
            "ColorPicked",
            "id" to showId(event.id),
            "color" to showColor(event.color),
        )
        is Event.FontPicked -> call(
            "FontPicked",
            "id" to showId(event.id),
            "family" to quote(event.family),
        )
        is Event.Pasted -> call(
            "Pasted",
            "id" to showId(event.id),
            "text" to quote(event.text),
        )
        is Event.Answered -> call(
            "Answered",
            "id" to showId(event.id),
            "answer" to showAnswer(event.answer),
        )
        is Event.Navigated -> call(
            "Navigated",
            "id" to showId(event.id),
            "address" to quote(event.address),
        )
        is Event.Played -> call(
            "Played",
            "id" to showId(event.id),
            "playing" to event.playing.toString(),
        )
        is Event.Drawn -> call(
            "Drawn",
            "id" to showId(event.id),
            "drawing" to showBytes(event.drawing),
            "revision" to event.revision.toString(),
        )
        is Event.Reported -> call(
            "Reported",
            "id" to showId(event.id),
            "event" to event.event.toString(),
            "values" to showList(event.values, ::showValue),
        )
    }

    private fun eventSpecimens(): List<Event> {
        val id = 7
        val quoted = " è \"quoted\"\nline"
        val files = listOf(
            AskFile("first answer path$quoted", "first answer type$quoted", "first answer name$quoted"),
            AskFile("second answer path$quoted", "second answer type$quoted", "second answer name$quoted"),
        )
        return listOf(
            Event.Activated(id),
            Event.TextEdited(id, "edited text$quoted", (1uL shl 63) + 5uL),
            Event.Toggled(id, true),
            Event.Left(id),
            Event.Selected(id, 0x8000_0003L),
            Event.Picked(id, Moment.Day(LocalDate.of(2028, 2, 29))),
            Event.Picked(id, Moment.Hour(LocalTime.of(23, 59))),
            Event.Slid(id, -0.5),
            Event.Refreshed(id),
            Event.Spanned(id, 0.25, 0.75),
            Event.PeriodPicked(id, LocalDate.of(2026, 12, 31), LocalDate.of(2027, 1, 9)),
            Event.Chosen(id, listOf(2L, 300L, 0x8000_0004L)),
            Event.TokensEdited(
                id,
                listOf("token first$quoted", "token second$quoted"),
            ),
            Event.ColorPicked(id, Rgb(18, 52, 86)),
            Event.FontPicked(id, "font family$quoted"),
            Event.Pasted(id, "pasted text$quoted"),
            Event.Answered(id, AskAnswer.Nothing),
            Event.Answered(id, AskAnswer.Files(files)),
            Event.Answered(
                id,
                AskAnswer.Contact(
                    AskContact(
                        "contact identifier$quoted",
                        "contact name$quoted",
                        listOf("phone one$quoted", "phone two$quoted"),
                        listOf("address one$quoted", "address two$quoted"),
                    ),
                ),
            ),
            Event.Answered(
                id,
                AskAnswer.Place(
                    AskPlace("place name$quoted", Coordinate(45.125, 9.5)),
                ),
            ),
            Event.Answered(
                id,
                AskAnswer.Credential(
                    AskCredential(
                        "credential identifier$quoted",
                        "credential name$quoted",
                        null,
                        "credential token$quoted",
                        "credential code$quoted",
                    ),
                ),
            ),
            Event.Answered(id, AskAnswer.Cancelled),
            Event.Answered(id, AskAnswer.Refused(Refusal.Denied)),
            Event.Answered(id, AskAnswer.Refused(Refusal.Unavailable)),
            Event.Answered(id, AskAnswer.Refused(Refusal.Failed)),
            Event.Answered(
                id,
                AskAnswer.File(AskFile("one answer path$quoted", "one answer type$quoted", "one answer name$quoted")),
            ),
            Event.Navigated(id, "https://navigated.example$quoted"),
            Event.Played(id, true),
            Event.Drawn(id, byteArrayOf(4, 5, 6, 8), 9uL),
            Event.Reported(
                id,
                3,
                listOf(
                    WireValue.Flag(true),
                    WireValue.Number(3.5),
                    WireValue.Text("reported text$quoted"),
                    WireValue.Packed(numbers(4.5, -5.75)),
                    WireValue.Many(listOf(WireValue.Number(9.25))),
                ),
            ),
        )
    }

    private fun numbers(vararg values: Double): Numbers =
        Numbers(values.size).also { numbers -> values.forEachIndexed { index, value -> numbers[index] = value } }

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

    private fun cleared(full: Props, key: PropKey): Props = when (key) {
        PropKey.Detail -> full.copy(detail = null)
        PropKey.Symbol -> full.copy(symbol = null)
        PropKey.Opens -> full.copy(opens = false)
        PropKey.Selected -> full.copy(selected = null)
        PropKey.Amount -> full.copy(amount = 0.0)
        PropKey.Source -> full.copy(source = null)
        PropKey.Badge -> full.copy(badge = 0L)
        PropKey.Span -> full.copy(span = null)
        PropKey.Title, PropKey.Role, PropKey.Enabled, PropKey.Purpose, PropKey.Text,
        PropKey.On, PropKey.Options, PropKey.Moment, PropKey.Range, PropKey.Refreshing,
        PropKey.Tip, PropKey.Period, PropKey.Marked, PropKey.Color, PropKey.Font,
        PropKey.Chosen, PropKey.Tokens, PropKey.Request, PropKey.Address, PropKey.Hosts,
        PropKey.Persistent, PropKey.Playing, PropKey.Coordinate, PropKey.Drawing,
        PropKey.Component, PropKey.Data -> error("$key cannot be cleared")
    }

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

    private fun refuses(batch: ByteArray) {
        assertThrows(WireError::class.java) { Batch.read(batch) }
    }

    private fun bytes(vararg values: Int) = ByteArray(values.size) { values[it].toByte() }

    private fun double(value: Double): IntArray =
        ByteBuffer.allocate(Double.SIZE_BYTES).order(ByteOrder.LITTLE_ENDIAN).putDouble(value).array()
            .map { it.toInt() and 0xff }.toIntArray()
}
