package dev.oxispan

import android.os.Handler
import android.os.Looper
import java.util.function.Consumer

/** The functions `oxispan_ffi::export!` gives an app. See crates/ffi/src/android.rs. */
internal object Native {
    /** Before any call, here or to the geometry of a custom component, which is in the same library. */
    fun load() = System.loadLibrary("oxispan")

    /**
     * [kept] is the state to start from, copied by the core before this returns; null or empty
     * starts fresh. [show] is called on the core thread, and released when that thread ends.
     */
    external fun start(kept: ByteArray?, show: Consumer<ByteArray>): Long

    external fun dispatch(runtime: Long, event: ByteArray)

    /** The bytes of the kept values, or null when the core is gone or late. */
    external fun save(runtime: Long): ByteArray?

    external fun stop(runtime: Long)
}

/** What the renderer says to the core, and stops with the last activity. */
internal interface Link {
    fun send(event: Event)

    /** Asks for the kept bytes now; null when the answer is late or there is no core. */
    fun save(): ByteArray?

    fun stop()
}

/**
 * The app's Rust side, on a thread of its own, from now until [stop]. It belongs to the main thread,
 * where [show] receives each batch.
 */
internal class Core(kept: ByteArray?, show: (Batch) -> Unit) : Link {
    init {
        Native.load()
    }

    private val main = Handler(Looper.getMainLooper())

    private var runtime = Native.start(kept) { bytes ->
        // Read here, on the core thread, so that the main one only applies it.
        val batch = Batch.read(bytes)
        main.post { show(batch) }
    }

    /** Hands over [event]. After [stop] there is nobody to tell: a view can outlive the app it shows. */
    override fun send(event: Event) {
        if (runtime != 0L) Native.dispatch(runtime, event.bytes())
    }

    override fun save(): ByteArray? = if (runtime != 0L) Native.save(runtime) else null

    override fun stop() {
        if (runtime != 0L) {
            Native.stop(runtime)
            runtime = 0L
        }
        main.removeCallbacksAndMessages(null)
    }
}
