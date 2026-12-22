package dev.ferrux

import android.content.ActivityNotFoundException
import android.content.Intent
import androidx.activity.ComponentActivity
import androidx.activity.result.ActivityResultLauncher
import androidx.activity.result.contract.ActivityResultContract
import java.time.LocalDateTime

/** Why the system did not do what was asked. Tags match `Refusal` on the wire. */
enum class Refusal(internal val tag: Int) {
    Denied(0),
    Unavailable(1),
    Failed(2),
    ;

    companion object {
        internal fun of(tag: Int): Refusal? = entries.firstOrNull { it.tag == tag }
    }
}

/** A copy of a file in Ferrux's cache directory, with the name it had where it came from. */
data class AskFile(val path: String, val contentType: String, val name: String)

/** A person from contacts. */
data class AskContact(
    val identifier: String,
    val name: String,
    val phoneNumbers: List<String>,
    val addresses: List<String>,
)

/** A place on the earth. */
data class AskPlace(val name: String, val latitude: Double, val longitude: Double) {
    init {
        require(
            latitude.isFinite() && longitude.isFinite() &&
                latitude in -90.0..90.0 && longitude in -180.0..180.0,
        ) { "a place is off the earth" }
    }
}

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

    internal fun abandon() = close()

    private fun close() {
        if (isFinished) return
        isFinished = true
        val pending = pending
        this.pending = null
        pending?.unregister()
        host = null
        closing.toList().forEach { it() }
        closing.clear()
    }

    internal fun attach(activity: ComponentActivity) {
        if (isFinished || host === activity) return
        pending?.unregister()
        host = activity
        pending?.let {
            it.attach(activity)
            it.launch()
        }
    }

    internal fun detach() {
        pending?.unregister()
        host = null
    }

    /**
     * Launches [contract] with [input], and passes its result to [onResult] on the main thread.
     * A result that arrives after the activity is made again reaches the same [onResult], under a
     * key that names the Ask node. Answers `Refused(Unavailable)` when nothing handles it, and
     * returns false when the caller has something to clean up. [onResult] answers the session.
     */
    fun <I, O> launch(contract: ActivityResultContract<I, O>, input: I, onResult: (O) -> Unit): Boolean {
        if (isFinished) return false
        if (pending != null) {
            send(AskAnswer.Refused(Refusal.Failed))
            return false
        }
        val launch = Pending(this, contract, input, onResult)
        pending = launch
        val activity = host ?: return true
        launch.attach(activity)
        return launch.launch()
    }

    /** Starts [intent], answering `Nothing` once it is shown, or `Unavailable` when nothing handles it. */
    fun present(intent: Intent) {
        if (isFinished) return
        val activity = host ?: run {
            send(AskAnswer.Refused(Refusal.Unavailable))
            return
        }
        try {
            activity.startActivity(intent)
            send(AskAnswer.Nothing)
        } catch (_: ActivityNotFoundException) {
            send(AskAnswer.Refused(Refusal.Unavailable))
        } catch (_: SecurityException) {
            send(AskAnswer.Refused(Refusal.Denied))
        } catch (_: RuntimeException) {
            send(AskAnswer.Refused(Refusal.Failed))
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

        fun launch(): Boolean {
            if (launched) return true
            val launcher = launcher ?: return true
            launched = true
            return try {
                launcher.launch(input)
                true
            } catch (_: ActivityNotFoundException) {
                fail(AskAnswer.Refused(Refusal.Unavailable))
                false
            } catch (_: SecurityException) {
                fail(AskAnswer.Refused(Refusal.Failed))
                false
            } catch (_: RuntimeException) {
                fail(AskAnswer.Refused(Refusal.Failed))
                false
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
            try {
                onResult(result)
            } catch (_: Exception) {
                session.send(AskAnswer.Refused(Refusal.Failed))
            }
        }

        fun unregister() {
            val launcher = launcher
            this.launcher = null
            launcher?.unregister()
        }
    }
}
