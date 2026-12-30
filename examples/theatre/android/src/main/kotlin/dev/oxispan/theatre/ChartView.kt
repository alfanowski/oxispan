package dev.oxispan.theatre

import android.icu.text.NumberFormat
import android.text.format.DateFormat
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.calculateCentroid
import androidx.compose.foundation.gestures.calculatePan
import androidx.compose.foundation.gestures.calculateZoom
import androidx.compose.foundation.gestures.detectHorizontalDragGestures
import androidx.compose.foundation.layout.Spacer
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshots.Snapshot
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.CacheDrawScope
import androidx.compose.ui.draw.drawWithCache
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.clipRect
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.PointerInputScope
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.layout
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.text.TextLayoutResult
import androidx.compose.ui.text.TextMeasurer
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.drawText
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.dp
import dev.oxispan.custom.Chart
import dev.oxispan.custom.ChartDrawing
import dev.oxispan.custom.ChartEvent
import dev.oxispan.custom.ChartGeometry
import dev.oxispan.custom.ChartSpan
import dev.oxispan.custom.Numbers
import dev.oxispan.custom.Part
import java.time.LocalDate
import java.time.format.DateTimeFormatter
import java.util.Locale
import kotlin.math.ceil
import kotlin.math.max
import kotlin.math.min
import kotlin.math.roundToInt

/**
 * `Chart`: a line, its axes, and the value under a finger.
 *
 * One finger reads the values, two choose how much of them to see. A gesture that only reads draws
 * again what was already measured.
 */
object ChartView : ChartDrawing {
    @Composable
    override fun Draw(shown: Chart, report: (ChartEvent) -> Unit, modifier: Modifier) {
        val view = remember { ChartState() }
        // What it looks at is drawn, not composed: a finger that reads composes nothing again.
        Snapshot.withoutReadObservation { view.follow(shown) }
        val currentReport by rememberUpdatedState(report)
        val haptics = LocalHapticFeedback.current
        val look = Look(
            line = MaterialTheme.colorScheme.primary,
            rule = MaterialTheme.colorScheme.outlineVariant,
            axis = MaterialTheme.typography.labelSmall.copy(color = MaterialTheme.colorScheme.onSurfaceVariant),
            words = MaterialTheme.typography.labelLarge.copy(color = MaterialTheme.colorScheme.onSurface),
            text = rememberTextMeasurer(),
        )
        Spacer(
            modifier
                .layout { measurable, constraints ->
                    val height = min(constraints.maxWidth * SHAPE, TALLEST.toPx()).roundToInt()
                    val placeable = measurable.measure(Constraints.fixed(constraints.maxWidth, height))
                    layout(placeable.width, placeable.height) { placeable.place(0, 0) }
                }
                .pointerInput(view) { detectPinch(view::pinch) }
                .pointerInput(view) {
                    fun read(x: Float) {
                        val before = view.reading
                        view.read(x)
                        if (before != null && view.reading != before) {
                            haptics.performHapticFeedback(HapticFeedbackType.SegmentTick)
                        }
                    }
                    detectHorizontalDragGestures(
                        onDragStart = { read(it.x) },
                        onDragEnd = {
                            view.reading?.let { currentReport(ChartEvent.Read(it)) }
                            view.reading = null
                        },
                        onDragCancel = { view.reading = null },
                    ) { change, _ -> read(change.position.x) }
                }
                .drawWithCache { chart(shown, view, look) },
        )
    }

    override fun partCount(shown: Chart) = shown.xs.size

    override fun part(shown: Chart, index: Int, size: Size, report: (ChartEvent) -> Unit) = Part(
        label = amount(shown, index),
        value = position(shown, index, spoken = true),
        // One node reads them all, so none has a place of its own.
        frame = Rect.Zero,
    )
}

/** What part of the data is on the screen, and what is under the finger. */
@Stable
private class ChartState {
    private lateinit var chart: Chart
    private val answer = ChartSpan()

    var shown by mutableStateOf(0.0..1.0)
        private set
    var reading by mutableStateOf<Int?>(null)

    /** The width of the plot, in pixels, as last drawn. */
    var width = 0f

    // Kept between frames, so that a gesture allocates none.
    val points = Room()
    val up = Room()
    val across = Room()

    /** Shows [next] from now on. Whoever saw everything still does. Whoever had chosen a part keeps it. */
    fun follow(next: Chart) {
        if (::chart.isInitialized && next === chart) return
        val all = all(next)
        shown = if (::chart.isInitialized && shown != all(chart)) {
            ChartGeometry.visible(next.xs, shown.start, shown.endInclusive, 0.5, 0.0, 1.0, answer).range()
        } else {
            all
        }
        reading = reading?.takeIf { it < next.xs.size }
        chart = next
    }

    fun read(x: Float) {
        if (chart.xs.size == 0 || width <= 0f) return
        val place = (x / width).coerceIn(0f, 1f).toDouble()
        val value = ChartGeometry.value(place, shown.start, shown.endInclusive)
        reading = ChartGeometry.nearest(chart.xs, value)
    }

    fun pinch(x: Float, shift: Float, zoom: Float) {
        if (width <= 0f) return
        shown = ChartGeometry.visible(
            chart.xs, shown.start, shown.endInclusive,
            (x / width).toDouble(), (shift / width).toDouble(), zoom.toDouble(), answer,
        ).range()
    }

    private fun all(chart: Chart) = ChartGeometry.whole(chart.xs, answer).range()

    private fun ChartSpan.range() = low..high
}

/** Numbers that are made again only when there have to be more, or fewer. */
private class Room {
    private var numbers = Numbers(0)

    fun of(size: Int): Numbers {
        if (numbers.size != size) numbers = Numbers(size)
        return numbers
    }
}

private class Look(
    val line: Color,
    val rule: Color,
    val axis: TextStyle,
    val words: TextStyle,
    val text: TextMeasurer,
)

/** Measures and traces once for each size and each part shown. What it returns only draws. */
private fun CacheDrawScope.chart(chart: Chart, view: ChartState, look: Look) = run {
    val gap = GAP.toPx()
    val shown = view.shown
    val line = look.text.measure("0", look.axis).size.height
    val top = look.text.measure("0", look.words).size.height + gap
    val height = max(size.height - top - line - gap, 0f)

    val up = ticks(view.up, height, line * 3f) { ChartGeometry.ticks(chart.bottom, chart.top, it) }
    val amounts = up.map { look.text.measure(number(it), look.axis) }
    val width = max(size.width - (amounts.maxOfOrNull { it.size.width } ?: 0) - gap, 0f)
    view.width = width
    val across = ticks(view.across, width, line * 5f) {
        if (chart.days) ChartGeometry.dates(shown.start, shown.endInclusive, it)
        else ChartGeometry.ticks(shown.start, shown.endInclusive, it)
    }
    val names = (if (chart.days) dates(across) else across.map(::number)).map { look.text.measure(it, look.axis) }

    fun x(value: Double) = (ChartGeometry.place(value, shown.start, shown.endInclusive) * width).toFloat()
    fun y(value: Double) = top + ((1 - ChartGeometry.place(value, chart.bottom, chart.top)) * height).toFloat()

    val points = view.points.of(8 * ceil(width).toInt() + 4)
    val count = ChartGeometry.trace(
        chart.xs, chart.ys, shown.start, shown.endInclusive, chart.bottom, chart.top, points,
    )
    val path = Path().apply {
        for (index in 0 until count) {
            val (x, y) = (points[2 * index] * width).toFloat() to top + ((1 - points[2 * index + 1]) * height).toFloat()
            if (index == 0) moveTo(x, y)
            // A single value is a dot: a line that goes nowhere, with round ends.
            if (index > 0 || count == 1) lineTo(x, y)
        }
    }
    val stroke = Stroke(LINE.toPx(), cap = StrokeCap.Round, join = StrokeJoin.Round)

    onDrawBehind {
        up.zip(amounts) { value, words ->
            drawLine(look.rule, Offset(0f, y(value)), Offset(width, y(value)))
            drawText(words, topLeft = Offset(width + gap, y(value) - words.size.height / 2f))
        }
        across.zip(names) { value, words ->
            drawText(words, topLeft = Offset(centred(words, x(value), size.width), top + height + gap))
        }
        val point = view.reading?.takeIf { it < chart.xs.size }
        // Taller than the plot, or the highest and the lowest value would lose half a line.
        clipRect(top = top - DOT.toPx(), right = width, bottom = top + height + DOT.toPx()) {
            if (point != null) {
                val at = x(chart.xs[point])
                drawLine(look.rule, Offset(at, top), Offset(at, top + height))
            }
            drawPath(path, look.line, style = stroke)
            if (point != null) drawCircle(look.line, DOT.toPx(), Offset(x(chart.xs[point]), y(chart.ys[point])))
        }
        if (point != null) {
            val words = look.text.measure("${amount(chart, point)} · ${position(chart, point, spoken = false)}", look.words)
            drawText(words, topLeft = Offset(centred(words, x(chart.xs[point]), size.width), 0f))
        }
    }
}

/** Where words start when they are centred on [x] and stay inside [width]. */
private fun centred(words: TextLayoutResult, x: Float, width: Float) =
    (x - words.size.width / 2f).coerceIn(0f, max(width - words.size.width, 0f))

/** As many marks as there is [room] for, when [each] takes this much. At least two: one says nothing about distance. */
private inline fun ticks(marks: Room, room: Float, each: Float, write: (Numbers) -> Int): List<Double> {
    val round = marks.of(max(2, (room / each).toInt()))
    return List(write(round), round::get)
}

/**
 * Two fingers, wherever the page would scroll: they are seen before the page and before the reading,
 * which stop as soon as there is a second one.
 */
private suspend fun PointerInputScope.detectPinch(onPinch: (x: Float, shift: Float, zoom: Float) -> Unit) =
    awaitEachGesture {
        awaitFirstDown(requireUnconsumed = false, pass = PointerEventPass.Initial)
        do {
            val event = awaitPointerEvent(PointerEventPass.Initial)
            if (event.changes.count { it.pressed && it.previousPressed } > 1) {
                onPinch(event.calculateCentroid(useCurrent = false).x, event.calculatePan().x, event.calculateZoom())
                event.changes.forEach { it.consume() }
            }
        } while (event.changes.any { it.pressed })
    }

private fun number(value: Double): String =
    NumberFormat.getInstance().apply { maximumFractionDigits = 12 }.format(value)

/** A day as the chart counts them: whole, so the same wherever the user is. */
private fun date(day: Double, fields: String): String {
    val locale = Locale.getDefault()
    val pattern = DateFormat.getBestDateTimePattern(locale, fields)
    return LocalDate.ofEpochDay(day.toLong()).format(DateTimeFormatter.ofPattern(pattern, locale))
}

/** No more than what changes from a tick to the next. */
private fun dates(days: List<Double>): List<String> {
    val distance = if (days.size > 1) days[1] - days[0] else 0.0
    val fields = if (distance >= 365) "y" else if (distance >= 28) "MMMyy" else "dMMM"
    return days.map { date(it, fields) }
}

private fun amount(chart: Chart, point: Int) = listOfNotNull(number(chart.ys[point]), chart.unit).joinToString(" ")

private fun position(chart: Chart, point: Int, spoken: Boolean): String {
    val x = chart.xs[point]
    if (chart.days) return date(x, if (spoken) "dMMMMy" else "dMMMy")
    return listOfNotNull(chart.across.takeIf { spoken }, number(x)).joinToString(" ")
}

/** Height for each point of width, up to the tallest. */
private const val SHAPE = 0.6f
private val TALLEST = 320.dp
private val LINE = 2.dp
private val DOT = 5.dp
private val GAP = 6.dp
