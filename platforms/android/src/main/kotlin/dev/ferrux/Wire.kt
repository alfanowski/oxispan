package dev.ferrux

import dev.ferrux.custom.Numbers
import dev.ferrux.custom.WireValue
import java.io.ByteArrayOutputStream
import java.nio.ByteBuffer
import java.nio.ByteOrder
import java.nio.charset.CharacterCodingException
import java.time.DateTimeException
import java.time.LocalDate
import java.time.LocalDateTime
import java.time.LocalTime

private const val WIRE_VERSION = 1
private const val TEXT = 7

/** How many lists can be inside one another, as in crates/protocol/src/value.rs. */
private const val DEEPEST = 16

/** A number of 32 bits without a sign, kept in an [Int] because Compose can save that as a key. */
internal typealias NodeId = Int

private typealias Change = (Props) -> Props

/** One change to the tree. See docs/spec/protocol.md. */
internal sealed interface Op {
    class Create(val id: NodeId, val kind: Kind, var props: Props = Props()) : Op
    class Set(val id: NodeId, val change: (Props) -> Props) : Op
    class Write(val id: NodeId, val text: String, val revision: Long) : Op
    class Place(val parent: NodeId, val child: NodeId, val after: NodeId?) : Op
    class Remove(val id: NodeId) : Op
}

internal class Batch(val sequence: Long, val ops: List<Op>) {
    companion object {
        /** Reads a whole batch, or throws a [WireError]: a bug here or in the core, not something to recover from. */
        fun read(bytes: ByteArray): Batch = Reader(bytes).batch()
    }
}

internal class WireError(message: String) : Exception(message)

private class Reader(private val bytes: ByteArray) {
    private var position = 0
    private val ops = mutableListOf<Op>()

    /** Nodes of this batch. What is said about them is folded in here, off the main thread. */
    private val created = HashMap<NodeId, Op.Create>()

    fun batch(): Batch {
        val version = byte()
        if (version != WIRE_VERSION) refuse("wire version $version, expected $WIRE_VERSION")
        val sequence = varint()
        // The count is only a claim: it bounds the loop, it does not size the list.
        repeat(length()) { op() }
        if (position != bytes.size) refuse("${bytes.size - position} bytes after the batch")
        return Batch(sequence, ops)
    }

    private fun op() {
        when (val tag = byte()) {
            0 -> ops += Op.Create(id(), Kind.of(byte())).also { created[it.id] = it }
            1 -> set(id(), byte())
            2 -> say(id(), clear(byte()))
            3 -> ops += Op.Place(id(), id(), id().takeIf { it != 0 })
            4 -> ops += Op.Remove(id())
            else -> refuse("unknown op $tag")
        }
    }

    private fun set(id: NodeId, key: Int) {
        if (key == TEXT) ops += Op.Write(id, text(), varint()) else say(id, change(key))
    }

    private fun say(id: NodeId, change: Change) {
        val new = created[id]
        if (new == null) ops += Op.Set(id, change) else new.props = change(new.props)
    }

    // The keys are those of crates/protocol/src/prop.rs.
    private fun change(key: Int): Change = when (key) {
        0 -> saying(text()) { copy(title = it) }
        1 -> saying(text()) { copy(detail = it) }
        2 -> saying(member(Symbol.entries)) { copy(symbol = it) }
        3 -> saying(member(Role.entries)) { copy(role = it) }
        4 -> saying(flag()) { copy(enabled = it) }
        5 -> saying(flag()) { copy(opens = it) }
        6 -> saying(member(Purpose.entries)) { copy(purpose = it) }
        8 -> saying(flag()) { copy(on = it) }
        9 -> saying(texts()) { copy(options = it) }
        10 -> saying(length()) { copy(selected = it) }
        11 -> saying(moment()) { copy(moment = it) }
        12 -> saying(range() to step()) { (range, step) -> copy(range = range, step = step) }
        13 -> saying(number()) { copy(amount = it) }
        14 -> saying(source()) { copy(source = it) }
        15 -> saying(cardinal()) { copy(badge = it) }
        16 -> saying(flag()) { copy(refreshing = it) }
        17 -> saying(text()) { copy(tip = it) }
        18 -> saying(span()) { copy(span = it) }
        19 -> saying(period()) { copy(period = it) }
        20 -> saying(dates()) { copy(marked = it) }
        21 -> saying(rgb()) { copy(color = it) }
        22 -> saying(text()) { copy(font = it) }
        23 -> saying(indexes()) { copy(chosen = it) }
        40 -> saying(texts()) { copy(tokens = it) }
        50 -> saying(request()) { copy(request = it) }
        90 -> saying(text()) { copy(component = it) }
        91 -> saying(value()) { copy(data = it) }
        else -> refuse("unknown property $key")
    }

    /** Back to what the property says before it is set. Of the others, the core never lets go. */
    private fun clear(key: Int): Change = when (key) {
        1 -> saying(null) { copy(detail = null) }
        2 -> saying(null) { copy(symbol = null) }
        5 -> saying(false) { copy(opens = it) }
        10 -> saying(null) { copy(selected = null) }
        13 -> saying(Props().amount) { copy(amount = it) }
        15 -> saying(Props().badge) { copy(badge = it) }
        16 -> saying(Props().refreshing) { copy(refreshing = it) }
        17 -> saying(null) { copy(tip = null) }
        18 -> saying(null) { copy(span = null) }
        19 -> saying(null) { copy(period = null) }
        20 -> saying<List<LocalDate>>(emptyList()) { copy(marked = it) }
        21 -> saying(null) { copy(color = null) }
        22 -> saying("") { copy(font = it) }
        23 -> saying<List<Int>>(emptyList()) { copy(chosen = it) }
        40 -> saying<List<String>>(emptyList()) { copy(tokens = it) }
        50 -> saying(null) { copy(request = it) }
        else -> refuse("property $key cannot be cleared")
    }

    private fun <T> saying(value: T, change: Props.(T) -> Props): Change = { it.change(value) }

    private fun byte(): Int {
        if (position == bytes.size) refuse("the batch is cut short")
        return bytes[position++].toInt() and 0xff
    }

    private fun varint(): Long {
        var value = 0L
        for (shift in 0 until Long.SIZE_BITS step 7) {
            val byte = byte()
            val bits = (byte and 0x7f).toLong()
            if (((bits shl shift) ushr shift) != bits) break
            value = value or (bits shl shift)
            if (byte < 0x80) return value
        }
        refuse("an integer is out of range")
    }

    private fun id(): NodeId {
        val id = varint()
        if (id ushr Int.SIZE_BITS != 0L) refuse("an id is out of range")
        return id.toInt()
    }

    private fun length(): Int {
        val length = varint()
        if (length !in 0L..Int.MAX_VALUE.toLong()) refuse("a length is out of range")
        return length.toInt()
    }

    /** A number of 32 bits without a sign, kept as a [Long] because counts can exceed [Int]. */
    private fun cardinal(): Long {
        val value = varint()
        if (value ushr Int.SIZE_BITS != 0L) refuse("a count is out of range")
        return value
    }

    private fun flag(): Boolean = when (val tag = byte()) {
        0 -> false
        1 -> true
        else -> refuse("unknown flag $tag")
    }

    private fun <T : Any> member(members: List<T>): T {
        val tag = byte()
        return members.getOrNull(tag) ?: refuse("$tag is none of $members")
    }

    /** Moves past [count] bytes, and returns where they start. */
    private fun take(count: Int): Int {
        if (count > bytes.size - position) refuse("the batch is cut short")
        return position.also { position += count }
    }

    private fun text(): String {
        val length = length()
        val start = take(length)
        return try {
            bytes.decodeToString(start, start + length, throwOnInvalidSequence = true)
        } catch (_: CharacterCodingException) {
            refuse("a text is not UTF-8")
        }
    }

    private fun texts(): List<String> = buildList { repeat(length()) { add(text()) } }

    private fun number(): Double {
        val number = ByteBuffer.wrap(bytes).order(ByteOrder.LITTLE_ENDIAN).getDouble(take(Double.SIZE_BYTES))
        return if (number.isFinite()) number else refuse("a number is not finite")
    }

    private fun range(): ClosedFloatingPointRange<Double> {
        val range = number()..number()
        return if (range.start < range.endInclusive) range else refuse("a range is empty")
    }

    private fun step(): Double? {
        if (!flag()) return null
        val step = number()
        return if (step > 0) step else refuse("a step is not positive")
    }

    private fun time(): LocalTime = try {
        LocalTime.of(byte(), byte())
    } catch (_: DateTimeException) {
        refuse("there is no such time")
    }

    private fun moment(): Moment = if (flag()) Moment.Hour(time()) else Moment.Day(date())

    private fun date(): LocalDate {
        val year = varint()
        if (year !in 0L..0xffffL) refuse("a year is out of range")
        return try {
            LocalDate.of(year.toInt(), byte(), byte())
        } catch (_: DateTimeException) {
            refuse("there is no such day")
        }
    }

    private fun span(): ClosedFloatingPointRange<Double> {
        val (from, to) = number() to number()
        return if (from <= to) from..to else refuse("a span ends before it starts")
    }

    private fun period(): Period {
        val (from, to) = date() to date()
        return if (from <= to) Period(from, to) else refuse("a period ends before it starts")
    }

    private fun dates(): List<LocalDate> = buildList { repeat(length()) { add(date()) } }

    private fun rgb(): Rgb = Rgb(byte(), byte(), byte())

    private fun indexes(): List<Int> = buildList { repeat(length()) { add(length()) } }

    private fun source(): Source = if (flag()) Source.Url(text()) else Source.Asset(text())

    private fun optionalText(): String? = if (flag()) text() else null

    private fun datetime(): LocalDateTime = LocalDateTime.of(date(), time())

    private fun file(): AskFile = AskFile(text(), text(), text())

    private fun files(): List<AskFile> = buildList { repeat(length()) { add(file()) } }

    private fun contact(): AskContact = AskContact(text(), text(), texts(), texts())

    private fun place(): AskPlace {
        val name = text()
        val latitude = number()
        val longitude = number()
        if (latitude !in -90.0..90.0 || longitude !in -180.0..180.0) refuse("a place is off the earth")
        return AskPlace(name, latitude, longitude)
    }

    private fun credential(): AskCredential = AskCredential(text(), optionalText(), optionalText(), optionalText(), optionalText())

    private fun request(): AskRequest = when (val tag = byte()) {
        0 -> AskRequest.Share(optionalText(), optionalText(), files())
        1 -> AskRequest.Browse(text())
        2 -> {
            val limit = varint()
            if (limit !in 1..0xffff_ffffL) refuse("a media limit is out of range")
            AskRequest.PickMedia(limit)
        }
        3 -> AskRequest.TakePhoto
        4 -> AskRequest.PickFile(flag())
        5 -> AskRequest.Scan
        6 -> AskRequest.ComposeMail(texts(), optionalText(), optionalText())
        7 -> AskRequest.ComposeMessage(texts(), optionalText())
        8 -> AskRequest.PickContact
        9 -> AskRequest.ShowContact(contact())
        10 -> {
            val title = text()
            val start = datetime()
            val end = datetime()
            val notes = optionalText()
            if (start >= end) refuse("an event ends before it starts")
            AskRequest.AddEvent(title, start, end, notes)
        }
        11 -> AskRequest.Preview(files())
        12 -> AskRequest.SignIn(text())
        13 -> AskRequest.AddPass(file())
        14 -> AskRequest.Define(text())
        15 -> AskRequest.CurrentLocation
        16 -> AskRequest.EditVideo(file())
        17 -> AskRequest.ShowPlace(place())
        18 -> AskRequest.LookAround(place())
        else -> refuse("unknown request $tag")
    }

    private fun answer(): AskAnswer = when (val tag = byte()) {
        0 -> AskAnswer.Nothing
        1 -> AskAnswer.Files(files())
        2 -> AskAnswer.Contact(contact())
        3 -> AskAnswer.Place(place())
        4 -> AskAnswer.Credential(credential())
        5 -> AskAnswer.Cancelled
        6 -> {
            val tag = byte()
            AskAnswer.Refused(Refusal.of(tag) ?: refuse("unknown refusal $tag"))
        }
        7 -> AskAnswer.File(file())
        else -> refuse("unknown answer $tag")
    }

    fun requestMessage(): AskRequest {
        val value = request()
        if (position != bytes.size) refuse("${bytes.size - position} bytes after the request")
        return value
    }

    fun answerMessage(): AskAnswer {
        val value = answer()
        if (position != bytes.size) refuse("${bytes.size - position} bytes after the answer")
        return value
    }

    /** The bytes choose how deep this goes, so it has an end of its own. */
    private fun value(depth: Int = 0): WireValue {
        if (depth > DEEPEST) refuse("a value is too deep")
        return when (val tag = byte()) {
            0 -> WireValue.Flag(flag())
            1 -> WireValue.Number(number())
            2 -> WireValue.Text(text())
            3 -> WireValue.Packed(numbers())
            4 -> WireValue.Many(buildList { repeat(length()) { add(value(depth + 1)) } })
            else -> refuse("unknown value $tag")
        }
    }

    /** Many numbers at once: a line can have more of them than the screen has pixels. */
    private fun numbers(): Numbers {
        val count = length()
        if (count > (bytes.size - position) / Double.SIZE_BYTES) refuse("the batch is cut short")
        val length = count * Double.SIZE_BYTES
        val packed = ByteBuffer.wrap(bytes, take(length), length).order(ByteOrder.LITTLE_ENDIAN).asDoubleBuffer()
        val numbers = Numbers(count)
        numbers.buffer.duplicate().put(packed)
        for (index in 0 until count) if (!numbers[index].isFinite()) refuse("a number is not finite")
        return numbers
    }

    private fun refuse(why: String): Nothing = throw WireError("$why, at byte $position")
}

/** What the user did. */
internal sealed class Event(private val tag: Int, private val id: NodeId) {
    protected open fun Writer.content() = Unit

    fun bytes(): ByteArray = Writer().run {
        byte(WIRE_VERSION)
        byte(tag)
        varint(id.toUInt().toLong())
        content()
        toByteArray()
    }

    class Activated(id: NodeId) : Event(0, id)

    class TextEdited(id: NodeId, private val text: String, private val revision: Long) : Event(1, id) {
        override fun Writer.content() {
            this.text(text)
            varint(revision)
        }
    }

    class Toggled(id: NodeId, private val on: Boolean) : Event(2, id) {
        override fun Writer.content() = byte(if (on) 1 else 0)
    }

    class Left(id: NodeId) : Event(3, id)

    class Selected(id: NodeId, private val index: Int) : Event(4, id) {
        override fun Writer.content() = varint(index.toLong())
    }

    class Picked(id: NodeId, private val moment: Moment) : Event(5, id) {
        override fun Writer.content() = when (moment) {
            is Moment.Day -> {
                byte(0)
                date(moment.date)
            }
            is Moment.Hour -> {
                byte(1)
                byte(moment.time.hour)
                byte(moment.time.minute)
            }
        }
    }

    class Slid(id: NodeId, private val amount: Double) : Event(6, id) {
        override fun Writer.content() = number(amount)
    }

    class Refreshed(id: NodeId) : Event(7, id)

    class Spanned(id: NodeId, private val from: Double, private val to: Double) : Event(8, id) {
        override fun Writer.content() {
            number(from)
            number(to)
        }
    }

    class PeriodPicked(id: NodeId, private val from: LocalDate, private val to: LocalDate) : Event(9, id) {
        override fun Writer.content() {
            date(from)
            date(to)
        }
    }

    class Chosen(id: NodeId, private val indexes: List<Int>) : Event(10, id) {
        override fun Writer.content() {
            varint(indexes.size.toLong())
            for (index in indexes) varint(index.toLong())
        }
    }

    class TokensEdited(id: NodeId, private val tokens: List<String>) : Event(11, id) {
        override fun Writer.content() {
            varint(tokens.size.toLong())
            for (token in tokens) text(token)
        }
    }

    class ColorPicked(id: NodeId, private val color: Rgb) : Event(12, id) {
        override fun Writer.content() {
            byte(color.red)
            byte(color.green)
            byte(color.blue)
        }
    }

    class FontPicked(id: NodeId, private val family: String) : Event(13, id) {
        override fun Writer.content() = text(family)
    }

    class Pasted(id: NodeId, private val text: String) : Event(14, id) {
        override fun Writer.content() = this.text(text)
    }

    class Answered(id: NodeId, private val answer: AskAnswer) : Event(30, id) {
        override fun Writer.content() = askAnswer(answer)
    }

    /** What a custom component has to tell. */
    class Reported(id: NodeId, private val event: Int, private val values: List<WireValue>) : Event(60, id) {
        override fun Writer.content() {
            byte(event)
            this.values(values)
        }
    }
}

internal class Writer : ByteArrayOutputStream() {
    /** The low eight bits of [value]. */
    fun byte(value: Int) = write(value)

    fun varint(value: Long) {
        var rest = value
        while (rest ushr 7 != 0L) {
            byte(rest.toInt() and 0x7f or 0x80)
            rest = rest ushr 7
        }
        byte(rest.toInt())
    }

    fun text(value: String) {
        val encoded = value.encodeToByteArray()
        varint(encoded.size.toLong())
        write(encoded, 0, encoded.size)
    }

    fun number(value: Double) {
        val bits = value.toRawBits()
        for (shift in 0 until Long.SIZE_BITS step Byte.SIZE_BITS) byte((bits ushr shift).toInt())
    }

    fun date(value: LocalDate) {
        varint(value.year.toLong())
        byte(value.monthValue)
        byte(value.dayOfMonth)
    }

    fun datetime(value: LocalDateTime) {
        date(value.toLocalDate())
        byte(value.hour)
        byte(value.minute)
    }

    fun optionalText(value: String?) {
        byte(if (value == null) 0 else 1)
        if (value != null) text(value)
    }

    fun texts(list: List<String>) {
        varint(list.size.toLong())
        for (value in list) text(value)
    }

    fun file(value: AskFile) {
        text(value.path)
        text(value.contentType)
        text(value.name)
    }

    fun files(list: List<AskFile>) {
        varint(list.size.toLong())
        for (value in list) file(value)
    }

    fun contact(value: AskContact) {
        text(value.identifier)
        text(value.name)
        texts(value.phoneNumbers)
        texts(value.addresses)
    }

    fun place(value: AskPlace) {
        text(value.name)
        number(value.latitude)
        number(value.longitude)
    }

    fun credential(value: AskCredential) {
        text(value.identifier)
        optionalText(value.name)
        optionalText(value.email)
        optionalText(value.token)
        optionalText(value.code)
    }

    fun askRequest(value: AskRequest) {
        when (value) {
            is AskRequest.Share -> {
                byte(0)
                optionalText(value.text)
                optionalText(value.address)
                files(value.files)
            }
            is AskRequest.Browse -> {
                byte(1)
                text(value.address)
            }
            is AskRequest.PickMedia -> {
                byte(2)
                varint(value.limit)
            }
            is AskRequest.TakePhoto -> byte(3)
            is AskRequest.PickFile -> {
                byte(4)
                byte(if (value.multiple) 1 else 0)
            }
            is AskRequest.Scan -> byte(5)
            is AskRequest.ComposeMail -> {
                byte(6)
                texts(value.to)
                optionalText(value.subject)
                optionalText(value.body)
            }
            is AskRequest.ComposeMessage -> {
                byte(7)
                texts(value.to)
                optionalText(value.body)
            }
            is AskRequest.PickContact -> byte(8)
            is AskRequest.ShowContact -> {
                byte(9)
                contact(value.contact)
            }
            is AskRequest.AddEvent -> {
                byte(10)
                text(value.title)
                datetime(value.start)
                datetime(value.end)
                optionalText(value.notes)
            }
            is AskRequest.Preview -> {
                byte(11)
                files(value.files)
            }
            is AskRequest.SignIn -> {
                byte(12)
                text(value.nonce)
            }
            is AskRequest.AddPass -> {
                byte(13)
                file(value.file)
            }
            is AskRequest.Define -> {
                byte(14)
                text(value.term)
            }
            is AskRequest.CurrentLocation -> byte(15)
            is AskRequest.EditVideo -> {
                byte(16)
                file(value.file)
            }
            is AskRequest.ShowPlace -> {
                byte(17)
                place(value.place)
            }
            is AskRequest.LookAround -> {
                byte(18)
                place(value.place)
            }
        }
    }

    fun askAnswer(value: AskAnswer) {
        when (value) {
            is AskAnswer.Nothing -> byte(0)
            is AskAnswer.Files -> {
                byte(1)
                files(value.files)
            }
            is AskAnswer.Contact -> {
                byte(2)
                contact(value.contact)
            }
            is AskAnswer.Place -> {
                byte(3)
                place(value.place)
            }
            is AskAnswer.Credential -> {
                byte(4)
                credential(value.credential)
            }
            is AskAnswer.Cancelled -> byte(5)
            is AskAnswer.Refused -> {
                byte(6)
                byte(value.refusal.tag)
            }
            is AskAnswer.File -> {
                byte(7)
                file(value.file)
            }
        }
    }

    fun values(list: List<WireValue>) {
        varint(list.size.toLong())
        for (value in list) {
            when (value) {
                is WireValue.Flag -> {
                    byte(0)
                    byte(if (value.flag) 1 else 0)
                }
                is WireValue.Number -> {
                    byte(1)
                    number(value.number)
                }
                is WireValue.Text -> {
                    byte(2)
                    text(value.text)
                }
                is WireValue.Packed -> {
                    byte(3)
                    varint(value.numbers.size.toLong())
                    for (index in 0 until value.numbers.size) number(value.numbers[index])
                }
                is WireValue.Many -> {
                    byte(4)
                    values(value.values)
                }
            }
        }
    }
}

/** The ask payloads on their own, for the wire tests and for reading a value apart from a message. */
internal object AskWire {
    fun readRequest(bytes: ByteArray): AskRequest = Reader(bytes).requestMessage()

    fun readAnswer(bytes: ByteArray): AskAnswer = Reader(bytes).answerMessage()

    fun writeRequest(request: AskRequest): ByteArray = Writer().run {
        askRequest(request)
        toByteArray()
    }

    fun writeAnswer(answer: AskAnswer): ByteArray = Writer().run {
        askAnswer(answer)
        toByteArray()
    }
}
