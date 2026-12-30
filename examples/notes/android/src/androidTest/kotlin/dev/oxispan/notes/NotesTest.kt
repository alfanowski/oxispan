package dev.oxispan.notes

import androidx.activity.BackEventCompat
import androidx.activity.OnBackPressedDispatcher
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.SemanticsNodeInteraction
import androidx.compose.ui.test.assert
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.assertIsNotEnabled
import androidx.compose.ui.test.hasAnyAncestor
import androidx.compose.ui.test.hasClickAction
import androidx.compose.ui.test.hasContentDescription
import androidx.compose.ui.test.hasScrollToNodeAction
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.isDialog
import androidx.compose.ui.test.isEnabled
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollToNode
import androidx.compose.ui.test.performSemanticsAction
import androidx.compose.ui.test.performTextInput
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.test.swipeDown
import org.junit.Before
import org.junit.Rule
import org.junit.Test

/** The app as a person uses it, from the finger to Rust and back. */
class NotesTest {
    @get:Rule
    val rule = createAndroidComposeRule<MainActivity>()

    private val field = hasSetTextAction()

    @Before
    fun theNotesAreHere() {
        shown(hasText("Shopping list"))
    }

    @Test
    fun goingBack() {
        shown(hasText("Packing")).performClick()
        shown(hasText("Length"))

        // Abandoned half way: still here, and the page still answers.
        back { dispatchOnBackCancelled() }
        shown(hasText("Length")).assertIsDisplayed()

        back { onBackPressed() }
        gone(hasText("Length"))

        // The core followed: the same page opens again, and once.
        shown(hasText("Packing")).performClick()
        shown(hasText("Length"))
        shown(hasContentDescription("Back")).performClick()
        gone(hasText("Length"))
        shown(hasText("Shopping list")).assertIsDisplayed()
    }

    @Test
    fun addingANote() {
        shown(hasContentDescription("Add")).performClick()
        shown(field)
        shown(hasText("Save")).assertIsNotEnabled()

        // Dismissed by hand, it can be opened again, and starts empty.
        shown(field).performTextInput("Forgotten")
        shown(hasText("New note")).performTouchInput { swipeDown(startY = centerY, endY = centerY + 2000f) }
        gone(field)
        shown(hasContentDescription("Add")).performClick()
        shown(field).assert(!hasText("Forgotten"))

        shown(field).performTextInput("Letter to Ada, typed quickly")
        shown(field and hasText("Letter to Ada, typed quickly"))
        shown(hasText("Save") and isEnabled()).performClick()
        gone(field)
        shown(hasText("Letter to Ada, typed quickly"))
    }

    @Test
    fun deletingANote() {
        shown(hasText("Packing")).performClick()
        shown(hasContentDescription("More")).performClick()
        shown(hasText("Delete")).performClick()
        shown(hasText("Delete this note?"))
        shown(inDialog("Delete")).performClick()
        shown(hasText("Shopping list"))
        gone(hasText("Packing"))
    }

    @Test
    fun changingTheSettings() {
        open("Settings")
        shown(hasText("Every day at 09:30."))
        shown(hasText("Remind me to write")).performClick()
        shown(hasText("You will not be reminded."))

        shown(hasText("Template")).performClick()
        shown(hasText("Checklist")).performClick()
        scrollTo(hasContentDescription("Goal")).performSemanticsAction(SemanticsActions.SetProgress) { it(1000f) }
        scrollTo(hasText("A checklist, with a goal of 1000 words."))

        scrollTo(hasText("Delete all notes")).performClick()
        shown(hasText("Delete all notes?"))
        shown(inDialog("Delete all notes")).performClick()
        open("Notes")
        shown(hasText("No notes yet"))
        shown(hasText("Add a note")).performClick()
        shown(field)
    }

    private fun open(tab: String) = shown(hasText(tab) and hasClickAction()).performClick()

    private fun inDialog(button: String) = hasText(button) and hasClickAction() and hasAnyAncestor(isDialog())

    /** The one node that matches, once the core has answered. */
    private fun shown(matcher: SemanticsMatcher): SemanticsNodeInteraction {
        rule.waitUntil(matcher.description, TIMEOUT) { count(matcher) == 1 }
        return rule.onNode(matcher)
    }

    private fun gone(matcher: SemanticsMatcher) =
        rule.waitUntil("no ${matcher.description}", TIMEOUT) { count(matcher) == 0 }

    private fun count(matcher: SemanticsMatcher) = rule.onAllNodes(matcher).fetchSemanticsNodes().size

    /** What is looked for may not be there yet, and then there is nothing to scroll to. */
    private fun scrollTo(matcher: SemanticsMatcher): SemanticsNodeInteraction {
        rule.waitUntil(matcher.description, TIMEOUT) {
            runCatching { rule.onNode(hasScrollToNodeAction()).performScrollToNode(matcher) }.isSuccess
        }
        return shown(matcher)
    }

    /** A back gesture from the left edge that gets half way, and then [ends]. */
    private fun back(ends: OnBackPressedDispatcher.() -> Unit) {
        fun at(progress: Float) = BackEventCompat(progress, 0f, progress, BackEventCompat.EDGE_LEFT)
        val dispatcher = rule.activity.onBackPressedDispatcher
        rule.runOnUiThread { dispatcher.dispatchOnBackStarted(at(0f)) }
        rule.runOnUiThread { dispatcher.dispatchOnBackProgressed(at(0.5f)) }
        rule.waitForIdle()
        rule.runOnUiThread { dispatcher.ends() }
        rule.waitForIdle()
    }

    private companion object {
        const val TIMEOUT = 5_000L
    }
}
