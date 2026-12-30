package dev.oxispan

import androidx.activity.ComponentActivity
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.lifecycle.ViewModel
import dev.oxispan.custom.Drawing

/** The running app and what it shows. It outlives the activity when the device turns, and stops with the last one. */
internal class Renderer(
    drawings: List<Drawing<*, *>> = emptyList(),
    modules: List<Module> = emptyList(),
    kept: ByteArray? = null,
    open: (ByteArray?, (Batch) -> Unit) -> Link = ::Core,
) : ViewModel() {
    /** What the app draws by itself, by the name of the component. */
    private val drawings = drawings.associateBy { it.component.name }
    private val tree = Tree(::send, ::forgotten)
    private val link: Link
    private val registry = Registry(modules)

    /** The system screens open now, by the Ask node that asked for them. */
    private val asks = hashMapOf<NodeId, AskSession>()

    /** The view words shown now, by their node. */
    private val views = hashMapOf<NodeId, ViewSlot>()
    private var host: ComponentActivity? = null
    private var saved: ByteArray? = kept

    init {
        check(this.drawings.size == drawings.size) { "two drawings are of the same component" }
        if (this.drawings.isNotEmpty()) {
            Native.load()
            // Before the core starts, so that nothing is said through bindings that are out of date.
            for ((name, drawing) in this.drawings) drawing.component.origin.verify(name)
        }
        link = open(kept, tree::apply)
    }

    /** What the app started on, once the first batch is here. */
    val start: Node? get() = tree.root.children.firstOrNull()

    /** The action whose question is on the screen. */
    var asking by mutableStateOf<Node?>(null)
        private set

    /** Who hears the answer to [asking]. */
    private var answered: ((Boolean) -> Unit)? = null

    fun send(event: Event) = link.send(event)

    /**
     * Settles every field, asks the core for the bytes, and returns them. A late save keeps the
     * bytes the app started from, or the one before, if any.
     */
    fun save(): ByteArray? {
        tree.settle()
        link.save()?.let { saved = it }
        return saved
    }

    /** The one place `Left` is said, once what left is out of sight or put back. */
    fun leave(node: Node) {
        node.left = true
        send(Event.Left(node.id))
    }

    /** The drawing that the app registered for [component]. */
    fun drawing(component: String): Drawing<*, *> =
        checkNotNull(drawings[component]) { "nothing draws $component: `drawings` of the activity has to be `Drawings.all`" }

    /** The view word of [node], kept across compositions and turns. */
    fun slot(node: Node): ViewSlot = views.getOrPut(node.id) {
        ViewSlot(registry.content(node, this)) { views.remove(node.id) }
    }

    private fun forgotten(node: Node) {
        views[node.id]?.forget()
    }

    /**
     * Does [action], after its question if it has one. [after] hears whether it was done: not when
     * the answer is no, nor when the system screen it asks for is already open.
     */
    fun perform(action: Node, after: ((Boolean) -> Unit)? = null) {
        if (action.child(Kind.Confirm) == null) {
            val done = act(action)
            after?.invoke(done)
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
        val done = yes && act(action)
        after?.invoke(done)
    }

    /** Does [action] now. False when it asks for a system screen that is already open. */
    private fun act(action: Node): Boolean {
        val ask = action.child(Kind.Ask)
        when {
            ask != null -> if (ask.id in asks) return false else open(ask)
            action.kind == Kind.Action && action.props.on != null -> toggle(action)
            else -> send(Event.Activated(action.id))
        }
        return true
    }

    /** Shows the system screen that [ask] wants, and hears its one answer. */
    private fun open(ask: Node) {
        val id = ask.id
        val request = ask.props.request
        val screen = request?.let(registry::screen)
        val activity = host
        if (request == null || screen == null || activity == null) {
            deliver(id, AskAnswer.Refused(Refusal.Unavailable))
            return
        }
        val session = AskSession(request, "oxispan.ask.$id") { answer -> deliver(id, answer) }
        asks[id] = session
        session.attach(activity)
        try {
            screen(session, activity)
        } catch (error: RuntimeException) {
            session.send(AskAnswer.failed(error))
        }
    }

    private fun deliver(id: NodeId, answer: AskAnswer) {
        asks.remove(id)
        send(Event.Answered(id, answer))
    }

    /** Gives the open sessions the activity, and registers their pending results again. */
    fun attach(activity: ComponentActivity) {
        host = activity
        for (session in asks.values.toList()) session.attach(activity)
    }

    /** Lets go of [activity] without losing the sessions; the next instance attaches to them. */
    fun detach(activity: ComponentActivity) {
        if (host !== activity) return
        host = null
        for (session in asks.values.toList()) session.detach()
        for (slot in views.values.toList()) slot.detach()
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

    override fun onCleared() {
        for (session in asks.values.toList()) session.abandon()
        asks.clear()
        for (slot in views.values.toList()) slot.release()
        views.clear()
        link.stop()
    }
}
