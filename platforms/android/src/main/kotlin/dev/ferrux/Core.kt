package dev.ferrux

import android.os.Handler
import android.os.Looper
import java.util.function.Consumer

/** The functions `ferrux_ffi::export!` gives an app. See crates/ffi/src/android.rs. */
internal object Native {
    /** Before any call, here or to the geometry of a custom component, which is in the same library. */
    fun load() = System.loadLibrary("ferrux")

    /** [show] is called on the core thread, and released when that thread ends. */
    external fun start(show: Consumer<ByteArray>): Long

    external fun dispatch(runtime: Long, event: ByteArray)

    external fun stop(runtime: Long)
}

/** What the renderer says to the core, and stops with the last activity. */
internal interface Link {
    fun send(event: Event)
    fun stop()
}

/**
 * The app's Rust side, on a thread of its own, from now until [stop]. It belongs to the main thread,
 * where [show] receives each batch. The library is loaded already.
 */
internal class Core(show: (Batch) -> Unit) : Link {
    init {
        Native.load()
    }

    private val main = Handler(Looper.getMainLooper())

    private var runtime = Native.start { bytes ->
        // Read here, on the core thread, so that the main one only applies it.
        val batch = Batch.read(bytes)
        main.post { show(batch) }
    }

    /** Hands over [event]. After [stop] there is nobody to tell: a view can outlive the app it shows. */
    override fun send(event: Event) {
        if (runtime != 0L) Native.dispatch(runtime, event.bytes())
    }

    override fun stop() {
        Native.stop(runtime)
        runtime = 0L
        main.removeCallbacksAndMessages(null)
    }
}
