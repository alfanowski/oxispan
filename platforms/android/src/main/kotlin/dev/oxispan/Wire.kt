package dev.oxispan

import dev.oxispan.custom.Numbers
import dev.oxispan.custom.WireValue
import java.io.ByteArrayOutputStream
import java.nio.ByteBuffer
import java.nio.ByteOrder
import java.nio.charset.CharacterCodingException
import java.time.DateTimeException
import java.time.LocalDate
import java.time.LocalDateTime
import java.time.LocalTime

internal const val WIRE_VERSION = 1

/** How many lists can be inside one another, as in crates/protocol/src/value.rs. */
private const val DEEPEST = 16

/** A number of 32 bits without a sign, kept in an [Int] because Compose can save that as a key. */
internal typealias NodeId = Int

/** One change to the tree. See docs/spec/protocol.md. */
internal sealed interface Op {
    class Create(val id: NodeId, val kind: Kind, var props: Props = Props()) : Op
    class Set(val id: NodeId, val prop: Prop) : Op
    class Clear(val id: NodeId, val key: PropKey) : Op
    class Write(val id: NodeId, val text: String, val revision: ULong) : Op
    class Place(val parent: NodeId, val child: NodeId, val after: NodeId?) : Op
    class Remove(val id: NodeId) : Op
}

/** A property as it crosses the wire, before it is folded into a node. */
internal sealed interface Prop {
    fun applyTo(props: Props): Props

    class Title(val text: String) : Prop {
        override fun applyTo(props: Props) = props.copy(title = text)
    }
    class Detail(val text: String) : Prop {
        override fun applyTo(props: Props) = props.copy(detail = text)
    }
    class Symbol(val symbol: dev.oxispan.Symbol) : Prop {
        override fun applyTo(props: Props) = props.copy(symbol = symbol)
    }
    class Role(val role: dev.oxispan.Role) : Prop {
        override fun applyTo(props: Props) = props.copy(role = role)
    }
    class Enabled(val enabled: Boolean) : Prop {
        override fun applyTo(props: Props) = props.copy(enabled = enabled)
    }
    class Opens(val opens: Boolean) : Prop {
        override fun applyTo(props: Props) = props.copy(opens = opens)
    }
    class Purpose(val purpose: dev.oxispan.Purpose) : Prop {
        override fun applyTo(props: Props) = props.copy(purpose = purpose)
    }
    class On(val on: Boolean) : Prop {
        override fun applyTo(props: Props) = props.copy(on = on)
    }
    class Options(val options: List<String>) : Prop {
        override fun applyTo(props: Props) = props.copy(options = options)
    }
    class Selected(val index: Long) : Prop {
        override fun applyTo(props: Props) = props.copy(selected = index)
    }
    class Moment(val moment: dev.oxispan.Moment) : Prop {
        override fun applyTo(props: Props) = props.copy(moment = moment)
    }
    class Range(val range: ClosedFloatingPointRange<Double>, val step: Double?) : Prop {
        override fun applyTo(props: Props) = props.copy(range = range, step = step)
    }
    class Amount(val amount: Double) : Prop {
        override fun applyTo(props: Props) = props.copy(amount = amount)
    }
    class Source(val source: dev.oxispan.Source) : Prop {
        override fun applyTo(props: Props) = props.copy(source = source)
    }
    class Badge(val count: Long) : Prop {
        override fun applyTo(props: Props) = props.copy(badge = count)
    }
    class Refreshing(val refreshing: Boolean) : Prop {
        override fun applyTo(props: Props) = props.copy(refreshing = refreshing)
    }
    class Tip(val text: String) : Prop {
        override fun applyTo(props: Props) = props.copy(tip = text)
    }
    class Span(val span: ClosedFloatingPointRange<Double>) : Prop {
        override fun applyTo(props: Props) = props.copy(span = span)
    }
    class Period(val period: dev.oxispan.Period) : Prop {
        override fun applyTo(props: Props) = props.copy(period = period)
    }
    class Marked(val days: List<LocalDate>) : Prop {
        override fun applyTo(props: Props) = props.copy(marked = days)
    }
    class Color(val color: Rgb) : Prop {
        override fun applyTo(props: Props) = props.copy(color = color)
    }
    class Font(val family: String) : Prop {
        override fun applyTo(props: Props) = props.copy(font = family)
    }
    class Chosen(val indexes: List<Long>) : Prop {
        override fun applyTo(props: Props) = props.copy(chosen = indexes)
    }
    class Tokens(val tokens: List<String>) : Prop {
        override fun applyTo(props: Props) = props.copy(tokens = tokens)
    }
    class Request(val request: AskRequest) : Prop {
        override fun applyTo(props: Props) = props.copy(request = request)
    }
    class Address(val address: String) : Prop {
        override fun applyTo(props: Props) = props.copy(address = address)
    }
    class Hosts(val hosts: List<String>) : Prop {
        override fun applyTo(props: Props) = props.copy(hosts = hosts)
    }
    class Persistent(val persistent: Boolean) : Prop {
        override fun applyTo(props: Props) = props.copy(persistent = persistent)
    }
    class Playing(val playing: Boolean) : Prop {
        override fun applyTo(props: Props) = props.copy(playing = playing)
    }
    class Coordinate(val coordinate: dev.oxispan.Coordinate) : Prop {
        override fun applyTo(props: Props) = props.copy(coordinate = coordinate)
    }
    class Drawing(val drawing: DrawingData) : Prop {
        override fun applyTo(props: Props) = props.copy(drawing = drawing)
    }
    class Component(val name: String) : Prop {
        override fun applyTo(props: Props) = props.copy(component = name)
    }
    class Data(val value: WireValue) : Prop {
        override fun applyTo(props: Props) = props.copy(data = value)
    }
}

internal class Batch(val sequence: ULong, val ops: List<Op>) {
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
            1 -> set(id())
            2 -> clear(id())
            3 -> ops += Op.Place(id(), id(), id().takeIf { it != 0 })
            4 -> ops += Op.Remove(id())
            else -> refuse("unknown op $tag")
        }
    }

    private fun propertyKey(): PropKey {
        val tag = byte()
        return PropKey.of(tag) ?: refuse("unknown property $tag")
    }

    private fun set(id: NodeId) {
        val key = propertyKey()
        if (key == PropKey.Text) {
            ops += Op.Write(id, text(), varint())
            return
        }
        val prop = prop(key)
        val new = created[id]
        if (new == null) ops += Op.Set(id, prop) else new.props = prop.applyTo(new.props)
    }

    private fun prop(key: PropKey): Prop = when (key) {
        PropKey.Title -> Prop.Title(text())
        PropKey.Detail -> Prop.Detail(text())
        PropKey.Symbol -> Prop.Symbol(member(Symbol.entries))
        PropKey.Role -> Prop.Role(member(Role.entries))
        PropKey.Enabled -> Prop.Enabled(flag())
        PropKey.Opens -> Prop.Opens(flag())
        PropKey.Purpose -> Prop.Purpose(member(Purpose.entries))
        PropKey.On -> Prop.On(flag())
        PropKey.Options -> Prop.Options(texts())
        PropKey.Selected -> Prop.Selected(cardinal())
        PropKey.Moment -> Prop.Moment(moment())
        PropKey.Range -> Prop.Range(range(), step())
        PropKey.Amount -> Prop.Amount(number())
        PropKey.Source -> Prop.Source(source())
        PropKey.Badge -> Prop.Badge(cardinal())
        PropKey.Refreshing -> Prop.Refreshing(flag())
        PropKey.Tip -> Prop.Tip(text())
        PropKey.Span -> Prop.Span(span())
        PropKey.Period -> Prop.Period(period())
        PropKey.Marked -> Prop.Marked(dates())
        PropKey.Color -> Prop.Color(rgb())
        PropKey.Font -> Prop.Font(text())
        PropKey.Chosen -> Prop.Chosen(indexes())
        PropKey.Tokens -> Prop.Tokens(texts())
        PropKey.Request -> Prop.Request(request())
        PropKey.Address -> Prop.Address(text())
        PropKey.Hosts -> Prop.Hosts(texts())
        PropKey.Persistent -> Prop.Persistent(flag())
        PropKey.Playing -> Prop.Playing(flag())
        PropKey.Coordinate -> Prop.Coordinate(coordinate())
        PropKey.Drawing -> Prop.Drawing(drawing())
        PropKey.Component -> Prop.Component(text())
        PropKey.Data -> Prop.Data(value())
        PropKey.Text -> error("text is written, not set")
    }

    private fun clear(id: NodeId) {
        val key = propertyKey()
        if (!key.clearable) refuse("property ${key.name} cannot be cleared")
        val new = created[id]
        if (new == null) ops += Op.Clear(id, key) else new.props = key.cleared(new.props)
    }

    private fun byte(): Int {
        if (position == bytes.size) refuse("the batch is cut short")
        return bytes[position++].toInt() and 0xff
    }

    private fun varint(): ULong {
        var value = 0uL
        for (shift in 0 until Long.SIZE_BITS step 7) {
            val byte = byte()
            val bits = (byte and 0x7f).toULong()
            if (((bits shl shift) shr shift) != bits) break
            value = value or (bits shl shift)
            if (byte < 0x80) {
                if (byte == 0 && shift != 0) refuse("an integer is written in more bytes than it needs")
                return value
            }
        }
        refuse("an integer is out of range")
    }

    private fun id(): NodeId {
        val id = varint()
        if (id shr Int.SIZE_BITS != 0uL) refuse("an id is out of range")
        return id.toInt()
    }

    private fun length(): Int {
        val length = varint()
        if (length > Int.MAX_VALUE.toULong()) refuse("a length is out of range")
        return length.toInt()
    }

    /** A number of 32 bits without a sign, kept as a [Long] because counts can exceed [Int]. */
    private fun cardinal(): Long {
        val value = varint()
        if (value shr Int.SIZE_BITS != 0uL) refuse("a count is out of range")
        return value.toLong()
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
        if (year !in 0uL..0xffffuL) refuse("a year is out of range")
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

    private fun indexes(): List<Long> = buildList { repeat(length()) { add(cardinal()) } }

    private fun source(): Source = if (flag()) Source.Url(text()) else Source.Asset(text())

    private fun coordinate(): Coordinate = try {
        Coordinate(number(), number())
    } catch (_: IllegalArgumentException) {
        refuse("a place is off the earth")
    }

    private fun drawing(): DrawingData {
        val length = length()
        val start = take(length)
        return DrawingData(bytes.copyOfRange(start, start + length), varint())
    }

    private fun optionalText(): String? = if (flag()) text() else null

    private fun datetime(): LocalDateTime = LocalDateTime.of(date(), time())

    private fun file(): AskFile = AskFile(text(), text(), text())

    private fun files(): List<AskFile> = buildList { repeat(length()) { add(file()) } }

    private fun contact(): AskContact = AskContact(text(), text(), texts(), texts())

    private fun place(): AskPlace {
        val name = text()
        val coordinate = try {
            Coordinate(number(), number())
        } catch (_: IllegalArgumentException) {
            refuse("a place is off the earth")
        }
        return AskPlace(name, coordinate)
    }

    private fun request(): AskRequest = when (val tag = byte()) {
        0 -> AskRequest.Share(optionalText(), optionalText(), files())
        1 -> AskRequest.Browse(text())
        2 -> {
            val limit = varint()
            if (limit !in 1uL..0xffff_ffffuL) refuse("a media limit is out of range")
            AskRequest.PickMedia(limit.toLong())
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

    /** The bytes choose how deep this goes, so it has an end of its own. */
    private fun value(depth: Int = 0): WireValue = when (val tag = byte()) {
        0 -> WireValue.Flag(flag())
        1 -> WireValue.Number(number())
        2 -> WireValue.Text(text())
        3 -> WireValue.Packed(numbers())
        4 -> {
            if (depth >= DEEPEST) refuse("a value is too deep")
            WireValue.Many(buildList { repeat(length()) { add(value(depth + 1)) } })
        }
        else -> refuse("unknown value $tag")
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
internal sealed class Event(private val tag: Int, val id: NodeId) {
    protected open fun Writer.content() = Unit

    fun bytes(): ByteArray = Writer().run {
        byte(WIRE_VERSION)
        byte(tag)
        varint(id.toUInt().toULong())
        content()
        toByteArray()
    }

    class Activated(id: NodeId) : Event(0, id)

    class TextEdited(id: NodeId, val text: String, val revision: ULong) : Event(1, id) {
        override fun Writer.content() {
            this.text(text)
            varint(revision)
        }
    }

    class Toggled(id: NodeId, val on: Boolean) : Event(2, id) {
        override fun Writer.content() = byte(if (on) 1 else 0)
    }

    class Left(id: NodeId) : Event(3, id)

    class Selected(id: NodeId, val index: Long) : Event(4, id) {
        init {
            require(index in 0L..0xffff_ffffL) { "an index is out of range" }
        }

        override fun Writer.content() = varint(index.toULong())
    }

    class Picked(id: NodeId, val moment: Moment) : Event(5, id) {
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

    class Slid(id: NodeId, val amount: Double) : Event(6, id) {
        override fun Writer.content() = number(amount)
    }

    class Refreshed(id: NodeId) : Event(7, id)

    class Spanned(id: NodeId, val from: Double, val to: Double) : Event(8, id) {
        override fun Writer.content() {
            number(from)
            number(to)
        }
    }

    class PeriodPicked(id: NodeId, val from: LocalDate, val to: LocalDate) : Event(9, id) {
        override fun Writer.content() {
            date(from)
            date(to)
        }
    }

    class Chosen(id: NodeId, val indexes: List<Long>) : Event(10, id) {
        init {
            require(indexes.all { it in 0L..0xffff_ffffL }) { "an index is out of range" }
        }

        override fun Writer.content() {
            varint(indexes.size.toULong())
            for (index in indexes) varint(index.toULong())
        }
    }

    class TokensEdited(id: NodeId, val tokens: List<String>) : Event(11, id) {
        override fun Writer.content() {
            varint(tokens.size.toULong())
            for (token in tokens) text(token)
        }
    }

    class ColorPicked(id: NodeId, val color: Rgb) : Event(12, id) {
        override fun Writer.content() {
            byte(color.red)
            byte(color.green)
            byte(color.blue)
        }
    }

    class FontPicked(id: NodeId, val family: String) : Event(13, id) {
        override fun Writer.content() = text(family)
    }

    class Pasted(id: NodeId, val text: String) : Event(14, id) {
        override fun Writer.content() = this.text(text)
    }

    class Navigated(id: NodeId, val address: String) : Event(45, id) {
        override fun Writer.content() = text(address)
    }

    class Played(id: NodeId, val playing: Boolean) : Event(46, id) {
        override fun Writer.content() = byte(if (playing) 1 else 0)
    }

    class Answered(id: NodeId, val answer: AskAnswer) : Event(30, id) {
        override fun Writer.content() = askAnswer(answer)
    }

    class Drawn(id: NodeId, val drawing: ByteArray, val revision: ULong) : Event(47, id) {
        override fun Writer.content() {
            varint(drawing.size.toULong())
            write(drawing, 0, drawing.size)
            varint(revision)
        }
    }

    /** What a custom component has to tell. */
    class Reported(id: NodeId, val event: Int, val values: List<WireValue>) : Event(60, id) {
        override fun Writer.content() {
            byte(event)
            this.values(values)
        }
    }
}

internal class Writer : ByteArrayOutputStream() {
    /** The low eight bits of [value]. */
    fun byte(value: Int) = write(value)

    fun varint(value: ULong) {
        var rest = value
        while (rest shr 7 != 0uL) {
            byte((rest and 0x7fuL).toInt() or 0x80)
            rest = rest shr 7
        }
        byte(rest.toInt())
    }

    fun text(value: String) {
        val encoded = value.encodeToByteArray()
        varint(encoded.size.toULong())
        write(encoded, 0, encoded.size)
    }

    fun number(value: Double) {
        require(value.isFinite()) { "a number is not finite" }
        val bits = value.toRawBits()
        for (shift in 0 until Long.SIZE_BITS step Byte.SIZE_BITS) byte((bits ushr shift).toInt())
    }

    fun date(value: LocalDate) {
        varint(value.year.toULong())
        byte(value.monthValue)
        byte(value.dayOfMonth)
    }

    fun optionalText(value: String?) {
        byte(if (value == null) 0 else 1)
        if (value != null) text(value)
    }

    fun texts(list: List<String>) {
        varint(list.size.toULong())
        for (value in list) text(value)
    }

    fun file(value: AskFile) {
        text(value.path)
        text(value.contentType)
        text(value.name)
    }

    fun files(list: List<AskFile>) {
        varint(list.size.toULong())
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
        number(value.coordinate.latitude)
        number(value.coordinate.longitude)
    }

    fun credential(value: AskCredential) {
        text(value.identifier)
        optionalText(value.name)
        optionalText(value.email)
        optionalText(value.token)
        optionalText(value.code)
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
        varint(list.size.toULong())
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
                    varint(value.numbers.size.toULong())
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


