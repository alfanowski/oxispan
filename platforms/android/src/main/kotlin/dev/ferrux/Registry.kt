package dev.ferrux

import androidx.activity.ComponentActivity

/** The screen a module shows for a request, or null when it has none. */
typealias AskHandler = (AskRequest) -> AskScreen?

/** Shows one system screen for [session] from [activity]. */
typealias AskScreen = (AskSession, ComponentActivity) -> Unit

/** A group of optional screens and view content an app links, named by `FerruxActivity.modules`. */
interface Module {
    /** Adds this module's pieces to [registry]. */
    fun register(registry: Registry)
}

/** What the renderer can show: the core's screens, then each module's. */
class Registry internal constructor(modules: List<Module>) {
    private val asks = mutableListOf<AskHandler>()
    private val web: (Node, Renderer) -> ViewContent = ::WebContent
    private var video: ((VideoProps) -> ViewContent)? = null
    private var map: ((MapProps) -> ViewContent)? = null

    init {
        register(::coreAsk)
        for (module in modules) module.register(this)
    }

    /** Adds the system screens of one optional module. */
    fun register(screen: AskHandler) {
        asks += screen
    }

    /** Adds the video view of one optional module. */
    fun registerVideo(make: (VideoProps) -> ViewContent) {
        check(video == null) { "two modules show video" }
        video = make
    }

    /** Adds the map view of one optional module. */
    fun registerMap(make: (MapProps) -> ViewContent) {
        check(map == null) { "two modules show map" }
        map = make
    }

    internal fun screen(request: AskRequest): AskScreen? =
        asks.firstNotNullOfOrNull { it(request) }

    internal fun content(node: Node, renderer: Renderer): ViewContent = when (node.kind) {
        Kind.Web -> web(node, renderer)
        Kind.Video -> video?.invoke(VideoDescription(node) { renderer.send(Event.Played(node.id, it)) })
            ?: error("Ferrux: Video has no view; link the `video` module and write `override val modules get() = listOf(VideoViews)` in FerruxActivity")
        Kind.Map -> map?.invoke(MapDescription(node) { renderer.send(Event.Activated(it)) })
            ?: error("Ferrux: Map has no view; link the `map` module and write `override val modules get() = listOf(MapViews)` in FerruxActivity")
        else -> error("Ferrux: a ${node.kind} is not a view")
    }
}
