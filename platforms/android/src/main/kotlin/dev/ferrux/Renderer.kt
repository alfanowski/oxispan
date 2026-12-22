package dev.ferrux

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.lifecycle.ViewModel

/** The running app and what it shows. It outlives the activity when the device turns, and stops with the last one. */
internal class Renderer : ViewModel() {
    private val tree = Tree(::send)
    private val core = Core(tree::apply)

    /** What the app started on, once the first batch is here. */
    val start: Node? get() = tree.root.children.firstOrNull()

    /** The action whose question is on the screen. */
    var asking by mutableStateOf<Node?>(null)
        private set

    fun send(event: Event) = core.send(event)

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
