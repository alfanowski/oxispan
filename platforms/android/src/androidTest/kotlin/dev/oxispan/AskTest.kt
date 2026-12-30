package dev.oxispan

import android.provider.OpenableColumns
import androidx.activity.ComponentActivity
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import java.io.File
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertSame
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test

/** Ask sessions, driven by a tree built out of ops rather than by a real system screen. */
class AskTest {
    @get:Rule
    val rule = createAndroidComposeRule<ComponentActivity>()

    private val events = mutableListOf<Event>()
    private lateinit var show: (Batch) -> Unit
    private var sequence = 0uL

    private fun renderer(modules: List<Module> = emptyList()) = Renderer(
        modules = modules,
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

    /** Runs [block] on the main thread and waits for it, which the activity's own `runOnUiThread` does not. */
    private fun onMain(block: () -> Unit) = rule.runOnUiThread(block)

    private class ScreenModule(private val opened: MutableList<AskSession>) : Module {
        override fun register(registry: Registry) {
            registry.register { request ->
                if (request !is AskRequest.Scan) return@register null
                { session, _ -> opened += session }
            }
        }
    }

    private fun openAsk(renderer: Renderer, request: AskRequest, confirm: Boolean = false) {
        val ops = mutableListOf(
            Op.Create(1, Kind.Stack),
            Op.Create(2, Kind.Page, Props(title = "Page")),
            Op.Create(3, Kind.Section),
            Op.Create(4, Kind.Action, Props(title = "Do")),
            Op.Create(5, Kind.Ask, Props(request = request)),
            Op.Place(0, 1, null),
            Op.Place(1, 2, null),
            Op.Place(2, 3, null),
            Op.Place(3, 4, null),
            Op.Place(4, 5, null),
        )
        if (confirm) {
            ops += Op.Create(6, Kind.Confirm, Props(title = "Sure?"))
            ops += Op.Place(4, 6, null)
        }
        onMain { show(Batch(++sequence, ops)) }
    }

    private fun action(renderer: Renderer): Node =
        renderer.start!!.children.single().children.single().children.single { it.kind == Kind.Action }

    private fun answered(id: NodeId, answer: AskAnswer): Boolean =
        events.any { it.bytes().contentEquals(Event.Answered(id, answer).bytes()) }

    @Test
    fun aRequestNobodyCanShowAnswersUnavailable() {
        val renderer = renderer()
        openAsk(renderer, AskRequest.Define("word"))
        onMain {
            renderer.attach(rule.activity)
            renderer.perform(action(renderer))
        }
        assertTrue(answered(5, AskAnswer.Refused(Refusal.Unavailable)))
    }

    @Test
    fun anUnlinkedModuleAnswersUnavailable() {
        val renderer = renderer()
        openAsk(renderer, AskRequest.Scan)
        onMain {
            renderer.attach(rule.activity)
            renderer.perform(action(renderer))
        }
        assertTrue(answered(5, AskAnswer.Refused(Refusal.Unavailable)))
    }

    @Test
    fun confirmComesFirstAndATapWhileOpenDoesNothing() {
        val opened = mutableListOf<AskSession>()
        val renderer = renderer(listOf(ScreenModule(opened)))
        openAsk(renderer, AskRequest.Scan, confirm = true)
        onMain {
            renderer.attach(rule.activity)
            val action = action(renderer)
            renderer.perform(action)
            assertEquals(action, renderer.asking)
            assertTrue(events.isEmpty())
            renderer.answer(true)
            assertEquals(1, opened.size)
            assertTrue(events.isEmpty())
            renderer.perform(action)
            assertEquals(1, opened.size)
            assertTrue(events.isEmpty())
            opened.single().send(AskAnswer.Cancelled)
            assertTrue(answered(5, AskAnswer.Cancelled))
            opened.single().send(AskAnswer.Cancelled)
            assertEquals(1, events.size)
        }
    }

    @Test
    fun anAnswerNobodyWaitsForDeletesItsFiles() {
        AskFiles.prepare(rule.activity)
        val opened = mutableListOf<AskSession>()
        val renderer = renderer(listOf(ScreenModule(opened)))
        openAsk(renderer, AskRequest.Scan)
        onMain {
            renderer.attach(rule.activity)
            renderer.perform(action(renderer))
            val session = opened.single()
            session.send(AskAnswer.Cancelled)
            val text = File(rule.activity.cacheDir, "oxispan/late.bin")
            text.writeText("late")
            assertTrue(text.exists())
            session.send(AskAnswer.File(AskFile(text.absolutePath, "application/octet-stream", "late.bin")))
            assertFalse(text.exists())
            assertEquals(1, events.size)
        }
    }

    @Test
    fun aFileOutsideTheDirectoryIsCopiedWithItsNameAside() {
        AskFiles.prepare(rule.activity)
        val cache = rule.activity.cacheDir
        val source = File(cache, "note.txt").apply { writeText("note") }
        val file = AskFile(source.absolutePath, "text/plain", "note.txt")
        val copy = AskFiles.adopt(file)
        assertNotEquals(source.canonicalPath, File(copy.path).canonicalPath)
        assertEquals("note.txt", copy.name)
        assertEquals("text/plain", copy.contentType)
        assertEquals(File(cache, "oxispan").canonicalPath, File(copy.path).parentFile?.canonicalPath)
        assertSame(copy, AskFiles.adopt(copy))
        source.delete()
    }

    @Test
    fun aBlankOriginalNameIsNotTheStoredFileName() {
        AskFiles.prepare(rule.activity)
        val root = File(rule.activity.cacheDir, "oxispan").apply { mkdirs() }
        val stored = File(root, "stored-name.bin").apply { writeText("data") }
        val uri = AskFiles.uri(rule.activity, AskFile(stored.absolutePath, "application/octet-stream", ""))
        val name = rule.activity.contentResolver
            .query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)
            ?.use { cursor -> if (cursor.moveToFirst()) cursor.getString(0) else null }
        assertEquals("file", name)
        stored.delete()
    }

    @Test
    fun aSessionOutlivesTheActivityAndAnswersOnItsReturn() {
        val opened = mutableListOf<AskSession>()
        val renderer = renderer(listOf(ScreenModule(opened)))
        openAsk(renderer, AskRequest.Scan)
        val first = rule.activity
        onMain {
            renderer.attach(first)
            renderer.perform(action(renderer))
        }
        onMain { renderer.detach(first) }
        rule.activityRule.scenario.recreate()
        val second = rule.activity
        onMain { renderer.attach(second) }
        assertEquals(1, opened.size)
        onMain { opened.single().send(AskAnswer.Cancelled) }
        assertTrue(answered(5, AskAnswer.Cancelled))
    }
}
