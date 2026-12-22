// Written by `cargo run -p theatre --bin bindings` from the Rust declaration. Change that, not this.
package dev.ferrux.custom

import dev.ferrux.theatre.SeatingPlanView
import java.nio.DoubleBuffer

/** Everything that draws a component of this app. */
object Drawings {
    val all: List<Drawing<*, *>> = listOf(
        ChartView,
        SeatingPlanView,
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
