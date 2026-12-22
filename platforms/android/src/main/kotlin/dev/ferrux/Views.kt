package dev.ferrux

import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier

/**
 * One view word's content, made once for its node and kept while the node lives.
 *
 * The content is made in the shown state. The core pauses it when it leaves the composition and
 * resumes it when it comes back, so it keeps its place, its position and its camera.
 */
interface ViewContent {
    /** Draws the view as its description says now. */
    @Composable
    fun Content(modifier: Modifier)

    /** Left the composition: stop playing, loading and rendering. */
    fun pause() {}

    /** Came back into the composition: continue where it stopped. */
    fun resume() {}

    /** The activity is gone: let go of anything that would keep it alive. */
    fun detach() {}

    /** The node is gone: release its player, browser or map. */
    fun release() {}
}

/** What a `Video` shows, what it is called, and how the user's play and pause are told. */
interface VideoProps {
    /** Where the video comes from: an asset name or an address. */
    val source: Source?

    /** What a screen reader says about the video. */
    val description: String

    /** Whether the video should be playing. */
    val playing: Boolean

    /** Reports that the user started or stopped the video. */
    fun played(playing: Boolean)
}

internal class VideoDescription(private val node: Node, private val report: (Boolean) -> Unit) : VideoProps {
    override val source: Source? get() = node.props.source

    override val description: String get() = node.props.title

    override val playing: Boolean get() = node.props.playing

    override fun played(playing: Boolean) {
        node.props = node.props.copy(playing = playing)
        report(playing)
    }
}

/** Identifies one pin on a map while its node lives. */
class PinKey private constructor(private val id: NodeId) {
    override fun equals(other: Any?): Boolean = other is PinKey && other.id == id

    override fun hashCode(): Int = id

    override fun toString(): String = "PinKey($id)"

    internal companion object {
        fun of(id: NodeId): PinKey = PinKey(id)
    }
}

/** What a `Map` shows and the places on it. */
interface MapProps {
    /** What a screen reader says about the map. */
    val description: String

    /** The places now, in order. Reading them observes their nodes. */
    val pins: List<PinProps>
}

internal class MapDescription(private val node: Node, private val select: (NodeId) -> Unit) : MapProps {
    override val description: String get() = node.props.title

    override val pins: List<PinProps>
        get() = buildList {
            for (pin in node.children) {
                if (pin.kind != Kind.Pin) continue
                val coordinate = pin.props.coordinate ?: continue
                add(PinDescription(PinKey.of(pin.id), coordinate, pin.props.title, pin.props.symbol) { select(pin.id) })
            }
        }
}

/** One place on a `Map`, read only except for saying that the user chose it. */
interface PinProps {
    /** Identifies the pin while its node lives. */
    val key: PinKey

    /** Where it stands. */
    val coordinate: Coordinate

    /** Its title. */
    val title: String

    /** The idea its marker stands for, if any. */
    val symbol: Symbol?

    /** Reports that the user chose this pin, every time they choose it. */
    fun chosen()
}

private class PinDescription(
    override val key: PinKey,
    override val coordinate: Coordinate,
    override val title: String,
    override val symbol: Symbol?,
    private val select: () -> Unit,
) : PinProps {
    override fun chosen() = select()
}

/** Keeps one view content through its compositions and lets its owner release it once. */
internal class ViewSlot(val content: ViewContent) {
    private var holders = 0
    private var running = true
    private var released = false

    fun show() {
        if (released) return
        if (holders++ == 0 && !running) {
            running = true
            content.resume()
        }
    }

    fun hide() {
        if (released || holders == 0) return
        if (--holders == 0 && running) {
            running = false
            content.pause()
        }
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
    }
}

/** Hosts [node]'s view content for as long as it is composed. */
@Composable
internal fun ViewContentHost(node: Node, renderer: Renderer, modifier: Modifier) {
    val slot = remember(renderer, node.id) { renderer.slot(node) }
    DisposableEffect(slot) {
        slot.show()
        onDispose { slot.hide() }
    }
    slot.content.Content(modifier)
}
