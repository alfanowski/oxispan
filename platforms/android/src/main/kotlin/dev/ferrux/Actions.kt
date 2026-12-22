package dev.ferrux

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.scaleIn
import androidx.compose.animation.scaleOut
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.AppBarRow
import androidx.compose.material3.Button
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
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.ToggleButton
import androidx.compose.material3.ToggleButtonDefaults
import androidx.compose.material3.ToggleFloatingActionButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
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

@Composable
private fun ActionLabel(props: Props) {
    props.symbol?.let {
        SymbolIcon(it, Modifier.size(ButtonDefaults.IconSize))
        Spacer(Modifier.width(ButtonDefaults.IconSpacing))
    }
    Text(props.title)
}

/** `Action`, in the page itself. */
@Composable
internal fun ActionButton(action: Node, renderer: Renderer, modifier: Modifier = Modifier) {
    if (action.props.on != null) {
        ToggleActionButton(action, renderer, modifier)
        return
    }
    val props = action.props
    val onClick = { renderer.perform(action) }
    when (props.role) {
        Role.Primary -> Button(onClick, modifier, props.enabled) { ActionLabel(props) }
        Role.Secondary -> FilledTonalButton(onClick, modifier, props.enabled) { ActionLabel(props) }
        Role.Destructive -> OutlinedButton(
            onClick,
            modifier,
            props.enabled,
            colors = ButtonDefaults.outlinedButtonColors(contentColor = MaterialTheme.colorScheme.error),
        ) { ActionLabel(props) }
    }
}

/** A toggle action in the page: the toggle button of Material, one shape for each role. */
@Composable
internal fun ToggleActionButton(action: Node, renderer: Renderer, modifier: Modifier = Modifier) {
    val props = action.props
    val checked = props.on == true
    val onCheckedChange: (Boolean) -> Unit = { renderer.perform(action) }
    val error = MaterialTheme.colorScheme.error
    when (props.role) {
        Role.Primary -> ToggleButton(checked, onCheckedChange, modifier, enabled = props.enabled) { ActionLabel(props) }
        Role.Secondary -> FilledTonalToggleButton(checked, onCheckedChange, modifier, enabled = props.enabled) {
            ActionLabel(props)
        }
        Role.Destructive -> OutlinedToggleButton(
            checked,
            onCheckedChange,
            modifier,
            enabled = props.enabled,
            colors = ToggleButtonDefaults.colors(contentColor = error, checkedContentColor = error),
        ) { ActionLabel(props) }
    }
}

/** `Action`, when it is the one thing a page is for. Material never disables this button: it goes away. */
@Composable
internal fun FloatingAction(action: Node, renderer: Renderer) {
    val props = action.props
    val onClick = { renderer.perform(action) }
    AnimatedVisibility(props.enabled, enter = scaleIn(), exit = scaleOut()) {
        if (props.on != null) {
            ToggleFloatingActionButton(
                checked = props.on == true,
                onCheckedChange = { renderer.perform(action) },
            ) {
                when (val symbol = props.symbol) {
                    null -> Text(props.title)
                    else -> SymbolIcon(symbol, description = props.title)
                }
            }
        } else {
            when (val symbol = props.symbol) {
                null -> ExtendedFloatingActionButton(onClick) { Text(props.title) }
                else -> FloatingActionButton(onClick) { SymbolIcon(symbol, description = props.title) }
            }
        }
    }
}

/** The actions and the menus of a page, in its bar. Material allows three, and the rest go behind one more. */
@Composable
internal fun BarActions(offers: List<Node>, renderer: Renderer) {
    if (offers.isEmpty()) return
    val error = MaterialTheme.colorScheme.error
    AppBarRow(maxItemCount = 3) {
        for (offer in offers) {
            val props = offer.props
            val symbol = props.symbol
            val onClick = { renderer.perform(offer) }
            val toggle = props.on != null
            when {
                offer.kind == Kind.Menu -> customItem(
                    appbarContent = { MenuButton(offer, renderer) },
                    menuContent = { overflow -> MenuItems(offer.children, renderer, overflow::dismiss) },
                )
                toggle && symbol != null -> toggleableItem(
                    checked = props.on == true,
                    onCheckedChange = { _ -> renderer.perform(offer) },
                    icon = {
                        val isRed = props.enabled && props.role == Role.Destructive
                        SymbolIcon(symbol, tint = if (isRed) error else LocalContentColor.current)
                    },
                    label = props.title,
                    enabled = props.enabled,
                )
                toggle -> customItem(
                    appbarContent = { ToggleActionButton(offer, renderer) },
                    menuContent = { overflow -> MenuItems(listOf(offer), renderer, overflow::dismiss) },
                )
                symbol == null -> customItem(
                    appbarContent = { TextButton(onClick, enabled = props.enabled) { Text(props.title) } },
                    menuContent = { overflow -> MenuItems(listOf(offer), renderer, overflow::dismiss) },
                )
                else -> clickableItem(
                    onClick = onClick,
                    icon = {
                        val isRed = props.enabled && props.role == Role.Destructive
                        SymbolIcon(symbol, tint = if (isRed) error else LocalContentColor.current)
                    },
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
        IconButton(onClick = { isOpen = true }) {
            SymbolIcon(menu.props.symbol ?: Symbol.More, description = menu.props.title)
        }
        ActionMenu(menu, renderer, isOpen, onDismiss = { isOpen = false })
    }
}

@Composable
internal fun ActionMenu(menu: Node, renderer: Renderer, isOpen: Boolean, onDismiss: () -> Unit) {
    DropdownMenu(isOpen, onDismiss) { MenuItems(menu.children, renderer, onDismiss) }
}

@Composable
private fun MenuItems(actions: List<Node>, renderer: Renderer, onDismiss: () -> Unit) {
    val error = MaterialTheme.colorScheme.error
    for (action in actions) {
        val props = action.props
        if (props.on != null) {
            CheckableDropdownMenuItem(
                checked = props.on == true,
                onCheckedChange = { _ ->
                    onDismiss()
                    renderer.perform(action)
                },
                text = { Text(props.title) },
                shapes = MenuDefaults.itemShapes(),
                leadingIcon = slot(props.symbol) { SymbolIcon(it) },
                enabled = props.enabled,
                colors = if (props.role == Role.Destructive) {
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
                text = { Text(props.title) },
                onClick = {
                    onDismiss()
                    renderer.perform(action)
                },
                leadingIcon = slot(props.symbol) { SymbolIcon(it) },
                enabled = props.enabled,
                colors = if (props.role == Role.Destructive) {
                    MenuDefaults.itemColors(textColor = error, leadingIconColor = error)
                } else {
                    MenuDefaults.itemColors()
                },
            )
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
            val colors = if (action.props.role == Role.Destructive) {
                ButtonDefaults.textButtonColors(contentColor = MaterialTheme.colorScheme.error)
            } else {
                ButtonDefaults.textButtonColors()
            }
            TextButton({ renderer.answer(yes = true) }, enabled = action.props.enabled, colors = colors) {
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
