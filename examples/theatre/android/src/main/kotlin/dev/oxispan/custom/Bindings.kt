// Written by `cargo run -p theatre --bin bindings` from the Rust declaration. Change that, not this.
package dev.oxispan.custom

import dev.oxispan.theatre.ChartView
import dev.oxispan.theatre.SeatingPlanView
import java.nio.DoubleBuffer

/** Everything that draws a component of this app. */
object Drawings {
    val all: List<Drawing<*, *>> = listOf(
        SeatingPlanView,
        ChartView,
    )
}

/** A theatre seen from above, to choose a seat. */
data class SeatingPlan(
    /** The seats, row by row, from the stage. */
    val seats: List<Seat>,
    /** How many seats a row has. */
    val columns: Int,
    /** The seat that the user has chosen. */
    val chosen: Int?,
) {
    companion object : Component<SeatingPlan> {
        override val name = "SeatingPlan"
        override val spoken = Spoken.Parts
        override val origin get() =
            Origin(0x16d6c987a020391buL.toLong(), SeatingPlanContract::fingerprint, "cargo run -p theatre --bin bindings")

        override fun read(value: WireValue): SeatingPlan {
            val fields = value.fields(3)
            return SeatingPlan(
                seats = ListShape(Seat).read(fields[0]),
                columns = IndexShape.read(fields[1]),
                chosen = OptionalShape(IndexShape).read(fields[2]),
            )
        }

        override fun write(shown: SeatingPlan): WireValue = WireValue.Many(listOf(
            ListShape(Seat).write(shown.seats),
            IndexShape.write(shown.columns),
            OptionalShape(IndexShape).write(shown.chosen),
        ))
    }
}

internal object SeatingPlanContract {
    /** The fingerprint of the contract that the library was built from. */
    external fun fingerprint(): Long
}

/** What a `SeatingPlan` reports. */
sealed interface SeatingPlanEvent : Report {
    /** A free seat was touched. */
    data class Chosen(val seat: Int) : SeatingPlanEvent {
        override val event get() = 0
        override val values get() = listOf<WireValue>(IndexShape.write(seat))
    }
}

/**
 * Draws a `SeatingPlan`. What `part` has to say:
 *
 * Each seat: its name, and whether it is free. A free one can be chosen.
 */
interface SeatingPlanDrawing : Drawing<SeatingPlan, SeatingPlanEvent> {
    override val component get() = SeatingPlan
}

/**
 * A square with a seat in it. The unit is the width of the plan.
 *
 * It belongs to whoever asks, who reuses it: no frame has to allocate one.
 */
class SeatingPlanPlace {
    internal val numbers = Numbers(3)

    /** From the left. */
    val left get() = numbers[0]
    /** From the stage. */
    val top get() = numbers[1]
    /** Of the square. */
    val side get() = numbers[2]
}

/** The mathematics of `SeatingPlan`, in Rust. Any of it can be asked for on every frame. */
object SeatingPlanGeometry {
    /** How high a plan of `seats` seats is, when it is 1 wide. */
    external fun height(seats: Int, columns: Int): Double

    /** Where `seat` is. */
    fun place(seat: Int, columns: Int, into: SeatingPlanPlace): SeatingPlanPlace {
        place(seat, columns, into.numbers.buffer)
        return into
    }

    private external fun place(seat: Int, columns: Int, into: DoubleBuffer)

    /** The seat under a finger, or `seats` when there is none there. */
    external fun touched(left: Double, top: Double, seats: Int, columns: Int): Int
}

/** A line through values, over numbers or over days. */
data class Chart(
    /** Where the values are, from the lowest. Days count from 1 January 1970. */
    val xs: Numbers,
    /** The values, one for each of `xs`. */
    val ys: Numbers,
    /** Whether `xs` are days. */
    val days: Boolean,
    /** What is being counted or measured, as in "320 words". */
    val unit: String?,
    /** What the values are over, as in "Page": read aloud, never drawn. */
    val across: String?,
    /** The lowest value there is room for. */
    val bottom: Double,
    /** The highest value there is room for. */
    val top: Double,
) {
    companion object : Component<Chart> {
        override val name = "Chart"
        override val spoken = Spoken.Values
        override val origin get() =
            Origin(0x199715cf5601988buL.toLong(), ChartContract::fingerprint, "cargo run -p theatre --bin bindings")

        override fun read(value: WireValue): Chart {
            val fields = value.fields(7)
            return Chart(
                xs = NumbersShape.read(fields[0]),
                ys = NumbersShape.read(fields[1]),
                days = FlagShape.read(fields[2]),
                unit = OptionalShape(TextShape).read(fields[3]),
                across = OptionalShape(TextShape).read(fields[4]),
                bottom = NumberShape.read(fields[5]),
                top = NumberShape.read(fields[6]),
            )
        }

        override fun write(shown: Chart): WireValue = WireValue.Many(listOf(
            NumbersShape.write(shown.xs),
            NumbersShape.write(shown.ys),
            FlagShape.write(shown.days),
            OptionalShape(TextShape).write(shown.unit),
            OptionalShape(TextShape).write(shown.across),
            NumberShape.write(shown.bottom),
            NumberShape.write(shown.top),
        ))
    }
}

internal object ChartContract {
    /** The fingerprint of the contract that the library was built from. */
    external fun fingerprint(): Long
}

/** What a `Chart` reports. */
sealed interface ChartEvent : Report {
    /** The finger that was reading the values let go. */
    data class Read(val point: Int) : ChartEvent {
        override val event get() = 0
        override val values get() = listOf<WireValue>(IndexShape.write(point))
    }
}

/**
 * Draws a `Chart`. What `part` has to say:
 *
 * Each value with its unit, and where it is: the number or the day.
 */
interface ChartDrawing : Drawing<Chart, ChartEvent> {
    override val component get() = Chart
}

/**
 * The part of the chart between two places.
 *
 * It belongs to whoever asks, who reuses it: no frame has to allocate one.
 */
class ChartSpan {
    internal val numbers = Numbers(2)

    /** Where it starts. */
    val low get() = numbers[0]
    /** Where it ends. */
    val high get() = numbers[1]
}

/** The mathematics of `Chart`, in Rust. Any of it can be asked for on every frame. */
object ChartGeometry {
    /** The span that shows all of `xs`. It is never empty, even when they are. */
    fun whole(xs: Numbers, into: ChartSpan): ChartSpan {
        whole(xs.buffer, xs.size, into.numbers.buffer)
        return into
    }

    private external fun whole(xs: DoubleBuffer, xsCount: Int, into: DoubleBuffer)

    /**
     * The span to show after a gesture, starting from `low` to `high`.
     *
     * The fingers are at `at`, from 0 to 1 across. They have moved by `shift`, in widths
     * of the chart, and spread by `zoom`, where 2 shows half as much. It never leaves the
     * data, nor shows less than the average distance between two points.
     */
    fun visible(xs: Numbers, low: Double, high: Double, at: Double, shift: Double, zoom: Double, into: ChartSpan): ChartSpan {
        visible(xs.buffer, xs.size, low, high, at, shift, zoom, into.numbers.buffer)
        return into
    }

    private external fun visible(xs: DoubleBuffer, xsCount: Int, low: Double, high: Double, at: Double, shift: Double, zoom: Double, into: DoubleBuffer)

    /** Where `value` is between `low` and `high`, from 0 to 1. */
    external fun place(value: Double, low: Double, high: Double): Double

    /** What is at `place`, from 0 to 1, between `low` and `high`. */
    external fun value(place: Double, low: Double, high: Double): Double

    /**
     * Writes the round numbers from `low` to `high`, as many as fit in `round`, and gives
     * back how many they are.
     */
    fun ticks(low: Double, high: Double, round: Numbers): Int {
        return ticks(low, high, round.buffer, round.size)
    }

    private external fun ticks(low: Double, high: Double, round: DoubleBuffer, roundCount: Int): Int

    /** As `ticks`, for days: whole days, Mondays, or the first of a month or of a year. */
    fun dates(low: Double, high: Double, round: Numbers): Int {
        return dates(low, high, round.buffer, round.size)
    }

    private external fun dates(low: Double, high: Double, round: DoubleBuffer, roundCount: Int): Int

    /**
     * Writes the line between `low` and `high` and gives back how many points it has.
     *
     * Each point is two numbers, across and up, both from 0 to 1. `points` has room for
     * eight numbers for each pixel across, and four more: when the data has more points
     * than that, the line keeps what a pixel can show, highest and lowest included.
     */
    fun trace(xs: Numbers, ys: Numbers, low: Double, high: Double, bottom: Double, top: Double, points: Numbers): Int {
        require(points !== xs) { "points and xs are the same numbers" }
        require(points !== ys) { "points and ys are the same numbers" }
        return trace(xs.buffer, xs.size, ys.buffer, ys.size, low, high, bottom, top, points.buffer, points.size)
    }

    private external fun trace(xs: DoubleBuffer, xsCount: Int, ys: DoubleBuffer, ysCount: Int, low: Double, high: Double, bottom: Double, top: Double, points: DoubleBuffer, pointsCount: Int): Int

    /** Which of `xs` is closest to `x`; 0 when there are none. */
    fun nearest(xs: Numbers, x: Double): Int {
        return nearest(xs.buffer, xs.size, x)
    }

    private external fun nearest(xs: DoubleBuffer, xsCount: Int, x: Double): Int
}

/** One place to sit. */
data class Seat(
    /** What is written on it, as in "B4". */
    val name: String,
    /** Whether somebody has it. */
    val taken: Boolean,
) {
    companion object : Shape<Seat> {
        override fun read(value: WireValue): Seat {
            val fields = value.fields(2)
            return Seat(
                name = TextShape.read(fields[0]),
                taken = FlagShape.read(fields[1]),
            )
        }

        override fun write(shown: Seat): WireValue = WireValue.Many(listOf(
            TextShape.write(shown.name),
            FlagShape.write(shown.taken),
        ))
    }
}
