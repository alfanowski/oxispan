package dev.ferrux

import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.ListItem
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.SwipeToDismissBox
import androidx.compose.material3.SwipeToDismissBoxValue
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.rememberSwipeToDismissBoxState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.semantics.CustomAccessibilityAction
import androidx.compose.ui.semantics.clearAndSetSemantics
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
private fun Node.speakActions(actions: List<Node>, renderer: Renderer): Modifier =
    if (actions.isEmpty()) {
        Modifier
    } else {
        Modifier.semantics {
            customActions = actions.map { action ->
                CustomAccessibilityAction(action.props.title) {
                    renderer.perform(action)
                    true
                }
            }
        }
    }

/** `Row` in a list or a section: its picture, title, detail and badge, with its own actions. */
@Composable
internal fun RowItem(row: Node, renderer: Renderer, modifier: Modifier) {
    val props = row.props
    val actions = row.rowActions()
    val picture: (@Composable () -> Unit)? = if (props.source != null || props.symbol != null) {
        { RowPicture(props, Modifier.size(40.dp), ContentScale.Crop) }
    } else {
        null
    }
    val badge: (@Composable () -> Unit)? = if (props.badge > 0) {
        { CountBadge(props.badge) }
    } else {
        null
    }
    val detail = slot(props.detail) { Text(it) }
    val voice = row.speakActions(actions, renderer)
    val rowContent: @Composable (Modifier) -> Unit = { place ->
        if (props.opens) {
            ListItem(
                onClick = { renderer.perform(row) },
                modifier = place,
                leadingContent = picture,
                trailingContent = badge,
                supportingContent = detail,
                colors = seeThrough(),
            ) { Text(props.title) }
        } else {
            ListItem(
                place,
                leadingContent = picture,
                trailingContent = badge,
                supportingContent = detail,
                colors = seeThrough(),
            ) { Text(props.title) }
        }
    }
    if (actions.isEmpty()) {
        rowContent(modifier.then(voice))
        return
    }
    val state = rememberSwipeToDismissBoxState()
    val scope = rememberCoroutineScope()
    SwipeToDismissBox(
        state = state,
        modifier = modifier,
        enableDismissFromStartToEnd = false,
        backgroundContent = {
            val shown = state.settledValue == SwipeToDismissBoxValue.EndToStart
            Row(
                Modifier.fillMaxSize()
                    .then(if (shown) Modifier else Modifier.clearAndSetSemantics {}),
                horizontalArrangement = Arrangement.End,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                for (action in actions) {
                    SwipeAction(action, renderer) {
                        scope.launch { state.reset() }
                    }
                }
            }
        },
        content = { rowContent(Modifier.fillMaxWidth().then(voice)) },
    )
}

/** One action shown behind its row. The core removes the row, so the row always comes back if it does not. */
@Composable
private fun SwipeAction(action: Node, renderer: Renderer, done: () -> Unit) {
    val props = action.props
    val colors = if (props.role == Role.Destructive) {
        ButtonDefaults.textButtonColors(contentColor = MaterialTheme.colorScheme.error)
    } else {
        ButtonDefaults.textButtonColors()
    }
    Tipped(props.tip) {
        TextButton(
            onClick = { renderer.perform(action) { done() } },
            enabled = props.enabled,
            colors = colors,
        ) {
            props.symbol?.let {
                SymbolIcon(it, Modifier.size(ButtonDefaults.IconSize))
                Spacer(Modifier.width(ButtonDefaults.IconSpacing))
            }
            Text(props.title)
        }
    }
}

/** A cell of a grid or a carousel: its picture, title, detail and badge, and the row's actions. */
@Composable
internal fun GridCell(row: Node, renderer: Renderer, modifier: Modifier) {
    val props = row.props
    val actions = row.rowActions()
    var menu by remember { mutableStateOf(false) }
    val voice = row.speakActions(actions, renderer)
    val longClick: (() -> Unit)? = if (actions.isEmpty()) null else { { menu = true } }
    val clickable = if (props.opens || actions.isNotEmpty()) {
        Modifier.combinedClickable(
            onClick = { if (props.opens) renderer.perform(row) },
            onLongClick = longClick,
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
        if (actions.isNotEmpty()) {
            DropdownMenu(menu, onDismissRequest = { menu = false }) {
                MenuItems(actions, renderer, onDismiss = { menu = false })
            }
        }
    }
}
