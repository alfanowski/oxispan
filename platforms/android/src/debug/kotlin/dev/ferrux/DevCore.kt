package dev.ferrux

import android.content.Context
import android.os.Handler
import android.os.Looper
import android.util.Log
import android.widget.Toast
import java.io.IOException

private const val TAG = "ferrux-dev"

/**
 * The development [Link]: the core runs in `ferrux-dev` on the computer and this side carries
 * events to it and its batches back. A read or encoding failure leaves the screen as it is and
 * says why in the log and a toast; nothing is retried, because running the tool starts the app
 * again. [open] connects and sends the hello, or throws the sentence to show.
 */
internal class DevCore(
    private val open: () -> DevLine,
    context: Context,
    private val show: (Batch) -> Unit,
) : Link {
    private enum class Life { Open, Ended, Stopped }

    private val context = context.applicationContext
    private val main = Handler(Looper.getMainLooper())
    private val lock = Any()
    @Volatile private var life = Life.Open
    private var line: DevLine? = null
    @Volatile private var sender: DevSender? = null

    init {
        Thread(::readLoop, "ferrux-dev-reader").apply {
            isDaemon = true
            start()
        }
    }

    override fun send(event: Event) {
        sender?.send(event)
    }

    /** In development the state lives in the tool, so there are no bytes to keep here. */
    override fun save(): ByteArray? = null

    override fun stop() {
        val (outbox, connected) = synchronized(lock) {
            if (life == Life.Stopped) return
            life = Life.Stopped
            val running = sender to line
            sender = null
            line = null
            running
        }
        outbox?.stop()
        connected?.close()
        main.removeCallbacksAndMessages(null)
    }

    private fun readLoop() {
        val connected = try {
            open()
        } catch (error: IOException) {
            end(error.message ?: "ferrux dev: the connection to the tool failed")
            return
        }
        if (!keep(connected)) {
            connected.close()
            return
        }
        try {
            connected.readAnswer()
            val outbox = DevSender(connected, ::end)
            if (!publish(outbox)) {
                outbox.stop()
                connected.close()
                return
            }
            while (true) {
                val bytes = connected.readFrame()
                    ?: throw IOException("ferrux dev: the tool stopped; run the tool again and start the app")
                val batch = try {
                    // Decoded here, on the reader thread, so the main one only applies it.
                    Batch.read(bytes)
                } catch (error: WireError) {
                    throw IOException("ferrux dev: the tool sent a batch that cannot be read: ${error.message}", error)
                }
                main.post {
                    if (life != Life.Stopped) show(batch)
                }
            }
        } catch (error: IOException) {
            end(error.message ?: "ferrux dev: the connection to the tool failed")
        }
    }

    private fun keep(connected: DevLine): Boolean =
        synchronized(lock) {
            if (life != Life.Open) return false
            line = connected
            true
        }

    private fun publish(outbox: DevSender): Boolean =
        synchronized(lock) {
            if (life != Life.Open) return false
            sender = outbox
            true
        }

    private fun end(sentence: String) {
        val (outbox, connected) = synchronized(lock) {
            if (life != Life.Open) return
            life = Life.Ended
            val running = sender to line
            sender = null
            line = null
            running
        }
        outbox?.stop()
        connected?.close()
        main.post {
            if (life != Life.Stopped) {
                Log.w(TAG, sentence)
                Toast.makeText(context, sentence, Toast.LENGTH_LONG).show()
            }
        }
    }
}
