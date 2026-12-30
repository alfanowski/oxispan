package dev.oxispan

import android.content.ActivityNotFoundException
import android.content.Intent
import android.util.Log
import androidx.activity.ComponentActivity
import androidx.activity.result.ActivityResultLauncher
import androidx.activity.result.contract.ActivityResultContract
import java.time.LocalDateTime

/** Why the system did not do what was asked. Tags match `Refusal` on the wire. */
enum class Refusal(internal val tag: Int) {
    Denied(0),
    Unavailable(1),
    Failed(2),
}

/** A copy of a file in Oxispan's cache directory, with the name it had where it came from. */
data class AskFile(val path: String, val contentType: String, val name: String)

/** A person from contacts. */
data class AskContact(
    val identifier: String,
    val name: String,
    val phoneNumbers: List<String>,
    val addresses: List<String>,
)

/** A place on the earth. */
data class AskPlace(val name: String, val coordinate: Coordinate)

/** What a sign-in gave back. */
data class AskCredential(
    val identifier: String,
    val name: String?,
    val email: String?,
    val token: String?,
    val code: String?,
)

/** What an action asks the system to show. */
sealed interface AskRequest {
    data class Share(val text: String?, val address: String?, val files: List<AskFile>) : AskRequest
    data class Browse(val address: String) : AskRequest
    data class PickMedia(val limit: Long) : AskRequest {
        init {
            require(limit in 1..0xffff_ffffL) { "a media picker picks at least one item" }
        }
    }
    data object TakePhoto : AskRequest
    data class PickFile(val multiple: Boolean) : AskRequest
    data object Scan : AskRequest
    data class ComposeMail(val to: List<String>, val subject: String?, val body: String?) : AskRequest
    data class ComposeMessage(val to: List<String>, val body: String?) : AskRequest
    data object PickContact : AskRequest
    data class ShowContact(val contact: AskContact) : AskRequest
    data class AddEvent(
        val title: String,
        val start: LocalDateTime,
        val end: LocalDateTime,
        val notes: String?,
    ) : AskRequest {
        init {
            require(start < end) { "an event ends after it starts" }
        }
    }
    data class Preview(val files: List<AskFile>) : AskRequest
    data class SignIn(val nonce: String) : AskRequest
    data class AddPass(val file: AskFile) : AskRequest
    data class Define(val term: String) : AskRequest
    data object CurrentLocation : AskRequest
    data class EditVideo(val file: AskFile) : AskRequest
    data class ShowPlace(val place: AskPlace) : AskRequest
    data class LookAround(val place: AskPlace) : AskRequest
}

/** What came back from a system screen. */
sealed interface AskAnswer {
    data object Nothing : AskAnswer
    data class Files(val files: List<AskFile>) : AskAnswer
    data class Contact(val contact: AskContact) : AskAnswer
    data class Place(val place: AskPlace) : AskAnswer
    data class Credential(val credential: AskCredential) : AskAnswer
    data object Cancelled : AskAnswer
    data class Refused(val refusal: Refusal) : AskAnswer
    data class File(val file: AskFile) : AskAnswer

    companion object {
        /** Logs [error] by class name only, never its message, and answers `Refused(Failed)`. */
        fun failed(error: Throwable): AskAnswer {
            logFailure(error)
            return Refused(Refusal.Failed)
        }
    }
}

/** Logs only the class: an exception's message can hold personal data. */
internal fun logFailure(error: Throwable) {
    val name = error::class.java.simpleName.ifEmpty { error::class.java.name }
    Log.e("Oxispan", name)
}

/**
 * One open system screen, owned by the renderer from the tap to the answer.
 *
 * The session outlives the activity. Its callback is registered with the new activity under the
 * same key, so a result that arrives after the device turns is still heard. The session never
 * keeps an activity once the activity is detached.
 */
class AskSession internal constructor(
    val request: AskRequest,
    internal val key: String,
    private val finish: (AskAnswer) -> Unit,
) {
    private var host: ComponentActivity? = null
    private var pending: Pending<*, *>? = null
    private val closing = mutableListOf<() -> Unit>()
    private val hostWatchers = mutableListOf<(ComponentActivity?) -> Unit>()

    var isFinished: Boolean = false
        private set

    /** Answers this screen once. Any later answer is discarded together with its files. */
    fun send(answer: AskAnswer) {
        if (isFinished) {
            AskFiles.discard(answer)
            return
        }
        close()
        finish(answer)
    }

    /** Runs [action] once when this session ends, answered or abandoned. */
    fun onClose(action: () -> Unit) {
        if (isFinished) action() else closing += action
    }

    /**
     * Calls [action] with the attached activity now, again whenever another attaches, and with
     * null when none is attached or the session ends.
     */
    fun onHost(action: (ComponentActivity?) -> Unit) {
        if (isFinished) {
            action(null)
            return
        }
        hostWatchers += action
        action(host)
    }

    internal fun abandon() = close()

    private fun close() {
        if (isFinished) return
        isFinished = true
        val pending = pending
        this.pending = null
        pending?.unregister()
        host = null
        hostWatchers.toList().forEach { it(null) }
        hostWatchers.clear()
        closing.toList().forEach { it() }
        closing.clear()
    }

    internal fun attach(activity: ComponentActivity) {
        if (isFinished || host === activity) return
        pending?.unregister()
        host = activity
        pending?.let {
            it.attach(activity)
            it.start()
        }
        hostWatchers.toList().forEach { it(activity) }
    }

    internal fun detach() {
        pending?.unregister()
        if (host == null) return
        host = null
        hostWatchers.toList().forEach { it(null) }
    }

    /**
     * Launches [contract] with [input], and passes its result to [onResult] on the main thread.
     * A result that arrives after the activity is made again reaches the same [onResult], under a
     * key that names the Ask node. Answers `Refused(Unavailable)` when nothing handles it.
     * [onResult] answers the session.
     */
    fun <I, O> launch(contract: ActivityResultContract<I, O>, input: I, onResult: (O) -> Unit) {
        if (isFinished) return
        if (pending != null) {
            send(AskAnswer.Refused(Refusal.Failed))
            return
        }
        val launch = Pending(this, contract, input, onResult)
        pending = launch
        val activity = host ?: return
        launch.attach(activity)
        launch.start()
    }

    /**
     * Starts [intent], answering `Nothing` once it is shown, or a refusal when it cannot be.
     * Returns whether the screen was started.
     */
    fun present(intent: Intent): Boolean {
        if (isFinished) return false
        val activity = host ?: run {
            send(AskAnswer.Refused(Refusal.Unavailable))
            return false
        }
        return try {
            activity.startActivity(intent)
            send(AskAnswer.Nothing)
            true
        } catch (_: ActivityNotFoundException) {
            send(AskAnswer.Refused(Refusal.Unavailable))
            false
        } catch (_: SecurityException) {
            send(AskAnswer.Refused(Refusal.Denied))
            false
        }
    }

    private class Pending<I, O>(
        private val session: AskSession,
        private val contract: ActivityResultContract<I, O>,
        private val input: I,
        private val onResult: (O) -> Unit,
    ) {
        private var launcher: ActivityResultLauncher<I>? = null
        private var launched = false

        fun attach(activity: ComponentActivity) {
            if (launcher != null) return
            launcher = activity.activityResultRegistry.register(session.key, contract) { deliver(it) }
        }

        fun start() {
            if (launched) return
            val launcher = launcher ?: return
            launched = true
            try {
                launcher.launch(input)
            } catch (_: ActivityNotFoundException) {
                fail(AskAnswer.Refused(Refusal.Unavailable))
            } catch (error: SecurityException) {
                fail(AskAnswer.failed(error))
            }
        }

        private fun fail(answer: AskAnswer) {
            if (session.pending === this) session.pending = null
            unregister()
            session.send(answer)
        }

        private fun deliver(result: O) {
            if (session.pending !== this) return
            session.pending = null
            unregister()
            onResult(result)
        }

        fun unregister() {
            val launcher = launcher
            this.launcher = null
            launcher?.unregister()
        }
    }
}
