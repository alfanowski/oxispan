package dev.oxispan.theatre

import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.SemanticsNodeInteraction
import androidx.compose.ui.test.hasClickAction
import androidx.compose.ui.test.hasContentDescription
import androidx.compose.ui.test.hasScrollToNodeAction
import androidx.compose.ui.test.hasStateDescription
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.isDisplayed
import androidx.compose.ui.test.isSelected
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollToNode
import androidx.compose.ui.test.performSemanticsAction
import org.junit.Rule
import org.junit.Test

/** The app's own component and the framework's, from the finger to Rust and back. */
class TheatreTest {
    @get:Rule
    val rule = createAndroidComposeRule<MainActivity>()

    @Test
    fun reservingASeat() {
        val seat = hasContentDescription("A3")
        shown(seat)
        reserveIsThere(false) // It floats only when there is something to reserve.

        // A click is a touch in the middle of the seat, which Rust turns into a seat again.
        shown(seat and hasStateDescription("Free")).performClick()
        shown(hasText("Seat A3."))
        shown(seat and isSelected())

        reserveIsThere(true)
        rule.onNode(reserve).performClick()
        shown(seat and hasStateDescription("Taken") and !hasClickAction())
        shown(hasText("Choose a free seat."))
    }

    @Test
    fun aTakenSeatStaysAsItIs() {
        shown(hasContentDescription("A1") and hasStateDescription("Taken")).performClick()
        rule.waitForIdle()
        shown(hasText("Choose a free seat."))
    }

    @Test
    fun goingThroughTheValuesOfTheChart() {
        val chart = hasContentDescription("Sold each day")
        rule.waitUntil("the page", TIMEOUT) { count(hasScrollToNodeAction()) == 1 }
        rule.onNode(hasScrollToNodeAction()).performScrollToNode(chart)
        shown(chart and says("4 seats")).performSemanticsAction(SemanticsActions.SetProgress) { it(6f) }
        shown(chart and says("11 seats"))
    }

    private val reserve = hasClickAction() and hasText("Reserve")

    private fun says(value: String) = SemanticsMatcher("says $value") {
        it.config.getOrElseNullable(SemanticsProperties.StateDescription) { null }?.startsWith(value) == true
    }

    /** The one node that matches, once the core has answered. */
    private fun shown(matcher: SemanticsMatcher): SemanticsNodeInteraction {
        rule.waitUntil(matcher.description, TIMEOUT) { count(matcher) == 1 }
        return rule.onNode(matcher)
    }

    /** Material keeps a hidden button in the tree, with no size and no place. */
    private fun reserveIsThere(there: Boolean) =
        rule.waitUntil("the button: $there", TIMEOUT) { rule.onNode(reserve).isDisplayed() == there }

    private fun count(matcher: SemanticsMatcher) = rule.onAllNodes(matcher).fetchSemanticsNodes().size

    private companion object {
        const val TIMEOUT = 5_000L
    }
}
