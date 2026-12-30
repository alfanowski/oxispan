package dev.oxispan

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
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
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

/** The row's own actions, in order, as far as they can be done now. */
private fun Node.rowActions(): List<Node> =
    children.filter { it.kind == Kind.Action && it.props.enabled }

/** The same actions for a screen reader, wherever the row is. */
private fun List<Node>.speakActions(renderer: Renderer): Modifier =
    Modifier.semantics {
        customActions = map { action ->
            CustomAccessibilityAction(action.props.title) {
                renderer.perform(action)
                true
            }
        }
    }

/** What a row answers to: [tap] opens it, or its menu when it leads nowhere; [hold] opens its menu, and is called [name]. */
private class RowTouch(val tap: (() -> Unit)?, val hold: (() -> Unit)?, val name: String?, val voice: Modifier)

/** [content] with the row's own actions in Material's menu, which opens where the row is. */
@Composable
private fun RowMenu(row: Node, renderer: Renderer, modifier: Modifier, content: @Composable (RowTouch) -> Unit) {
    val actions = row.rowActions()
    val hasMenu = actions.isNotEmpty()
    // A menu that was open when its last action went does not open by itself when one comes.
    var expanded by remember(hasMenu) { mutableStateOf(false) }
    val hold = if (hasMenu) ({ expanded = true }) else null
    val name = if (hasMenu) stringResource(R.string.oxispan_actions) else null
    val voice = if (hasMenu) actions.speakActions(renderer) else Modifier
    Box(modifier) {
        content(RowTouch(tap = if (row.props.opens) ({ renderer.perform(row) }) else hold, hold, name, voice))
        if (hasMenu) {
            DropdownMenu(expanded, onDismissRequest = { expanded = false }) {
                MenuItems(actions, renderer, onDismiss = { expanded = false })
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
    RowMenu(row, renderer, modifier) { touch ->
        if (touch.tap == null) {
            ListItem(
                touch.voice,
                leadingContent = picture,
                trailingContent = badge,
                supportingContent = detail,
                colors = seeThrough(),
            ) { Text(props.title) }
        } else {
            ListItem(
                onClick = touch.tap,
                modifier = touch.voice,
                leadingContent = picture,
                trailingContent = badge,
                supportingContent = detail,
                onLongClick = touch.hold,
                onLongClickLabel = touch.name,
                colors = seeThrough(),
            ) { Text(props.title) }
        }
    }
}

/** A cell of a grid or a carousel: its picture, title, detail and badge, and the row's actions. */
@Composable
internal fun GridCell(row: Node, renderer: Renderer, modifier: Modifier) {
    val props = row.props
    RowMenu(row, renderer, modifier) { touch ->
        val clickable = touch.tap?.let {
            Modifier.combinedClickable(onClick = it, onLongClickLabel = touch.name, onLongClick = touch.hold)
        } ?: Modifier
        Column(
            Modifier.fillMaxWidth().then(clickable).then(touch.voice).padding(8.dp),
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
