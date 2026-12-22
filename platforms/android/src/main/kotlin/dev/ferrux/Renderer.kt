package dev.ferrux

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.lifecycle.ViewModel

/** The running app and what it shows. It outlives the activity when the device turns, and stops with the last one. */
internal class Renderer private constructor(internal val tree: Tree) : ViewModel() {
    private var core: Core? = null

    init {
        tree.onEvent = { event -> core?.send(event) }
    }

    constructor() : this(Tree()) {
        core = Core(tree::apply)
    }

    /** For tests: a tree built from ops, with every event handed to [onEvent]. */
    constructor(tree: Tree, onEvent: (Event) -> Unit) : this(tree) {
        tree.onEvent = onEvent
    }

    /** What the app started on, once the first batch is here. */
    val start: Node? get() = tree.root.children.firstOrNull()

    /** The action whose question is on the screen. */
    var asking by mutableStateOf<Node?>(null)
        private set

    fun send(event: Event) = tree.onEvent(event)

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
