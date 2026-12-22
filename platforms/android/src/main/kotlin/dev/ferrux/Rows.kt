package dev.ferrux

import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.gestures.AnchoredDraggableState
import androidx.compose.foundation.gestures.DraggableAnchors
import androidx.compose.foundation.gestures.Orientation
import androidx.compose.foundation.gestures.anchoredDraggable
import androidx.compose.foundation.gestures.animateTo
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.ListItem
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.CustomAccessibilityAction
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.customActions
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.launch
import kotlin.math.roundToInt

/** The two ends a row's actions can be left at. */
internal enum class Reveal { Closed, Open }

/** The row revealed on a page, if any. Opening another closes it. */
internal class RowReveal {
    var open: AnchoredDraggableState<Reveal>? by mutableStateOf(null)
        private set

    fun opened(state: AnchoredDraggableState<Reveal>) {
        open = state
    }

    fun closed(state: AnchoredDraggableState<Reveal>) {
        if (open === state) open = null
    }

    fun close() {
        open = null
    }
}

internal val LocalRowReveal = staticCompositionLocalOf<RowReveal?> { null }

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

/** `Row` in a list or a section: its picture, title, detail and badge, with its own actions. */
@Composable
internal fun RowItem(row: Node, renderer: Renderer, modifier: Modifier) {
    val props = row.props
    val actions = row.rowActions()
    val picture = slot(props.source ?: props.symbol) { _ ->
        RowPicture(props, Modifier.size(40.dp), ContentScale.Crop)
    }
    val badge = slot(props.badge.takeIf { it > 0 }) { CountBadge(it) }
    val detail = slot(props.detail) { Text(it) }
    val voice = actions.speakActions(renderer)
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
    RevealingRow(actions, renderer, modifier, voice, rowContent)
}

/**
 * A row beside its actions: closed covers them, open slides the row by their measured width to
 * show them. The drag is end to start, so in right-to-left it slides the other way.
 */
@Composable
private fun RevealingRow(
    actions: List<Node>,
    renderer: Renderer,
    modifier: Modifier,
    voice: Modifier,
    rowContent: @Composable (Modifier) -> Unit,
) {
    val inherited = LocalRowReveal.current
    val fallback = remember { RowReveal() }
    val reveal = inherited ?: fallback
    val state = remember {
        AnchoredDraggableState(
            Reveal.Closed,
            DraggableAnchors {
                Reveal.Closed at 0f
                Reveal.Open at 0f
            },
        )
    }
    val scope = rememberCoroutineScope()
    val ltr = LocalLayoutDirection.current == LayoutDirection.Ltr
    val close: () -> Unit = { scope.launch { state.animateTo(Reveal.Closed) } }

    LaunchedEffect(state) {
        snapshotFlow { state.settledValue }.collect { value ->
            if (value == Reveal.Open) reveal.opened(state) else reveal.closed(state)
        }
    }
    LaunchedEffect(reveal.open) {
        if (reveal.open !== state && state.offset != 0f) state.animateTo(Reveal.Closed)
    }
    DisposableEffect(state, reveal) { onDispose { reveal.closed(state) } }

    val shown = state.settledValue == Reveal.Open
    Box(modifier) {
        Row(
            Modifier.matchParentSize(),
            horizontalArrangement = Arrangement.End,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Row(
                Modifier
                    .onSizeChanged { size ->
                        state.updateAnchors(
                            DraggableAnchors {
                                Reveal.Closed at 0f
                                Reveal.Open at -size.width.toFloat()
                            },
                            newTarget = state.currentValue,
                        )
                    }
                    .then(if (shown) Modifier else Modifier.clearAndSetSemantics {}),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                for (action in actions) {
                    SwipeAction(action, renderer, close)
                }
            }
        }
        rowContent(
            Modifier.fillMaxWidth()
                .offset { IntOffset((if (ltr) state.requireOffset() else -state.requireOffset()).roundToInt(), 0) }
                .anchoredDraggable(state, Orientation.Horizontal)
                .then(voice),
        )
    }
}

/** One action shown behind its row. The core removes the row, so the row always comes back if it does not. */
@Composable
private fun SwipeAction(action: Node, renderer: Renderer, done: () -> Unit) {
    val props = action.props
    Tipped(props.tip) { place ->
        TextButton(
            onClick = { renderer.perform(action) { _ -> done() } },
            modifier = place,
            enabled = props.enabled,
            colors = props.role.textButtonColors(),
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
    val more = stringResource(R.string.ferrux_actions)
    val voice = actions.speakActions(renderer)
    val longClick: (() -> Unit)? = if (actions.isEmpty()) null else { { menu = true } }
    val clickable = if (props.opens || actions.isNotEmpty()) {
        Modifier.combinedClickable(
            onClick = { if (props.opens) renderer.perform(row) else menu = true },
            onLongClickLabel = more.takeIf { actions.isNotEmpty() },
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
