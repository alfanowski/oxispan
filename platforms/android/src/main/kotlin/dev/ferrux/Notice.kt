package dev.ferrux

import android.content.Context
import android.view.accessibility.AccessibilityManager
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Snackbar
import androidx.compose.material3.SnackbarData
import androidx.compose.material3.SnackbarDuration
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.SnackbarVisuals
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.State
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalLifecycleOwner
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleEventObserver
import kotlinx.coroutines.delay

/** How long a notice stays when nothing keeps it. */
private const val NOTICE_LIFETIME = 6_000L

private class NoticeVisuals(
    override val message: String,
    override val actionLabel: String?,
    val action: Node?,
) : SnackbarVisuals {
    override val withDismissAction = true
    override val duration = SnackbarDuration.Indefinite
}

/** The page's one notice, in a Material snackbar: its time, replacement, dismissal and `Left`. */
@Composable
internal fun NoticeHost(page: Node, renderer: Renderer, modifier: Modifier = Modifier) {
    val host = remember { SnackbarHostState() }
    val notice = page.children.lastOrNull { it.kind == Kind.Notice && !it.left }
    val active by rememberResumed()
    val reading by rememberAccessibilityReading()
    if (notice != null) {
        NoticeFlow(host, notice, renderer, active, reading)
        val current = host.currentSnackbarData
        BackHandler(enabled = current != null) { current?.dismiss() }
    }
    SnackbarHost(host, modifier) { data ->
        val visuals = data.visuals as? NoticeVisuals
        if (visuals != null) NoticeSnackbar(data, visuals.action, renderer)
    }
}

@Composable
private fun NoticeFlow(
    host: SnackbarHostState,
    notice: Node,
    renderer: Renderer,
    active: Boolean,
    reading: Boolean,
) {
    val action = notice.child(Kind.Action)
    val message = notice.props.title
    val actionTitle = action?.props.title?.takeIf { it.isNotEmpty() }
    val content = listOfNotNull(message, actionTitle).joinToString(", ")
    LaunchedEffect(notice.id, action?.id, content) {
        host.showSnackbar(NoticeVisuals(message, actionTitle, action))
        if (!notice.left) renderer.leave(notice)
    }
    // The whole wait starts again whenever the notice changes, the app stops being active, or someone reads it.
    LaunchedEffect(notice.id, action?.id, content, active, reading, renderer.asking) {
        if (active && !reading && renderer.asking == null) {
            delay(NOTICE_LIFETIME)
            host.currentSnackbarData?.dismiss()
        }
    }
}

@Composable
private fun NoticeSnackbar(data: SnackbarData, action: Node?, renderer: Renderer) {
    val dismiss = stringResource(R.string.ferrux_dismiss)
    val actionContent: (@Composable () -> Unit)? =
        if (action == null) null else ({ NoticeAction(action, data, renderer) })
    Snackbar(
        modifier = Modifier.padding(12.dp),
        action = actionContent,
        dismissAction = {
            IconButton(onClick = { data.dismiss() }) {
                Icon(painterResource(R.drawable.ferrux_close), dismiss)
            }
        },
        content = { Text(data.visuals.message) },
    )
}

@Composable
private fun NoticeAction(action: Node, data: SnackbarData, renderer: Renderer) {
    val props = action.props
    val colors = if (props.role == Role.Destructive) {
        ButtonDefaults.textButtonColors(contentColor = MaterialTheme.colorScheme.error)
    } else {
        ButtonDefaults.textButtonColors()
    }
    Tipped(props.tip) {
        TextButton(
            onClick = { renderer.perform(action) { performed -> if (performed) data.performAction() } },
            enabled = props.enabled,
            colors = colors,
        ) { Text(props.title) }
    }
}

@Composable
private fun rememberResumed(): State<Boolean> {
    val owner = LocalLifecycleOwner.current
    val resumed = remember(owner) {
        mutableStateOf(owner.lifecycle.currentState.isAtLeast(Lifecycle.State.RESUMED))
    }
    DisposableEffect(owner) {
        val observer = LifecycleEventObserver { _, _ ->
            resumed.value = owner.lifecycle.currentState.isAtLeast(Lifecycle.State.RESUMED)
        }
        owner.lifecycle.addObserver(observer)
        onDispose { owner.lifecycle.removeObserver(observer) }
    }
    return resumed
}

@Composable
private fun rememberAccessibilityReading(): State<Boolean> {
    val context = LocalContext.current
    val manager = remember(context) {
        context.getSystemService(Context.ACCESSIBILITY_SERVICE) as? AccessibilityManager
    }
    val reading = remember(manager) {
        mutableStateOf(manager != null && (manager.isEnabled || manager.isTouchExplorationEnabled))
    }
    DisposableEffect(manager) {
        if (manager == null) {
            onDispose {}
        } else {
            val update = { reading.value = manager.isEnabled || manager.isTouchExplorationEnabled }
            val state = AccessibilityManager.AccessibilityStateChangeListener { update() }
            val touch = AccessibilityManager.TouchExplorationStateChangeListener { update() }
            manager.addAccessibilityStateChangeListener(state)
            manager.addTouchExplorationStateChangeListener(touch)
            onDispose {
                manager.removeAccessibilityStateChangeListener(state)
                manager.removeTouchExplorationStateChangeListener(touch)
            }
        }
    }
    return reading
}
