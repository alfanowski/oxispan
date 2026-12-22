package dev.ferrux

import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.lifecycle.compose.LifecycleStartEffect

/**
 * One view word's content, made once for its node and kept while the node lives.
 *
 * The content is made paused. While it is composed it stays drawn; the host starts it when
 * composition and the foreground both hold, pauses it when either goes, and resumes it when both
 * come back, so it keeps its place, its position and its camera.
 */
interface ViewContent {
    /** Draws the view as its description says now, inside [padding] where it applies. */
    @Composable
    fun Content(modifier: Modifier, padding: PaddingValues)

    /** Left the composition or the foreground: stop playing, loading and rendering. */
    fun pause() {}

    /** Came back into the composition and the foreground: continue where it stopped. */
    fun resume() {}

    /** The activity is gone: let go of anything that would keep it alive. */
    fun detach() {}

    /** The node is gone: release its player, browser or map. */
    fun release() {}
}

/** What a `Video` shows, what it is called, and how the user's play and pause are told. */
class VideoProps internal constructor(private val node: Node, private val report: (Boolean) -> Unit) {
    /** Where the video comes from: an asset name or an address. */
    val source: Source? get() = node.props.source

    /** What a screen reader says about the video. */
    val description: String get() = node.props.title

    /** Whether the video should be playing. */
    val playing: Boolean get() = node.props.playing

    /** Reports that the user started or stopped the video. */
    fun played(playing: Boolean) {
        node.props = node.props.copy(playing = playing)
        report(playing)
    }
}

/** What a `Map` shows and the places on it. */
class MapProps internal constructor(private val node: Node, private val select: (NodeId) -> Unit) {
    /** What a screen reader says about the map. */
    val description: String get() = node.props.title

    /** The places now, in order. Reading them observes their nodes. */
    val pins: List<PinProps>
        get() = buildList {
            for (pin in node.children) {
                if (pin.kind != Kind.Pin) continue
                val coordinate = pin.props.coordinate ?: continue
                add(PinProps(pin.id, coordinate, pin.props.title, pin.props.symbol) { select(pin.id) })
            }
        }
}

/** One place on a `Map`, read only except for saying that the user chose it. */
class PinProps internal constructor(
    /** Identifies the pin while its node lives, as the node's id. */
    val key: Int,
    /** Where it stands. */
    val coordinate: Coordinate,
    /** Its title. */
    val title: String,
    /** The idea its marker stands for, if any. */
    val symbol: Symbol?,
    private val select: () -> Unit,
) {
    /** Reports that the user chose this pin, every time they choose it. */
    fun chosen() = select()
}

/** Keeps one view content through its compositions and lets its owner release it once. */
internal class ViewSlot(val content: ViewContent, private val onRelease: () -> Unit = {}) {
    private var holders = 0
    private var running = false
    private var forgotten = false
    private var released = false

    /** Whether the slot has let its content go; it never draws again. */
    val isReleased: Boolean get() = released

    fun show() {
        if (released) return
        if (holders++ == 0 && !running) {
            running = true
            content.resume()
        }
    }

    fun hide() {
        if (released || holders == 0) return
        if (--holders == 0) {
            if (forgotten) {
                running = false
                release()
            } else if (running) {
                running = false
                content.pause()
            }
        }
    }

    /** The node is gone; release once the last holder stops showing it, or now when none does. */
    fun forget() {
        if (released) return
        forgotten = true
        if (holders == 0) release()
    }

    fun detach() {
        if (!released) content.detach()
    }

    fun release() {
        if (released) return
        released = true
        holders = 0
        running = false
        content.release()
        onRelease()
    }
}

/** Hosts [node]'s view content for as long as it is composed and the app is in the foreground. */
@Composable
internal fun ViewContentHost(
    node: Node,
    renderer: Renderer,
    modifier: Modifier,
    padding: PaddingValues = PaddingValues(),
) {
    val slot = remember(renderer, node.id) { renderer.slot(node) }
    LifecycleStartEffect(slot) {
        slot.show()
        onStopOrDispose { slot.hide() }
    }
    if (!slot.isReleased) slot.content.Content(modifier, padding)
}
