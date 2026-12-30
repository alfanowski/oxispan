package dev.oxispan

import androidx.activity.ComponentActivity
import androidx.compose.material3.MaterialExpressiveTheme
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.assert
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.assertIsOff
import androidx.compose.ui.test.assertIsOn
import androidx.compose.ui.test.assertIsSelected
import androidx.compose.ui.test.hasAnyAncestor
import androidx.compose.ui.test.hasClickAction
import androidx.compose.ui.test.hasContentDescription
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.isDialog
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performSemanticsAction
import androidx.compose.ui.test.performTextInput
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.test.click
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import java.time.LocalDate

/** The input words on Android, driven from a tree built out of ops, not from the notes app. */
class InputsTest {
    @get:Rule
    val rule = createAndroidComposeRule<ComponentActivity>()

    private val events = mutableListOf<Event>()
    private lateinit var show: (Batch) -> Unit
    private val renderer = Renderer(
        open = { _, applied ->
            show = applied
            object : Link {
                override fun send(event: Event) {
                    events += event
                }

                override fun save(): ByteArray? = null

                override fun stop() = Unit
            }
        },
    )
    private var sequence = 0uL

    private fun launch(extra: MutableList<Op>.() -> Unit) {
        val ops = mutableListOf(
            Op.Create(1, Kind.Stack),
            Op.Create(2, Kind.Page, Props(title = "Page")),
            Op.Create(3, Kind.Section),
            Op.Place(0, 1, null),
            Op.Place(1, 2, null),
            Op.Place(2, 3, null),
        ).apply(extra)
        show(Batch(++sequence, ops))
        rule.setContent { MaterialExpressiveTheme { Screen(renderer) } }
    }

    private fun apply(vararg ops: Op) = show(Batch(++sequence, ops.toList()))

    private fun sent(expected: Event) = events.any { it.bytes().contentEquals(expected.bytes()) }

    /** What moves is let finish first, or a slow emulator runs out of real time in the middle of it. */
    private fun await(expected: Event) {
        rule.waitForIdle()
        rule.waitUntil("event ${expected.bytes().toList()}", TIMEOUT) { sent(expected) }
    }

    @Test
    fun anEditorIsMultilineAndKeepsTheRuleOfAField() {
        launch {
            add(Op.Create(4, Kind.Editor, Props(title = "Body")))
            add(Op.Place(3, 4, null))
            add(Op.Write(4, "First\nSecond", 0uL))
        }
        rule.onNode(hasSetTextAction() and hasText("First\nSecond")).performTextInput("\nThird")
        await(Event.TextEdited(4, "First\nSecond\nThird", 1uL))
        rule.onNode(hasSetTextAction() and hasText("First\nSecond\nThird")).assertExists()
        apply(Op.Write(4, "Late", 0uL))
        rule.waitForIdle()
        rule.onNode(hasSetTextAction() and hasText("First\nSecond\nThird")).assertExists()
    }

    @Test
    fun aPageSearchOpensFromTheBarAndBackEmptiesIt() {
        launch {
            add(Op.Create(4, Kind.Search))
            add(Op.Place(2, 4, null))
        }
        rule.onNode(hasText("Page")).assertExists()
        rule.onNode(hasSetTextAction()).assertDoesNotExist()
        val search = rule.activity.getString(android.R.string.search_go)
        rule.onNode(hasContentDescription(search) and hasClickAction()).performClick()
        rule.waitForIdle()
        rule.onNode(hasSetTextAction()).assert(hasContentDescription(search))
        rule.onNode(hasSetTextAction()).performTextInput("notes")
        await(Event.TextEdited(4, "notes", 1uL))
        rule.waitForIdle()
        rule.runOnUiThread { rule.activity.onBackPressedDispatcher.onBackPressed() }
        await(Event.TextEdited(4, "", 2uL))
        rule.onNode(hasSetTextAction() and hasText("notes")).assertDoesNotExist()
        rule.onNode(hasText("Page")).assertExists()
    }

    @Test
    fun aQueryAlreadyThereOpensTheSearch() {
        launch {
            add(Op.Create(4, Kind.Search))
            add(Op.Place(2, 4, null))
            add(Op.Write(4, "notes", 0uL))
        }
        rule.onNode(hasSetTextAction() and hasText("notes")).assertExists()
        rule.onNode(hasText("Page")).assertDoesNotExist()
    }

    @Test
    fun aRangeSliderHasTwoEndsAndReportsItsSpanWhenLetGo() {
        launch {
            add(Op.Create(4, Kind.RangeSlider, Props(title = "Price", span = 0.2..0.8)))
            add(Op.Place(3, 4, null))
        }
        val ends = rule.onAllNodes(SemanticsMatcher.keyIsDefined(SemanticsProperties.ProgressBarRangeInfo))
        ends.assertCountEquals(2)
        ends[0].performSemanticsAction(SemanticsActions.SetProgress) { it(0.4f) }
        await(Event.Spanned(4, 0.4f.toDouble(), 0.8f.toDouble()))
    }

    @Test
    fun aDateRangeOpensTheDateRangePickerDialog() {
        val period = Period(LocalDate.of(2026, 12, 1), LocalDate.of(2026, 12, 10))
        launch {
            add(Op.Create(4, Kind.DateRange, Props(title = "Trip", period = period)))
            add(Op.Place(3, 4, null))
        }
        rule.onNode(hasText("Trip") and hasClickAction()).performClick()
        rule.waitForIdle()
        assertTrue(rule.onAllNodes(isDialog()).fetchSemanticsNodes().isNotEmpty())
        val cancel = rule.activity.getString(android.R.string.cancel)
        rule.onNode(hasText(cancel) and hasClickAction() and hasAnyAncestor(isDialog())).performClick()
        rule.waitForIdle()
        assertTrue(rule.onAllNodes(isDialog()).fetchSemanticsNodes().isEmpty())
        assertTrue(events.isEmpty())
    }

    @Test
    fun filtersChooseAnyNumberOfOptions() {
        launch {
            add(
                Op.Create(
                    4,
                    Kind.Filters,
                    Props(title = "Tags", options = listOf("One", "Two", "Three"), chosen = listOf(0L)),
                ),
            )
            add(Op.Place(3, 4, null))
        }
        rule.onNode(hasText("One") and hasClickAction()).assertIsSelected()
        rule.onNode(hasText("Two") and hasClickAction()).performClick()
        await(Event.Chosen(4, listOf(0L, 1L)))
        rule.onNode(hasText("Two") and hasClickAction()).assertIsSelected()
        rule.onNode(hasText("One") and hasClickAction()).performClick()
        await(Event.Chosen(4, listOf(1L)))
    }

    @Test
    fun tokensAreRemovedAndAHalfTypedOneIsCommittedOnFocusLoss() {
        launch {
            add(Op.Create(4, Kind.Tokens, Props(title = "Keywords", tokens = listOf("draft"))))
            add(Op.Place(3, 4, null))
            add(Op.Create(5, Kind.Field, Props(title = "Other")))
            add(Op.Place(3, 5, 4))
        }
        val chip = rule.onNode(hasText("draft") and hasClickAction())
        val remove = rule.activity.getString(R.string.oxispan_remove)
        assertEquals(remove, chip.fetchSemanticsNode().config[SemanticsActions.OnClick].label)
        chip.performClick()
        await(Event.TokensEdited(4, emptyList()))
        rule.onNode(hasText("draft")).assertDoesNotExist()

        val fields = rule.onAllNodes(hasSetTextAction())
        fields[0].performTextInput("notes")
        fields[1].performTouchInput { click() }
        await(Event.TokensEdited(4, listOf("notes")))
        rule.onNode(hasText("notes") and hasClickAction()).assertExists()
    }

    @Test
    fun toggleActionsTurnInThePageInTheBarAndInAMenu() {
        launch {
            add(
                Op.Create(
                    4,
                    Kind.Action,
                    Props(title = "Favourite", symbol = Symbol.Favorite, role = Role.Primary, on = false),
                ),
            )
            add(Op.Place(2, 4, null))
            add(Op.Create(5, Kind.Menu, Props(title = "More")))
            add(Op.Place(2, 5, null))
            add(Op.Create(6, Kind.Action, Props(title = "Pin", on = true)))
            add(Op.Place(5, 6, null))
            add(Op.Create(7, Kind.Action, Props(title = "Lock", on = false)))
            add(Op.Place(3, 7, null))
        }
        rule.onNode(hasText("Lock")).assertIsOff().performClick()
        await(Event.Toggled(7, true))
        rule.onNode(hasText("Lock")).assertIsOn()

        rule.onNode(hasText("Favourite").or(hasContentDescription("Favourite"))).performClick()
        await(Event.Toggled(4, true))

        rule.onNode(hasContentDescription("More")).performClick()
        rule.onNode(hasText("Pin") and hasClickAction()).performClick()
        await(Event.Toggled(6, false))
        assertFalse(events.any { it.bytes().contentEquals(Event.Activated(4).bytes()) })
    }

    @Test
    fun aToggleActionAsksBeforeTurningOnEveryPath() {
        launch {
            add(Op.Create(4, Kind.Action, Props(title = "Archive", on = false)))
            add(Op.Place(3, 4, null))
            add(Op.Create(5, Kind.Confirm, Props(title = "Archive it?")))
            add(Op.Place(4, 5, null))
            add(
                Op.Create(
                    6,
                    Kind.Action,
                    Props(title = "Favourite", symbol = Symbol.Favorite, role = Role.Primary, on = false),
                ),
            )
            add(Op.Place(2, 6, null))
            add(Op.Create(7, Kind.Confirm, Props(title = "Favourite it?")))
            add(Op.Place(6, 7, null))
            add(Op.Create(8, Kind.Menu, Props(title = "More")))
            add(Op.Place(2, 8, null))
            add(Op.Create(9, Kind.Action, Props(title = "Pin", on = true)))
            add(Op.Place(8, 9, null))
            add(Op.Create(10, Kind.Confirm, Props(title = "Pin it?")))
            add(Op.Place(9, 10, null))
        }
        // In the page.
        rule.onNode(hasText("Archive")).performClick()
        rule.onNode(hasText("Archive it?") and hasAnyAncestor(isDialog())).assertExists()
        rule.waitForIdle()
        assertFalse(sent(Event.Toggled(4, true)))
        val cancel = rule.activity.getString(android.R.string.cancel)
        rule.onNode(hasText(cancel) and hasClickAction() and hasAnyAncestor(isDialog())).performClick()
        rule.waitForIdle()
        assertFalse(sent(Event.Toggled(4, true)))
        rule.onNode(hasText("Archive")).performClick()
        rule.onNode(hasText("Archive") and hasClickAction() and hasAnyAncestor(isDialog())).performClick()
        await(Event.Toggled(4, true))

        // In the bar.
        rule.onNode(hasText("Favourite").or(hasContentDescription("Favourite"))).performClick()
        rule.onNode(hasText("Favourite it?") and hasAnyAncestor(isDialog())).assertExists()
        rule.onNode(hasText("Favourite") and hasClickAction() and hasAnyAncestor(isDialog())).performClick()
        await(Event.Toggled(6, true))

        // In a menu.
        rule.onNode(hasContentDescription("More")).performClick()
        rule.onNode(hasText("Pin") and hasClickAction()).performClick()
        rule.onNode(hasText("Pin it?") and hasAnyAncestor(isDialog())).assertExists()
        rule.onNode(hasText("Pin") and hasClickAction() and hasAnyAncestor(isDialog())).performClick()
        await(Event.Toggled(9, false))
    }

    @Test
    fun aWordAndroidLacksShowsItsElsewhereChild() {
        launch {
            add(Op.Create(4, Kind.Calendar))
            add(Op.Place(3, 4, null))
            add(Op.Create(5, Kind.Elsewhere))
            add(Op.Place(4, 5, null))
            add(Op.Create(6, Kind.Text, Props(title = "Only on iOS")))
            add(Op.Place(5, 6, null))
        }
        rule.onNode(hasText("Only on iOS")).assertExists()
    }

    private companion object {
        const val TIMEOUT = 5_000L
    }
}
