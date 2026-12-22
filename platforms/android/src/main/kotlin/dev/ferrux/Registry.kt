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

    init {
        register(::coreAsk)
        for (module in modules) module.register(this)
    }

    /** Adds the system screens of one optional module. */
    fun register(screen: AskHandler) {
        asks += screen
    }

    internal fun screen(request: AskRequest): AskScreen? =
        asks.firstNotNullOfOrNull { it(request) }
}
