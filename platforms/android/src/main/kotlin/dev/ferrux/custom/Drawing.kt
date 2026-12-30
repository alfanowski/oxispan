package dev.ferrux.custom

import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.Size

/**
 * Draws a custom component.
 *
 * The bindings of each component declare the interface to implement: `SeatingPlanDrawing` for a
 * `SeatingPlan`, implemented by an object called `SeatingPlanView`.
 */
interface Drawing<S : Any, E : Report> {
    val component: Component<S>

    /** Draws [shown], as wide as it is given and as high as it needs. [report] tells the core what the user did, once it is finished. */
    @Composable
    fun Draw(shown: S, report: (E) -> Unit, modifier: Modifier)

    /** How many things there are to read aloud. */
    fun partCount(shown: S): Int

    /** One of them, in a drawing of this [size] in pixels. The contract says what about it. */
    fun part(shown: S, index: Int, size: Size, report: (E) -> Unit): Part
}

/** One thing that a screen reader can reach. */
class Part(
    /** What it is. */
    val label: String,
    /** How it is now, if that changes. */
    val value: String? = null,
    /** Where it is, in the drawing. */
    val frame: Rect,
    /** Whether it is the chosen one. */
    val isChosen: Boolean = false,
    /** What a double tap does, if it does something. */
    val activate: (() -> Unit)? = null,
)

/** How a component is read aloud. */
enum class Spoken {
    /** As several things, each found by touch. */
    Parts,

    /** As one thing with many values, which a swipe up or down goes through. */
    Values,
}

/** What a component shows: its name, its voice, and how it crosses. */
interface Component<S> : Shape<S> {
    val name: String
    val spoken: Spoken
    val origin: Origin
}

/**
 * Which contract each side of a component was made from, as a fingerprint.
 *
 * JNI does not notice that a function has got other parameters: it reads whatever is there. So the
 * two are compared before anything of the component is used. [command] writes the bindings again.
 */
class Origin(private val bindings: Long, private val library: () -> Long, private val command: String) {
    /** The fingerprint these bindings were made from, for a dev hello. */
    internal val fingerprint: Long get() = bindings

    /** Stops the app if the Kotlin and the Rust of [component] would not understand each other. */
    internal fun verify(component: String) {
        val same = try {
            library() == bindings
        } catch (_: UnsatisfiedLinkError) {
            false // The library has no component of this name.
        }
        check(same) {
            "the bindings of $component are not those of the Rust library: run `$command`, then build again"
        }
    }
}

/** What a component tells the core. */
interface Report {
    val event: Int
    val values: List<WireValue>
}
