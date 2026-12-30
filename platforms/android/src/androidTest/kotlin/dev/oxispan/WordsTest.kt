package dev.oxispan

import androidx.activity.ComponentActivity
import androidx.compose.material3.MaterialExpressiveTheme
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.test.ComposeTimeoutException
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.assert
import androidx.compose.ui.test.assertIsNotDisplayed
import androidx.compose.ui.test.click
import androidx.compose.ui.test.hasAnyAncestor
import androidx.compose.ui.test.hasClickAction
import androidx.compose.ui.test.hasContentDescription
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.isDialog
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import androidx.compose.ui.test.longClick
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.test.swipeDown
import androidx.compose.ui.unit.dp
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test

/** The collection and feedback words on Android, driven from a tree built out of ops. */
class WordsTest {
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

    private fun launch(vararg ops: Op) {
        show(Batch(++sequence, ops.toList()))
        rule.setContent { MaterialExpressiveTheme { Screen(renderer) } }
        rule.waitForIdle()
    }

    private fun apply(vararg ops: Op) = show(Batch(++sequence, ops.toList()))

    private fun sent(expected: Event) = events.any { it.bytes().contentEquals(expected.bytes()) }

    /**
     * What moves is let finish first: waiting for the event alone gives the clock one frame a turn, and a slow
     * emulator runs out of real time in the middle of a transition.
     */
    private fun await(expected: Event) {
        rule.waitForIdle()
        try {
            rule.waitUntil(timeoutMillis = TIMEOUT) { sent(expected) }
        } catch (late: ComposeTimeoutException) {
            fun Node.show(): String = "$kind $id${if (left) " left" else ""}${children.map { it.show() }}"
            throw AssertionError(
                "no ${expected.bytes().toList()}; sent ${events.map { it.bytes().toList() }}; " +
                    "tree ${renderer.start?.show()}; closing ${rule.activity.isFinishing}",
                late,
            )
        }
    }

    private fun page(id: NodeId, title: String) = Op.Create(id, Kind.Page, Props(title = title))

    @Test
    fun aGridNamesItsCellsOpensOneAndStandsBesideASection() {
        launch(
            Op.Create(1, Kind.Stack),
            page(2, "Page"),
            Op.Place(0, 1, null),
            Op.Place(1, 2, null),
            Op.Create(3, Kind.Section),
            Op.Create(4, Kind.Text, Props(title = "Before")),
            Op.Place(2, 3, null),
            Op.Place(3, 4, null),
            Op.Create(5, Kind.Grid),
            Op.Place(2, 5, 3),
            Op.Create(6, Kind.Row, Props(title = "Alpha", opens = true, symbol = Symbol.Document)),
            Op.Place(5, 6, null),
            Op.Create(7, Kind.Row, Props(title = "Beta", symbol = Symbol.Document)),
            Op.Place(5, 7, 6),
        )
        rule.onNode(hasText("Before")).assertExists()
        rule.onNode(hasText("Alpha") and hasClickAction()).performClick()
        await(Event.Activated(6))
        rule.onNode(hasText("Beta")).assertExists()
    }

    @Test
    fun aCarouselOpensItsCellsAndFollowsTheirOrder() {
        launch(
            Op.Create(1, Kind.Stack),
            page(2, "Page"),
            Op.Place(0, 1, null),
            Op.Place(1, 2, null),
            Op.Create(3, Kind.Carousel),
            Op.Place(2, 3, null),
            Op.Create(4, Kind.Row, Props(title = "Slide 1", opens = true, symbol = Symbol.Document)),
            Op.Place(3, 4, null),
            Op.Create(5, Kind.Row, Props(title = "Slide 2", symbol = Symbol.Document)),
            Op.Place(3, 5, 4),
        )
        rule.onNode(hasText("Slide 1") and hasClickAction()).performClick()
        await(Event.Activated(4))
        apply(Op.Place(3, 4, 5))
        rule.onNode(hasText("Slide 2")).assertExists()
        rule.onNode(hasText("Slide 1")).assertExists()
    }

    @Test
    fun pagesReportASettledSwipeAndNotTheCoreMovingThem() {
        launch(
            Op.Create(1, Kind.Pages, Props(selected = 0L)),
            page(2, "First"),
            page(3, "Second"),
            Op.Place(0, 1, null),
            Op.Place(1, 2, null),
            Op.Place(1, 3, 2),
        )
        rule.onNode(hasText("Second") and hasClickAction()).performClick()
        await(Event.Selected(1, 1L))
        apply(Op.Set(1, Prop.Selected(0L)))
        rule.waitForIdle()
        assertTrue(!sent(Event.Selected(1, 0L)))
    }

    @Test
    fun progressSaysItsTitleAndHowFullItIs() {
        launch(
            Op.Create(1, Kind.Stack),
            page(2, "Page"),
            Op.Place(0, 1, null),
            Op.Place(1, 2, null),
            Op.Create(3, Kind.Section),
            Op.Place(2, 3, null),
            Op.Create(4, Kind.Progress, Props(title = "Upload", amount = 0.25)),
            Op.Place(3, 4, null),
        )
        rule.onNode(
            hasContentDescription("Upload") and SemanticsMatcher.keyIsDefined(SemanticsProperties.ProgressBarRangeInfo),
        ).assertExists()
    }

    @Test
    fun aPullAsksTheRefreshableCollectionAgain() {
        launch(
            Op.Create(1, Kind.Stack),
            page(2, "Page"),
            Op.Place(0, 1, null),
            Op.Place(1, 2, null),
            Op.Create(3, Kind.List, Props(refreshing = false)),
            Op.Place(2, 3, null),
            Op.Create(4, Kind.Row, Props(title = "Note")),
            Op.Place(3, 4, null),
        )
        // Material asks for a pull much longer than a row is tall.
        rule.onNode(hasText("Note")).performTouchInput { swipeDown(endY = bottom + 300.dp.toPx()) }
        await(Event.Refreshed(3))
    }

    @Test
    fun rowActionsOpenOnALongPressAndAreCustomActionsAndAskBeforeDestroying() {
        launch(
            Op.Create(1, Kind.Stack),
            page(2, "Page"),
            Op.Place(0, 1, null),
            Op.Place(1, 2, null),
            Op.Create(3, Kind.List),
            Op.Place(2, 3, null),
            Op.Create(4, Kind.Row, Props(title = "Note")),
            Op.Place(3, 4, null),
            Op.Create(5, Kind.Action, Props(title = "Edit", symbol = Symbol.Edit)),
            Op.Place(4, 5, null),
            Op.Create(6, Kind.Action, Props(title = "Delete", role = Role.Destructive)),
            Op.Place(4, 6, 5),
            Op.Create(7, Kind.Confirm, Props(title = "Delete it?")),
            Op.Place(6, 7, null),
        )
        val labels = rule.onNode(hasText("Note")).fetchSemanticsNode()
            .config[SemanticsActions.CustomActions].map { it.label }
        assertEquals(listOf("Edit", "Delete"), labels)

        rule.onNode(hasText("Note")).performTouchInput { longClick() }
        rule.waitForIdle()
        rule.onNode(hasText("Edit") and hasClickAction()).performClick()
        await(Event.Activated(5))
        rule.waitForIdle()
        rule.onNode(hasText("Note")).assertExists()

        rule.onNode(hasText("Note")).performTouchInput { longClick() }
        rule.waitForIdle()
        rule.onNode(hasText("Delete") and hasClickAction()).performClick()
        rule.onNode(hasText("Delete it?") and hasAnyAncestor(isDialog())).assertExists()
        val cancel = rule.activity.getString(android.R.string.cancel)
        rule.onNode(hasText(cancel) and hasClickAction() and hasAnyAncestor(isDialog())).performClick()
        rule.waitForIdle()
        assertTrue(!sent(Event.Activated(6)))
        rule.onNode(hasText("Note")).assertExists()

        rule.onNode(hasText("Note")).performTouchInput { longClick() }
        rule.waitForIdle()
        rule.onNode(hasText("Delete") and hasClickAction()).performClick()
        rule.onNode(hasText("Delete") and hasClickAction() and hasAnyAncestor(isDialog())).performClick()
        await(Event.Activated(6))
        rule.waitForIdle()
        assertEquals(1, events.count { it.bytes().contentEquals(Event.Activated(6).bytes()) })
    }

    @Test
    fun aTapStillOpensARowThatOpensAndALongPressOpensItsActions() {
        launch(
            Op.Create(1, Kind.Stack),
            page(2, "Page"),
            Op.Place(0, 1, null),
            Op.Place(1, 2, null),
            Op.Create(3, Kind.List),
            Op.Place(2, 3, null),
            Op.Create(4, Kind.Row, Props(title = "Note", opens = true)),
            Op.Place(3, 4, null),
            Op.Create(5, Kind.Action, Props(title = "Edit", symbol = Symbol.Edit)),
            Op.Place(4, 5, null),
        )
        rule.onNode(hasText("Note") and hasClickAction()).performClick()
        await(Event.Activated(4))
        rule.waitForIdle()
        rule.onNode(hasText("Edit") and hasClickAction()).assertDoesNotExist()

        rule.onNode(hasText("Note")).performTouchInput { longClick() }
        rule.waitForIdle()
        rule.onNode(hasText("Edit") and hasClickAction()).assertExists()
        assertEquals(1, events.size)
    }

    @Test
    fun aCellsMenuOpensAtTheCell() {
        launch(
            Op.Create(1, Kind.Stack),
            page(2, "Page"),
            Op.Place(0, 1, null),
            Op.Place(1, 2, null),
            Op.Create(3, Kind.Grid),
            Op.Place(2, 3, null),
            Op.Create(4, Kind.Row, Props(title = "Alpha")),
            Op.Place(3, 4, null),
            Op.Create(5, Kind.Row, Props(title = "Beta")),
            Op.Place(3, 5, 4),
            Op.Create(6, Kind.Action, Props(title = "Edit")),
            Op.Place(5, 6, null),
        )
        fun left(matcher: SemanticsMatcher) = rule.onNode(matcher).fetchSemanticsNode().positionOnScreen.x
        assertTrue("the cells are side by side", left(hasText("Beta")) > left(hasText("Alpha")))
        rule.onNode(hasText("Beta")).performTouchInput { longClick() }
        rule.waitForIdle()
        val menu = left(hasText("Edit") and hasClickAction())
        assertTrue("the menu is at $menu", menu > left(hasText("Alpha")))
    }

    @Test
    fun theButtonAPageIsForGoesAwayWhenItCannotBeUsed() {
        launch(
            Op.Create(1, Kind.Stack),
            page(2, "Page"),
            Op.Place(0, 1, null),
            Op.Place(1, 2, null),
            Op.Create(3, Kind.Action, Props(title = "Write", role = Role.Primary)),
            Op.Place(2, 3, null),
        )
        val button = hasText("Write") and hasClickAction()
        val place = rule.onNode(button).fetchSemanticsNode().boundsInRoot.center
        apply(Op.Set(3, Prop.Enabled(false)))
        rule.waitForIdle()
        rule.onNode(button).assertIsNotDisplayed()
        rule.onRoot().performTouchInput { click(place) }
        rule.waitForIdle()
        assertTrue(events.isEmpty())

        apply(Op.Set(3, Prop.Enabled(true)))
        rule.waitForIdle()
        rule.onNode(button).performClick()
        await(Event.Activated(3))
    }

    @Test
    fun aRowThatLeadsNowhereReachesItsActionsOnClick() {
        launch(
            Op.Create(1, Kind.Stack),
            page(2, "Page"),
            Op.Place(0, 1, null),
            Op.Place(1, 2, null),
            Op.Create(3, Kind.List),
            Op.Place(2, 3, null),
            Op.Create(4, Kind.Row, Props(title = "Note")),
            Op.Place(3, 4, null),
            Op.Create(5, Kind.Action, Props(title = "Edit", symbol = Symbol.Edit)),
            Op.Place(4, 5, null),
        )
        rule.onNode(hasText("Note") and hasClickAction()).performClick()
        rule.onNode(hasText("Edit") and hasClickAction()).performClick()
        await(Event.Activated(5))
    }

    @Test
    fun aRowWhoseActionsAreAllDisabledHasNoMenu() {
        launch(
            Op.Create(1, Kind.Stack),
            page(2, "Page"),
            Op.Place(0, 1, null),
            Op.Place(1, 2, null),
            Op.Create(3, Kind.List),
            Op.Place(2, 3, null),
            Op.Create(4, Kind.Row, Props(title = "Note")),
            Op.Place(3, 4, null),
            Op.Create(5, Kind.Action, Props(title = "Edit", enabled = false)),
            Op.Place(4, 5, null),
        )
        rule.onNode(hasText("Note")).assert(SemanticsMatcher.keyNotDefined(SemanticsActions.OnLongClick))
        rule.onNode(hasText("Note")).performTouchInput { longClick() }
        rule.waitForIdle()
        rule.onNode(hasText("Edit") and hasClickAction()).assertDoesNotExist()
    }

    @Test
    fun badgesShowACountAndNothingForZero() {
        launch(
            Op.Create(1, Kind.Stack),
            page(2, "Page"),
            Op.Place(0, 1, null),
            Op.Place(1, 2, null),
            Op.Create(3, Kind.Section),
            Op.Place(2, 3, null),
            Op.Create(4, Kind.Row, Props(title = "Inbox", badge = 3)),
            Op.Place(3, 4, null),
            Op.Create(5, Kind.Row, Props(title = "Archive", badge = 0)),
            Op.Place(3, 5, 4),
        )
        rule.onNode(hasText("3")).assertExists()
        rule.onNode(hasText("0")).assertDoesNotExist()
        rule.onNode(hasText("Archive")).assertExists()
    }

    @Test
    fun aTabsBadgeFollowsTheCount() {
        launch(
            Op.Create(1, Kind.Tabs, Props(selected = 0L)),
            Op.Create(2, Kind.Stack, Props(title = "Home", symbol = Symbol.Home, badge = 3)),
            page(4, "Page"),
            Op.Create(6, Kind.Stack, Props(title = "Search", symbol = Symbol.Search, badge = 0)),
            page(7, "Other"),
            Op.Place(0, 1, null),
            Op.Place(1, 2, null),
            Op.Place(2, 4, null),
            Op.Place(1, 6, 2),
            Op.Place(6, 7, null),
        )
        rule.onNode(hasText("3"), useUnmergedTree = true).assertExists()
        rule.onNode(hasText("0"), useUnmergedTree = true).assertDoesNotExist()
        rule.onNode(hasText("Home") and hasClickAction()).assert(hasContentDescription("Home, 3"))
        apply(Op.Set(2, Prop.Badge(0L)))
        rule.waitForIdle()
        rule.onNode(hasText("3"), useUnmergedTree = true).assertDoesNotExist()
        rule.onNode(hasText("Home") and hasClickAction())
            .assert(SemanticsMatcher.keyNotDefined(SemanticsProperties.ContentDescription))
    }

    @Test
    fun aTipIsATooltipAndHelpForTalkBack() {
        launch(
            Op.Create(1, Kind.Stack),
            page(2, "Page"),
            Op.Place(0, 1, null),
            Op.Place(1, 2, null),
            Op.Create(3, Kind.Section),
            Op.Place(2, 3, null),
            Op.Create(4, Kind.Action, Props(title = "Save", tip = "Keep changes")),
            Op.Place(3, 4, null),
        )
        rule.onNode(hasText("Save") and hasClickAction())
            .assert(SemanticsMatcher.keyNotDefined(SemanticsProperties.StateDescription))
        rule.onNode(hasText("Save") and hasClickAction()).performTouchInput { longClick() }
        rule.waitForIdle()
        rule.onNode(hasText("Keep changes")).assertExists()
    }

    @Test
    fun anElsewhereRowWithActionsStandsAloneInAPage() {
        launch(
            Op.Create(1, Kind.Stack),
            page(2, "Page"),
            Op.Place(0, 1, null),
            Op.Place(1, 2, null),
            Op.Create(3, Kind.Drawing),
            Op.Place(2, 3, null),
            Op.Create(4, Kind.Elsewhere),
            Op.Place(3, 4, null),
            Op.Create(5, Kind.Row, Props(title = "Preview")),
            Op.Place(4, 5, null),
            Op.Create(6, Kind.Action, Props(title = "Edit")),
            Op.Place(5, 6, null),
        )
        rule.onNode(hasText("Preview")).assertExists()
        val labels = rule.onNode(hasText("Preview")).fetchSemanticsNode()
            .config[SemanticsActions.CustomActions].map { it.label }
        assertEquals(listOf("Edit"), labels)
    }

    @Test
    fun aCellThatDoesNotOpenReachesItsActionsOnClick() {
        launch(
            Op.Create(1, Kind.Stack),
            page(2, "Page"),
            Op.Place(0, 1, null),
            Op.Place(1, 2, null),
            Op.Create(3, Kind.Grid),
            Op.Place(2, 3, null),
            Op.Create(4, Kind.Row, Props(title = "Alpha", symbol = Symbol.Document)),
            Op.Place(3, 4, null),
            Op.Create(5, Kind.Action, Props(title = "Edit", symbol = Symbol.Edit)),
            Op.Place(4, 5, null),
        )
        rule.onNode(hasText("Alpha") and hasClickAction()).performClick()
        rule.waitForIdle()
        rule.onNode(hasText("Edit") and hasClickAction()).performClick()
        await(Event.Activated(5))
    }

    @Test
    fun aNoticeReportsActivatedThenLeft() {
        launch(
            Op.Create(1, Kind.Stack),
            page(2, "Page"),
            Op.Place(0, 1, null),
            Op.Place(1, 2, null),
            Op.Create(3, Kind.Section),
            Op.Place(2, 3, null),
            Op.Create(4, Kind.Notice, Props(title = "Deleted")),
            Op.Place(2, 4, 3),
            Op.Create(5, Kind.Action, Props(title = "Undo")),
            Op.Place(4, 5, null),
        )
        rule.onNode(hasText("Deleted")).assertExists()
        rule.onNode(hasText("Undo") and hasClickAction()).performClick()
        await(Event.Activated(5))
        await(Event.Left(4))
        val activated = events.indexOfFirst { it.bytes().contentEquals(Event.Activated(5).bytes()) }
        val left = events.indexOfFirst { it.bytes().contentEquals(Event.Left(4).bytes()) }
        assertTrue(activated in 0 until left)
    }

    @Test
    fun aChangedNoticeTakesThePlaceOfTheOldOne() {
        launch(
            Op.Create(1, Kind.Stack),
            page(2, "Page"),
            Op.Place(0, 1, null),
            Op.Place(1, 2, null),
            Op.Create(3, Kind.Section),
            Op.Place(2, 3, null),
            Op.Create(4, Kind.Notice, Props(title = "Deleted")),
            Op.Place(2, 4, 3),
        )
        rule.onNode(hasText("Deleted")).assertExists()
        apply(Op.Set(4, Prop.Title("Moved")))
        rule.waitForIdle()
        rule.onNode(hasText("Moved")).assertExists()
    }

    @Test
    fun aQuestionThatReplacesAnotherAnswersTheOtherWithNo() {
        launch(
            Op.Create(1, Kind.Stack),
            page(2, "Page"),
            Op.Place(0, 1, null),
            Op.Place(1, 2, null),
            Op.Create(3, Kind.Action, Props(title = "First")),
            Op.Place(2, 3, null),
            Op.Create(4, Kind.Confirm, Props(title = "First?")),
            Op.Place(3, 4, null),
            Op.Create(5, Kind.Action, Props(title = "Second")),
            Op.Place(2, 5, 3),
            Op.Create(6, Kind.Confirm, Props(title = "Second?")),
            Op.Place(5, 6, null),
        )
        val page = renderer.start!!.children.single()
        val actions = page.children.filter { it.kind == Kind.Action }
        var first: Boolean? = null
        var second: Boolean? = null
        rule.runOnUiThread {
            renderer.perform(actions[0]) { first = it }
            renderer.perform(actions[1]) { second = it }
        }
        assertEquals(false, first)
        assertNull(second)
        rule.runOnUiThread { renderer.answer(yes = true) }
        assertEquals(true, second)
        assertTrue(sent(Event.Activated(5)))
        assertTrue(!sent(Event.Activated(3)))
    }

    @Test
    fun aPageLeftWithTheSystemsBackSaysSoOnce() = leavesAPage {
        rule.runOnUiThread { rule.activity.onBackPressedDispatcher.onBackPressed() }
    }

    @Test
    fun aPageLeftWithTheArrowSaysSoOnce() = leavesAPage {
        rule.onNode(hasContentDescription(rule.activity.getString(R.string.oxispan_back))).performClick()
    }

    private fun leavesAPage(goBack: () -> Unit) {
        launch(
            Op.Create(1, Kind.Stack),
            page(2, "First"),
            Op.Place(0, 1, null),
            Op.Place(1, 2, null),
        )
        apply(page(3, "Second"), Op.Place(1, 3, 2))
        rule.waitForIdle()
        rule.onNode(hasText("Second")).assertExists()
        goBack()
        await(Event.Left(3))
        apply(Op.Remove(3))
        rule.waitForIdle()
        rule.onNode(hasText("First")).assertExists()
        assertEquals(1, events.count { it is Event.Left })
    }

    @Test
    fun collapsedSplitPushesDetailAndSaysLeftAfterGoingBack() {
        launch(
            Op.Create(1, Kind.Split),
            page(2, "List"),
            Op.Create(3, Kind.Empty, Props(title = "Nothing open")),
            Op.Place(0, 1, null),
            Op.Place(1, 2, null),
            Op.Place(1, 3, 2),
        )
        rule.onNode(hasText("List")).assertExists()
        rule.onNode(hasText("Nothing open")).assertDoesNotExist()
        apply(
            Op.Remove(3),
            page(4, "Detail"),
            Op.Place(1, 4, 2),
        )
        rule.waitForIdle()
        rule.onNode(hasText("Detail")).assertExists()
        rule.runOnUiThread { rule.activity.onBackPressedDispatcher.onBackPressed() }
        await(Event.Left(4))
        rule.onNode(hasText("List")).assertExists()
    }

    private companion object {
        const val TIMEOUT = 5_000L
    }
}
