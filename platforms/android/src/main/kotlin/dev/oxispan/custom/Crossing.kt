package dev.oxispan.custom

import java.nio.ByteBuffer
import java.nio.ByteOrder
import java.nio.DoubleBuffer

// What the bindings of a custom component are made of. See docs/spec/custom-components.md.

/** What crosses for a custom component. It says what it is. */
sealed interface WireValue {
    data class Flag(val flag: Boolean) : WireValue
    data class Number(val number: Double) : WireValue {
        init {
            require(number.isFinite()) { "a number is not finite" }
        }
    }
    data class Text(val text: String) : WireValue
    data class Packed(val numbers: Numbers) : WireValue
    data class Many(val values: List<WireValue>) : WireValue

    /** The fields of a record, when they are as many as it has. */
    fun fields(count: Int): List<WireValue> {
        val fields = many()
        if (fields.size != count) throw ShapeError("a record of $count fields came with ${fields.size}")
        return fields
    }

    fun many(): List<WireValue> = (this as? Many ?: throw ShapeError("$this is not a list")).values
}

/** A value is not what the contract says: the bindings are out of date. */
class ShapeError(message: String) : IllegalArgumentException(message)

/**
 * Numbers that Rust can read and write where they are.
 *
 * They live outside the Java heap, so that nothing is copied on the way. Reading a line off the wire
 * into one of these is the only copy it ever has.
 */
class Numbers(val size: Int) {
    /** The memory itself, for the bindings to hand to Rust. Its position stays at the start. */
    val buffer: DoubleBuffer =
        ByteBuffer.allocateDirect(Math.multiplyExact(size, Double.SIZE_BYTES)).order(ByteOrder.nativeOrder()).asDoubleBuffer()

    operator fun get(index: Int): Double = buffer.get(index)

    operator fun set(index: Int, number: Double) {
        buffer.put(index, number)
    }

    override fun equals(other: Any?) = this === other || other is Numbers && buffer == other.buffer

    override fun hashCode() = buffer.hashCode()

    override fun toString() = "$size numbers"
}

/** How a type crosses. */
interface Shape<T> {
    /** What [value] holds, or a [ShapeError]. */
    fun read(value: WireValue): T

    fun write(shown: T): WireValue
}

object FlagShape : Shape<Boolean> {
    override fun read(value: WireValue) = (value as? WireValue.Flag ?: throw ShapeError("$value is not a flag")).flag

    override fun write(shown: Boolean) = WireValue.Flag(shown)
}

object NumberShape : Shape<Double> {
    override fun read(value: WireValue) = (value as? WireValue.Number ?: throw ShapeError("$value is not a number")).number

    override fun write(shown: Double) = WireValue.Number(shown)
}

object IndexShape : Shape<Int> {
    override fun read(value: WireValue): Int {
        val number = NumberShape.read(value)
        return number.toInt().takeIf { it.toDouble() == number } ?: throw ShapeError("$number is not an index")
    }

    override fun write(shown: Int) = WireValue.Number(shown.toDouble())
}

object TextShape : Shape<String> {
    override fun read(value: WireValue) = (value as? WireValue.Text ?: throw ShapeError("$value is not a text")).text

    override fun write(shown: String) = WireValue.Text(shown)
}

object NumbersShape : Shape<Numbers> {
    override fun read(value: WireValue) = (value as? WireValue.Packed ?: throw ShapeError("$value is not many numbers")).numbers

    override fun write(shown: Numbers) = WireValue.Packed(shown)
}

class ListShape<T>(private val item: Shape<T>) : Shape<List<T>> {
    override fun read(value: WireValue) = value.many().map(item::read)

    override fun write(shown: List<T>) = WireValue.Many(shown.map(item::write))
}

class OptionalShape<T : Any>(private val item: Shape<T>) : Shape<T?> {
    override fun read(value: WireValue): T? {
        val values = value.many()
        if (values.size > 1) throw ShapeError("an optional value came ${values.size} times")
        return values.firstOrNull()?.let(item::read)
    }

    override fun write(shown: T?) = WireValue.Many(listOfNotNull(shown?.let(item::write)))
}
