package dev.oxispan.theatre

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.drawscope.Fill
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.unit.dp
import dev.oxispan.custom.Part
import dev.oxispan.custom.SeatingPlan
import dev.oxispan.custom.SeatingPlanDrawing
import dev.oxispan.custom.SeatingPlanEvent
import dev.oxispan.custom.SeatingPlanGeometry
import dev.oxispan.custom.SeatingPlanPlace

/** `SeatingPlan`: free seats are outlines, taken ones are full, the chosen one has the app's colour. */
object SeatingPlanView : SeatingPlanDrawing {
    @Composable
    override fun Draw(shown: SeatingPlan, report: (SeatingPlanEvent) -> Unit, modifier: Modifier) {
        if (shown.seats.isEmpty()) return
        val currentReport by rememberUpdatedState(report)
        val haptics = LocalHapticFeedback.current
        val colors = MaterialTheme.colorScheme
        val place = remember { SeatingPlanPlace() }
        Canvas(
            modifier
                .fillMaxWidth()
                .aspectRatio(1 / SeatingPlanGeometry.height(shown.seats.size, shown.columns).toFloat())
                .pointerInput(shown) {
                    detectTapGestures { finger ->
                        val (left, top) = finger / size.width.toFloat()
                        val seat = SeatingPlanGeometry.touched(left.toDouble(), top.toDouble(), shown.seats.size, shown.columns)
                        if (shown.seats.getOrNull(seat)?.taken == false) {
                            haptics.performHapticFeedback(HapticFeedbackType.SegmentTick)
                            currentReport(SeatingPlanEvent.Chosen(seat))
                        }
                    }
                },
        ) {
            val outline = Stroke(1.dp.toPx())
            shown.seats.forEachIndexed { index, seat ->
                val frame = frame(index, shown.columns, size.width, place)
                val (color, style) = when {
                    index == shown.chosen -> colors.primary to Fill
                    seat.taken -> colors.surfaceContainerHighest to Fill
                    else -> colors.outline to outline
                }
                drawRoundRect(color, frame.topLeft, frame.size, CornerRadius(frame.width / 4), style)
            }
        }
    }

    override fun partCount(shown: SeatingPlan) = shown.seats.size

    override fun part(shown: SeatingPlan, index: Int, size: Size, report: (SeatingPlanEvent) -> Unit): Part {
        val seat = shown.seats[index]
        return Part(
            label = seat.name,
            value = if (seat.taken) "Taken" else "Free",
            frame = frame(index, shown.columns, size.width, SeatingPlanPlace()),
            isChosen = index == shown.chosen,
            activate = if (seat.taken) null else ({ report(SeatingPlanEvent.Chosen(index)) }),
        )
    }

    private fun frame(seat: Int, columns: Int, width: Float, into: SeatingPlanPlace): Rect {
        val place = SeatingPlanGeometry.place(seat, columns, into)
        val corner = Offset(place.left.toFloat(), place.top.toFloat()) * width
        return Rect(corner, Size(place.side.toFloat(), place.side.toFloat()) * width)
    }
}
