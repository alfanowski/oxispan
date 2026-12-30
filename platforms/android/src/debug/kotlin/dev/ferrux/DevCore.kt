package dev.ferrux

import android.content.Context
import android.os.Handler
import android.os.Looper
import android.util.Log
import android.widget.Toast
import java.io.IOException
import java.util.concurrent.atomic.AtomicBoolean

private const val TAG = "ferrux-dev"

/**
 * The development [Link]: the core runs in `ferrux-dev` on the computer and this side carries
 * events to it and its batches back. A read or encoding failure leaves the screen as it is and
 * says why in the log and a toast; nothing is retried, because running the tool starts the app
 * again.
 */
internal class DevCore(
    private val endpoint: DevEndpoint,
    private val contracts: List<DevContract>,
    context: Context,
    private val show: (Batch) -> Unit,
) : Link {
    private val context = context.applicationContext
    private val main = Handler(Looper.getMainLooper())
    private val stopped = AtomicBoolean(false)
    private val reported = AtomicBoolean(false)
    @Volatile private var line: DevLine? = null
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
        stopped.set(true)
        sender?.stop()
        line?.close()
        main.removeCallbacksAndMessages(null)
    }

    private fun readLoop() {
        val connected = try {
            DevLine.connect(endpoint.port)
        } catch (_: IOException) {
            end(
                "ferrux dev: cannot reach the tool on 127.0.0.1:${endpoint.port}; run the tool again and start the app",
            )
            return
        }
        line = connected
        if (stopped.get()) {
            connected.close()
            return
        }
        try {
            connected.sendHello(endpoint.secret, contracts)
            when (val answer = connected.readAnswer()) {
                DevAnswer.Accepted -> {}
                is DevAnswer.Refused -> {
                    end(answer.sentence)
                    return
                }
                is DevAnswer.Ended -> {
                    end(answer.sentence)
                    return
                }
            }
            if (stopped.get()) {
                connected.close()
                return
            }
            val outbox = DevSender(connected) { sentence -> end(sentence) }
            sender = outbox
            if (stopped.get()) {
                outbox.stop()
                connected.close()
                return
            }
            while (!stopped.get()) {
                when (val frame = connected.readFrame()) {
                    is DevFrame.Payload -> {
                        val batch = try {
                            // Decoded here, on the reader thread, so the main one only applies it.
                            Batch.read(frame.bytes)
                        } catch (error: WireError) {
                            if (!stopped.get()) {
                                end("ferrux dev: the tool sent a batch that cannot be read: ${error.message}")
                            }
                            return
                        }
                        main.post { if (!stopped.get()) show(batch) }
                    }
                    DevFrame.Closed -> {
                        if (!stopped.get()) {
                            end("ferrux dev: the tool stopped; run the tool again and start the app")
                        }
                        return
                    }
                    is DevFrame.BadLength -> {
                        if (!stopped.get()) {
                            end(
                                "ferrux dev: the tool sent a frame of ${frame.length} bytes; the limit is $DEV_FRAME_LIMIT bytes",
                            )
                        }
                        return
                    }
                    is DevFrame.Broken -> {
                        if (!stopped.get()) end("ferrux dev: ${frame.why}")
                        return
                    }
                }
            }
        } catch (error: IOException) {
            if (!stopped.get()) {
                end("ferrux dev: the connection to the tool failed: ${error.message ?: error.javaClass.simpleName}")
            }
        }
    }

    private fun end(sentence: String) {
        if (!reported.compareAndSet(false, true)) return
        main.post {
            if (!stopped.get()) {
                Log.w(TAG, sentence)
                Toast.makeText(context, sentence, Toast.LENGTH_LONG).show()
            }
        }
        sender?.stop()
        line?.close()
    }
}
