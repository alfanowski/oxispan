package dev.ferrux

import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.ListItem
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.CustomAccessibilityAction
import androidx.compose.ui.semantics.customActions
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.launch

/** The row's own actions, in order, as far as they can be done now. */
private fun Node.rowActions(): List<Node> =
    children.filter { it.kind == Kind.Action && it.props.enabled }

/** The same actions for a screen reader, wherever the row is. */
private fun List<Node>.speakActions(renderer: Renderer): Modifier =
    if (isEmpty()) {
        Modifier
    } else {
        Modifier.semantics {
            customActions = map { action ->
                CustomAccessibilityAction(action.props.title) {
                    renderer.perform(action)
                    true
                }
            }
        }
    }

/**
 * A row's own actions in Material's menu: a long press opens it, or a tap when the row leads
 * nowhere. [row] draws the row with what opens the menu, and a question waits until the menu has
 * left the screen.
 */
@Composable
private fun RowMenu(
    actions: List<Node>,
    renderer: Renderer,
    row: @Composable (open: (() -> Unit)?, voice: Modifier) -> Unit,
) {
    if (actions.isEmpty()) {
        row(null, Modifier)
        return
    }
    val voice = actions.speakActions(renderer)
    var expanded by remember { mutableStateOf(false) }
    var pending by remember { mutableStateOf<Node?>(null) }
    val scope = rememberCoroutineScope()
    val open = { expanded = true }
    row(open, voice)
    DropdownMenu(expanded, onDismissRequest = { expanded = false }) {
        DisposableEffect(Unit) {
            onDispose {
                pending?.let { action ->
                    scope.launch {
                        pending = null
                        renderer.perform(action)
                    }
                }
            }
        }
        MenuItems(actions, onDismiss = { expanded = false }) { action ->
            if (action.child(Kind.Confirm) == null) {
                renderer.perform(action)
            } else {
                pending = action
            }
        }
    }
}

/** `Row` in a list or a section: its picture, title, detail and badge, with its own actions. */
@Composable
internal fun RowItem(row: Node, renderer: Renderer, modifier: Modifier) {
    val props = row.props
    val picture = slot(props.source ?: props.symbol) { _ ->
        RowPicture(props, Modifier.size(40.dp), ContentScale.Crop)
    }
    val badge = slot(props.badge.takeIf { it > 0 }) { CountBadge(it) }
    val detail = slot(props.detail) { Text(it) }
    val more = stringResource(R.string.ferrux_actions)
    RowMenu(row.rowActions(), renderer) { open, voice ->
        val tap: (() -> Unit)? = if (props.opens) {
            { renderer.perform(row) }
        } else {
            open
        }
        if (tap == null) {
            ListItem(
                modifier.then(voice),
                leadingContent = picture,
                trailingContent = badge,
                supportingContent = detail,
                colors = seeThrough(),
            ) { Text(props.title) }
        } else {
            ListItem(
                onClick = tap,
                modifier = modifier.then(voice),
                leadingContent = picture,
                trailingContent = badge,
                supportingContent = detail,
                onLongClick = open,
                onLongClickLabel = if (open == null) null else more,
                colors = seeThrough(),
            ) { Text(props.title) }
        }
    }
}

/** A cell of a grid or a carousel: its picture, title, detail and badge, and the row's actions. */
@Composable
internal fun GridCell(row: Node, renderer: Renderer, modifier: Modifier) {
    val props = row.props
    val more = stringResource(R.string.ferrux_actions)
    RowMenu(row.rowActions(), renderer) { open, voice ->
        val clickable = if (props.opens || open != null) {
            Modifier.combinedClickable(
                onClick = { if (props.opens) renderer.perform(row) else open?.invoke() },
                onLongClickLabel = if (open == null) null else more,
                onLongClick = open,
            )
        } else {
            Modifier
        }
        Box(modifier) {
            Column(
                Modifier.fillMaxWidth().then(clickable).then(voice).padding(8.dp),
                horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.spacedBy(4.dp),
            ) {
                if (props.source != null || props.symbol != null) RowPicture(props, Modifier.fillMaxWidth())
                Text(
                    props.title,
                    style = MaterialTheme.typography.titleMedium,
                    textAlign = TextAlign.Center,
                    maxLines = 2,
                    overflow = TextOverflow.Ellipsis,
                )
                props.detail?.let {
                    Text(
                        it,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                        style = MaterialTheme.typography.bodySmall,
                        textAlign = TextAlign.Center,
                        maxLines = 2,
                        overflow = TextOverflow.Ellipsis,
                    )
                }
                CountBadge(props.badge)
            }
        }
    }
}
