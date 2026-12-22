package dev.ferrux

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.lifecycle.ViewModel
import dev.ferrux.custom.Drawing

/** The running app and what it shows. It outlives the activity when the device turns, and stops with the last one. */
internal class Renderer(drawings: List<Drawing<*, *>>) : ViewModel() {
    /** What the app draws by itself, by the name of the component. */
    private val drawings = drawings.associateBy { it.component.name }

    init {
        check(this.drawings.size == drawings.size) { "two drawings are of the same component" }
        Native.load()
        // Before the core starts, so that nothing is said through bindings that are out of date.
        for ((name, drawing) in this.drawings) drawing.component.origin.verify(name)
    }

    private val tree = Tree(::send)
    private val core = Core(tree::apply)

    /** What the app started on, once the first batch is here. */
    val start: Node? get() = tree.root.children.firstOrNull()

    /** The action whose question is on the screen. */
    var asking by mutableStateOf<Node?>(null)
        private set

    /** The drawing that the app registered for [component]. */
    fun drawing(component: String): Drawing<*, *> =
        checkNotNull(drawings[component]) { "nothing draws $component: `drawings` of the activity has to be `Drawings.all`" }

    // The type is written because `core` needs `tree`, which needs this.
    fun send(event: Event): Unit = core.send(event)

    /** Does [action], after its question if it has one. */
    fun perform(action: Node) {
        if (action.child(Kind.Confirm) == null) send(Event.Activated(action.id)) else asking = action
    }

    fun answer(yes: Boolean) {
        val action = asking ?: return
        asking = null
        if (yes) send(Event.Activated(action.id))
    }

    override fun onCleared() = core.stop()
}
