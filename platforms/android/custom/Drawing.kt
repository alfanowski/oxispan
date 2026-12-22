package dev.ferrux.custom

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.layout.Layout
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.semantics.ProgressBarRangeInfo
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.onClick
import androidx.compose.ui.semantics.progressBarRangeInfo
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.setProgress
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.toSize
import kotlin.math.ceil
import kotlin.math.floor
import kotlin.math.roundToInt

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
}

/** What a component tells the core. */
interface Report {
    val event: Int
    val values: List<WireValue>
}

/**
 * `Custom`: a title, and under it whatever the app draws.
 *
 * [component] and [data] are what the node says, [drawings] what the app registered: `Drawings.all`,
 * from its bindings.
 */
@Composable
fun CustomItem(
    title: String,
    component: String,
    data: WireValue,
    drawings: List<Drawing<*, *>>,
    report: (Report) -> Unit,
    modifier: Modifier = Modifier,
) {
    val drawing = drawings.firstOrNull { it.component.name == component }
        ?: error("nothing draws $component: the app has to register `Drawings.all`")
    Item(title, data, drawing, report, modifier)
}

@Composable
private fun <S : Any, E : Report> Item(
    title: String,
    data: WireValue,
    drawing: Drawing<S, E>,
    report: (E) -> Unit,
    modifier: Modifier,
) {
    val shown = remember(data, drawing) { drawing.component.read(data) }
    Column(modifier, Arrangement.spacedBy(12.dp)) {
        when (drawing.component.spoken) {
            Spoken.Parts -> {
                Title(title, Modifier.semantics { heading() })
                Parts(shown, drawing, report)
            }
            Spoken.Values -> {
                Title(title, Modifier.clearAndSetSemantics {})
                Values(title, shown, drawing, report)
            }
        }
    }
}

@Composable
private fun Title(title: String, modifier: Modifier) =
    Text(title, modifier, style = MaterialTheme.typography.titleMedium)

/** One node with many values. TalkBack goes through them as it does with a slider. */
@Composable
private fun <S : Any, E : Report> Values(title: String, shown: S, drawing: Drawing<S, E>, report: (E) -> Unit) {
    var chosen by remember { mutableIntStateOf(0) }
    val last = drawing.partCount(shown) - 1
    val position = chosen.coerceIn(0, last.coerceAtLeast(0))
    val voice = Modifier.clearAndSetSemantics {
        contentDescription = title
        if (last >= 0) {
            val part = drawing.part(shown, position, Size.Zero, report)
            stateDescription = listOfNotNull(part.label, part.value).joinToString()
        }
        if (last > 0) {
            progressBarRangeInfo = ProgressBarRangeInfo(position.toFloat(), 0f..last.toFloat(), last - 1)
            setProgress { target ->
                // Between two values TalkBack asks for less than a step: it still means the next one.
                val step = if (target > position) ceil(target) else floor(target)
                val next = step.toInt().coerceIn(0, last)
                (next != position).also { chosen = next }
            }
        }
    }
    drawing.Draw(shown, report, voice)
}

/** A node for each part, over the drawing. They only speak: a finger goes through them. */
@Composable
private fun <S : Any, E : Report> Parts(shown: S, drawing: Drawing<S, E>, report: (E) -> Unit) {
    var size by remember { mutableStateOf(Size.Zero) }
    Box {
        drawing.Draw(shown, report, Modifier.onSizeChanged { size = it.toSize() }.clearAndSetSemantics {})
        if (size == Size.Zero) return@Box
        val parts = remember(shown, drawing, report, size) {
            List(drawing.partCount(shown)) { drawing.part(shown, it, size, report) }
        }
        Layout(
            content = { for (part in parts) Box(Modifier.voice(part)) },
            modifier = Modifier.matchParentSize(),
        ) { voices, constraints ->
            val placed = voices.mapIndexed { index, voice ->
                val frame = parts[index].frame
                voice.measure(Constraints.fixed(frame.width.roundToInt(), frame.height.roundToInt()))
            }
            layout(constraints.maxWidth, constraints.maxHeight) {
                placed.forEachIndexed { index, voice ->
                    val frame = parts[index].frame
                    voice.place(frame.left.roundToInt(), frame.top.roundToInt())
                }
            }
        }
    }
}

private fun Modifier.voice(part: Part) = semantics {
    contentDescription = part.label
    part.value?.let { stateDescription = it }
    if (part.isChosen) selected = true
    part.activate?.let { activate ->
        onClick {
            activate()
            true
        }
    }
}
