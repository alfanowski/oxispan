package dev.ferrux

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.lifecycle.ViewModel
import dev.ferrux.custom.Drawing

/** The running app and what it shows. It outlives the activity when the device turns, and stops with the last one. */
internal class Renderer private constructor(
    drawings: List<Drawing<*, *>>,
    internal val tree: Tree,
) : ViewModel() {
    /** What the app draws by itself, by the name of the component. */
    private val drawings = drawings.associateBy { it.component.name }

    private var core: Core? = null

    init {
        check(this.drawings.size == drawings.size) { "two drawings are of the same component" }
        Native.load()
        // Before the core starts, so that nothing is said through bindings that are out of date.
        for ((name, drawing) in this.drawings) drawing.component.origin.verify(name)
        tree.onEvent = { event -> core?.send(event) }
    }

    constructor(drawings: List<Drawing<*, *>> = emptyList()) : this(drawings, Tree()) {
        core = Core(tree::apply)
    }

    /** For tests: a tree built from ops, with every event handed to [onEvent]. */
    constructor(tree: Tree, onEvent: (Event) -> Unit, drawings: List<Drawing<*, *>> = emptyList()) :
        this(drawings, tree) {
        tree.onEvent = onEvent
    }

    /** What the app started on, once the first batch is here. */
    val start: Node? get() = tree.root.children.firstOrNull()

    /** The action whose question is on the screen. */
    var asking by mutableStateOf<Node?>(null)
        private set

    fun send(event: Event) = tree.onEvent(event)

    /** The drawing that the app registered for [component]. */
    fun drawing(component: String): Drawing<*, *> =
        checkNotNull(drawings[component]) { "nothing draws $component: `drawings` of the activity has to be `Drawings.all`" }

    /** Does [action], after its question if it has one. */
    fun perform(action: Node) {
        if (action.child(Kind.Confirm) == null) act(action) else asking = action
    }

    fun answer(yes: Boolean) {
        val action = asking ?: return
        asking = null
        if (yes) act(action)
    }

    private fun act(action: Node) {
        if (action.kind == Kind.Action && action.props.on != null) toggle(action) else send(Event.Activated(action.id))
    }

    /** Flips a toggle action and tells the core. One place, wherever the action is. */
    fun toggle(action: Node) {
        val on = action.props.on != true
        action.props = action.props.copy(on = on)
        send(Event.Toggled(action.id, on))
    }

    override fun onCleared() = core?.stop()
}
