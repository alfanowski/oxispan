package dev.oxispan

import androidx.activity.ComponentActivity
import androidx.compose.foundation.text.input.setTextAndPlaceCursorAtEnd
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Rule
import org.junit.Test

/** Saving kept bytes through the renderer, without a device activity. */
class KeepTest {
    @get:Rule
    val rule = createAndroidComposeRule<ComponentActivity>()

    private val log = mutableListOf<String>()
    private var next: ByteArray? = null
    private lateinit var show: (Batch) -> Unit
    private var sequence = 0uL
    private var openedWith: ByteArray? = null

    private val link = object : Link {
        override fun send(event: Event) {
            log += "send ${event.bytes().toList()}"
        }

        override fun save(): ByteArray? {
            log += "save"
            return next
        }

        override fun stop() = Unit
    }

    private fun renderer(kept: ByteArray? = null): Renderer = Renderer(
        kept = kept,
        open = { passed, applied ->
            openedWith = passed
            show = applied
            link
        },
    )

    private fun field(renderer: Renderer): Node {
        show(
            Batch(
                ++sequence,
                listOf(
                    Op.Create(1, Kind.Field, Props(title = "Draft")),
                    Op.Place(0, 1, null),
                ),
            ),
        )
        return checkNotNull(renderer.start)
    }

    @Test
    fun keptBytesReachTheLinkAndSavingSettlesEveryFieldFirst() = rule.runOnUiThread {
        val initial = byteArrayOf(1, 2, 3)
        val renderer = renderer(initial)
        assertArrayEquals(initial, openedWith)
        val field = field(renderer)
        field.typing!!.state.setTextAndPlaceCursorAtEnd("typed")

        next = byteArrayOf(4, 5)
        assertArrayEquals(byteArrayOf(4, 5), renderer.save())

        val expected = "send ${Event.TextEdited(1, "typed", 1uL).bytes().toList()}"
        assertEquals(listOf(expected, "save"), log)
    }

    @Test
    fun aLateSaveKeepsTheBytesOfTheOneBefore() = rule.runOnUiThread {
        val renderer = renderer()
        assertNull(renderer.save())

        next = byteArrayOf(1)
        assertArrayEquals(byteArrayOf(1), renderer.save())
        next = null
        assertArrayEquals(byteArrayOf(1), renderer.save())
        next = byteArrayOf(2)
        assertArrayEquals(byteArrayOf(2), renderer.save())
    }

    @Test
    fun aRestoredAppKeepsItsStartingBytesWhenTheFirstSaveIsLate() = rule.runOnUiThread {
        val restored = byteArrayOf(1, 2, 3)
        val renderer = renderer(restored)
        next = null
        assertArrayEquals(restored, renderer.save())

        next = byteArrayOf(4)
        assertArrayEquals(byteArrayOf(4), renderer.save())
        next = null
        assertArrayEquals(byteArrayOf(4), renderer.save())
    }
}
