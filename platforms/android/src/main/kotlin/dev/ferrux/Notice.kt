package dev.ferrux

import androidx.compose.foundation.layout.padding
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.Snackbar
import androidx.compose.material3.SnackbarData
import androidx.compose.material3.SnackbarDefaults
import androidx.compose.material3.SnackbarDuration
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.SnackbarVisuals
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalAccessibilityManager
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.lifecycle.repeatOnLifecycle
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
    val host = remember(page) { SnackbarHostState() }
    val notice = page.children.lastOrNull { it.kind == Kind.Notice && !it.left }
    if (notice != null) NoticeFlow(host, notice, renderer)
    SnackbarHost(host, modifier) { data ->
        val visuals = data.visuals as? NoticeVisuals
        if (visuals != null) NoticeSnackbar(data, visuals.action, renderer)
    }
}

@Composable
private fun NoticeFlow(host: SnackbarHostState, notice: Node, renderer: Renderer) {
    val owner = LocalLifecycleOwner.current
    val accessibility = LocalAccessibilityManager.current
    val action = notice.child(Kind.Action)
    val message = notice.props.title
    val actionTitle = action?.props?.title?.takeIf { it.isNotEmpty() }
    val content = listOfNotNull(message, actionTitle).joinToString(", ")
    val asking = renderer.asking != null
    val lifetime = accessibility?.calculateRecommendedTimeoutMillis(
        NOTICE_LIFETIME,
        containsIcons = true,
        containsText = true,
        containsControls = action != null,
    ) ?: NOTICE_LIFETIME
    LaunchedEffect(notice.id, action?.id, content) {
        host.showSnackbar(NoticeVisuals(message, actionTitle, action))
        if (!notice.left) renderer.leave(notice)
    }
    // The whole wait starts again by itself when the notice changes, the app leaves the
    // foreground, or a question pauses it.
    LaunchedEffect(owner, notice.id, action?.id, content, lifetime, asking) {
        if (!asking) {
            owner.repeatOnLifecycle(Lifecycle.State.RESUMED) {
                delay(lifetime)
                host.currentSnackbarData?.dismiss()
            }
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
    Tipped(props.tip) { place ->
        TextButton(
            onClick = { renderer.perform(action) { performed -> if (performed) data.performAction() } },
            modifier = place,
            enabled = props.enabled,
            colors = ButtonDefaults.textButtonColors(contentColor = SnackbarDefaults.actionColor),
        ) { Text(props.title) }
    }
}
