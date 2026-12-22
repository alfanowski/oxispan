package dev.ferrux

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.lifecycle.ViewModel
import dev.ferrux.custom.Drawing

/** The running app and what it shows. It outlives the activity when the device turns, and stops with the last one. */
internal class Renderer(
    drawings: List<Drawing<*, *>> = emptyList(),
    open: ((Batch) -> Unit) -> Link = ::Core,
) : ViewModel() {
    /** What the app draws by itself, by the name of the component. */
    private val drawings = drawings.associateBy { it.component.name }
    private val tree = Tree(::send)
    private val link: Link

    init {
        check(this.drawings.size == drawings.size) { "two drawings are of the same component" }
        if (this.drawings.isNotEmpty()) {
            Native.load()
            // Before the core starts, so that nothing is said through bindings that are out of date.
            for ((name, drawing) in this.drawings) drawing.component.origin.verify(name)
        }
        link = open(tree::apply)
    }

    /** What the app started on, once the first batch is here. */
    val start: Node? get() = tree.root.children.firstOrNull()

    /** The action whose question is on the screen. */
    var asking by mutableStateOf<Node?>(null)
        private set

    /** Who hears the answer to [asking]. */
    private var answered: ((Boolean) -> Unit)? = null

    fun send(event: Event) = link.send(event)

    /** The one place `Left` is said, once what left is out of sight or put back. */
    fun leave(node: Node) {
        node.left = true
        send(Event.Left(node.id))
    }

    /** The drawing that the app registered for [component]. */
    fun drawing(component: String): Drawing<*, *> =
        checkNotNull(drawings[component]) { "nothing draws $component: `drawings` of the activity has to be `Drawings.all`" }

    /** Does [action], after its question if it has one. [after] hears whether it was done. */
    fun perform(action: Node, after: ((Boolean) -> Unit)? = null) {
        if (action.child(Kind.Confirm) == null) {
            act(action)
            after?.invoke(true)
        } else {
            // A question that is replaced was answered no.
            answer(yes = false)
            answered = after
            asking = action
        }
    }

    fun answer(yes: Boolean) {
        val action = asking ?: return
        val after = answered
        asking = null
        answered = null
        if (yes) act(action)
        after?.invoke(yes)
    }

    private fun act(action: Node) {
        if (action.kind == Kind.Action && action.props.on != null) toggle(action) else send(Event.Activated(action.id))
    }

    /** The user changed [node]: show it now, and tell the core. */
    fun change(node: Node, event: Event, change: (Props) -> Props) {
        node.props = change(node.props)
        send(event)
    }

    /** Flips a toggle action and tells the core. One place, wherever the action is. */
    fun toggle(action: Node) {
        val on = action.props.on != true
        change(action, Event.Toggled(action.id, on)) { it.copy(on = on) }
    }

    override fun onCleared() = link.stop()
}
