package dev.ferrux

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.AppBarRow
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonColors
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.CheckableDropdownMenuItem
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.ExtendedFloatingActionButton
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.FilledTonalToggleButton
import androidx.compose.material3.FloatingActionButton
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.MenuDefaults
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedToggleButton
import androidx.compose.material3.PlainTooltip
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.ToggleButton
import androidx.compose.material3.ToggleButtonDefaults
import androidx.compose.material3.TooltipAnchorPosition
import androidx.compose.material3.TooltipBox
import androidx.compose.material3.TooltipDefaults
import androidx.compose.material3.animateFloatingActionButton
import androidx.compose.material3.rememberTooltipState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource

/** The icon for [symbol]. Without a [description], what is beside it already says it. */
@Composable
internal fun SymbolIcon(
    symbol: Symbol,
    modifier: Modifier = Modifier,
    description: String? = null,
    tint: Color = LocalContentColor.current,
) = Icon(painterResource(symbol.icon), description, modifier, tint)

/** A slot that shows [value], or no slot when there is none: Material leaves room for one that is there. */
internal fun <T : Any> slot(value: T?, content: @Composable (T) -> Unit): (@Composable () -> Unit)? {
    if (value == null) return null
    return { content(value) }
}

/**
 * Material's tooltip for an action. [content] gets the layout modifier to keep: one that has a
 * tooltip hands it to the tooltip box, which already gives TalkBack the tooltip on its own.
 */
@Composable
internal fun Tipped(tip: String?, modifier: Modifier = Modifier, content: @Composable (Modifier) -> Unit) {
    if (tip.isNullOrEmpty()) {
        content(modifier)
        return
    }
    TooltipBox(
        positionProvider = TooltipDefaults.rememberTooltipPositionProvider(TooltipAnchorPosition.Above),
        tooltip = { PlainTooltip { Text(tip) } },
        state = rememberTooltipState(),
        modifier = modifier,
    ) { content(Modifier) }
}

/** The colour of a text button, red when its action is destructive. */
@Composable
internal fun Role.textButtonColors(): ButtonColors =
    if (this == Role.Destructive) {
        ButtonDefaults.textButtonColors(contentColor = MaterialTheme.colorScheme.error)
    } else {
        ButtonDefaults.textButtonColors()
    }

@Composable
private fun ActionLabel(props: Props) {
    props.symbol?.let {
        SymbolIcon(it, Modifier.size(ButtonDefaults.IconSize))
        Spacer(Modifier.width(ButtonDefaults.IconSpacing))
    }
    Text(props.title)
}

/** `Action`, in the page itself: a button, or the toggle button of Material when it is a toggle action. */
@Composable
internal fun ActionButton(action: Node, renderer: Renderer, modifier: Modifier = Modifier) {
    val props = action.props
    val content: @Composable RowScope.() -> Unit = { ActionLabel(props) }
    val onClick = { renderer.perform(action) }
    val onCheckedChange: (Boolean) -> Unit = { onClick() }
    val on = props.on
    val enabled = props.enabled
    Tipped(props.tip, modifier) { place ->
        when (props.role) {
            Role.Primary -> if (on == null) {
                Button(onClick, place, enabled = enabled, content = content)
            } else {
                ToggleButton(on, onCheckedChange, place, enabled = enabled, content = content)
            }
            Role.Secondary -> if (on == null) {
                FilledTonalButton(onClick, place, enabled = enabled, content = content)
            } else {
                FilledTonalToggleButton(on, onCheckedChange, place, enabled = enabled, content = content)
            }
            Role.Destructive -> {
                val error = MaterialTheme.colorScheme.error
                if (on == null) {
                    OutlinedButton(
                        onClick,
                        place,
                        enabled = enabled,
                        colors = ButtonDefaults.outlinedButtonColors(contentColor = error),
                        content = content,
                    )
                } else {
                    OutlinedToggleButton(
                        on,
                        onCheckedChange,
                        place,
                        enabled = enabled,
                        colors = ToggleButtonDefaults.colors(contentColor = error, checkedContentColor = error),
                        content = content,
                    )
                }
            }
        }
    }
}

/** `Action`, when it is the one thing a page is for. Material hides this button with its own motion. */
@Composable
internal fun FloatingAction(action: Node, renderer: Renderer) {
    val props = action.props
    val onClick = { renderer.perform(action) }
    Tipped(props.tip, Modifier.animateFloatingActionButton(props.enabled, Alignment.Center)) { place ->
        when (val symbol = props.symbol) {
            null -> ExtendedFloatingActionButton(onClick, place) { Text(props.title) }
            else -> FloatingActionButton(onClick, place) { SymbolIcon(symbol, description = props.title) }
        }
    }
}

/** The icon of an action in a bar, with its tip. The bar draws the button, and has no name for it but this one. */
@Composable
private fun BarIcon(props: Props, symbol: Symbol) {
    val tint = if (props.enabled && props.role == Role.Destructive) {
        MaterialTheme.colorScheme.error
    } else {
        LocalContentColor.current
    }
    Tipped(props.tip) { place -> SymbolIcon(symbol, place, description = props.title, tint = tint) }
}

/** The actions and the menus of a page, in its bar. Material allows three, and the rest go behind one more. */
@Composable
internal fun BarActions(offers: List<Node>, renderer: Renderer) {
    if (offers.isEmpty()) return
    AppBarRow(maxItemCount = 3) {
        for (offer in offers) {
            val props = offer.props
            val symbol = props.symbol
            val onClick = { renderer.perform(offer) }
            val toggle = props.on != null
            when {
                offer.kind == Kind.Menu -> customItem(
                    appbarContent = { MenuButton(offer, renderer) },
                    menuContent = { overflow ->
                        MenuItems(offer.children, overflow::dismiss) { renderer.perform(it) }
                    },
                )
                toggle && symbol != null -> toggleableItem(
                    checked = props.on == true,
                    onCheckedChange = { _ -> renderer.perform(offer) },
                    icon = { BarIcon(props, symbol) },
                    label = props.title,
                    enabled = props.enabled,
                )
                toggle -> customItem(
                    appbarContent = { ActionButton(offer, renderer) },
                    menuContent = { overflow -> MenuItems(listOf(offer), overflow::dismiss) { renderer.perform(it) } },
                )
                symbol == null -> customItem(
                    appbarContent = {
                        Tipped(props.tip) { place ->
                            TextButton(onClick, place, enabled = props.enabled) { Text(props.title) }
                        }
                    },
                    menuContent = { overflow -> MenuItems(listOf(offer), overflow::dismiss) { renderer.perform(it) } },
                )
                else -> clickableItem(
                    onClick = onClick,
                    icon = { BarIcon(props, symbol) },
                    label = props.title,
                    enabled = props.enabled,
                )
            }
        }
    }
}

/** `Menu`: a button, and its actions under it. */
@Composable
private fun MenuButton(menu: Node, renderer: Renderer) {
    var isOpen by remember { mutableStateOf(false) }
    Box {
        Tipped(menu.props.tip) { place ->
            IconButton(onClick = { isOpen = true }, modifier = place) {
                SymbolIcon(menu.props.symbol ?: Symbol.More, description = menu.props.title)
            }
        }
        ActionMenu(menu, renderer, isOpen, onDismiss = { isOpen = false })
    }
}

@Composable
internal fun ActionMenu(menu: Node, renderer: Renderer, isOpen: Boolean, onDismiss: () -> Unit) {
    DropdownMenu(isOpen, onDismiss) { MenuItems(menu.children, onDismiss) { renderer.perform(it) } }
}

@Composable
internal fun MenuItems(actions: List<Node>, onDismiss: () -> Unit, onAction: (Node) -> Unit) {
    val error = MaterialTheme.colorScheme.error
    for (action in actions) {
        val props = action.props
        val text: @Composable () -> Unit = { Text(props.title) }
        val icon = slot(props.symbol) { SymbolIcon(it) }
        val enabled = props.enabled
        val click = {
            onDismiss()
            onAction(action)
        }
        val on = props.on
        val destructive = props.role == Role.Destructive
        Tipped(props.tip) { place ->
            if (on != null) {
                CheckableDropdownMenuItem(
                    checked = on,
                    onCheckedChange = { _ -> click() },
                    text = text,
                    shapes = MenuDefaults.itemShapes(),
                    modifier = place,
                    leadingIcon = icon,
                    enabled = enabled,
                    colors = if (destructive) {
                        MenuDefaults.selectableItemColors(
                            textColor = error,
                            leadingIconColor = error,
                            selectedTextColor = error,
                            selectedLeadingIconColor = error,
                        )
                    } else {
                        MenuDefaults.selectableItemColors()
                    },
                )
            } else {
                DropdownMenuItem(
                    text = text,
                    onClick = click,
                    modifier = place,
                    leadingIcon = icon,
                    enabled = enabled,
                    colors = if (destructive) {
                        MenuDefaults.itemColors(textColor = error, leadingIconColor = error)
                    } else {
                        MenuDefaults.itemColors()
                    },
                )
            }
        }
    }
}

/** `Confirm`: asked before its action is sent. The core hears nothing of a no. */
@Composable
internal fun Question(renderer: Renderer) {
    val action = renderer.asking ?: return
    val question = action.child(Kind.Confirm) ?: return
    AlertDialog(
        onDismissRequest = { renderer.answer(yes = false) },
        confirmButton = {
            TextButton(
                onClick = { renderer.answer(yes = true) },
                enabled = action.props.enabled,
                colors = action.props.role.textButtonColors(),
            ) {
                Text(action.props.title)
            }
        },
        dismissButton = { SystemButton(android.R.string.cancel) { renderer.answer(yes = false) } },
        title = { Text(question.props.title) },
        text = slot(question.props.detail) { Text(it) },
    )
}

/** A dialog's button that says one of the system's own words, already translated. */
@Composable
internal fun SystemButton(word: Int, onClick: () -> Unit) = TextButton(onClick) { Text(stringResource(word)) }
