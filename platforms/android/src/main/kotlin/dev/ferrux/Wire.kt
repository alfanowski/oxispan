package dev.ferrux

import dev.ferrux.custom.Numbers
import dev.ferrux.custom.WireValue
import java.io.ByteArrayOutputStream
import java.nio.ByteBuffer
import java.nio.ByteOrder
import java.nio.charset.CharacterCodingException
import java.time.DateTimeException
import java.time.LocalDate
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

    private fun moment(): Moment = try {
        if (flag()) Moment.Hour(LocalTime.of(byte(), byte())) else Moment.Day(LocalDate.of(length(), byte(), byte()))
    } catch (_: DateTimeException) {
        refuse("there is no such day or time")
    }

    private fun source(): Source = if (flag()) Source.Url(text()) else Source.Asset(text())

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
            text(text)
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
                varint(moment.date.year.toLong())
                byte(moment.date.monthValue)
                byte(moment.date.dayOfMonth)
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

    /** What a custom component has to tell. */
    class Reported(id: NodeId, private val event: Int, private val values: List<WireValue>) : Event(60, id) {
        override fun Writer.content() {
            byte(event)
            values(values)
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

    fun text(text: String) {
        val encoded = text.encodeToByteArray()
        varint(encoded.size.toLong())
        write(encoded, 0, encoded.size)
    }

    fun number(number: Double) {
        val bits = number.toRawBits()
        for (shift in 0 until Long.SIZE_BITS step Byte.SIZE_BITS) byte((bits ushr shift).toInt())
    }

    fun values(values: List<WireValue>) {
        varint(values.size.toLong())
        for (value in values) {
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
