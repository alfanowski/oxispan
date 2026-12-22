package dev.ferrux

import android.annotation.SuppressLint
import android.text.format.DateFormat
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.text.input.TextFieldLineLimits
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.foundation.text.input.setTextAndPlaceCursorAtEnd
import androidx.compose.material3.DatePicker
import androidx.compose.material3.DatePickerDefaults
import androidx.compose.material3.DatePickerDialog
import androidx.compose.material3.DateRangePicker
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.ExposedDropdownMenu
import androidx.compose.material3.ExposedDropdownMenuAnchorType
import androidx.compose.material3.ExposedDropdownMenuBox
import androidx.compose.material3.ExposedDropdownMenuDefaults
import androidx.compose.material3.FilterChip
import androidx.compose.material3.Icon
import androidx.compose.material3.InputChip
import androidx.compose.material3.InputChipDefaults
import androidx.compose.material3.ListItem
import androidx.compose.material3.ListItemDefaults
import androidx.compose.material3.LoadingIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedSecureTextField
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.RangeSlider
import androidx.compose.material3.RangeSliderState
import androidx.compose.material3.Slider
import androidx.compose.material3.SliderState
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TimePicker
import androidx.compose.material3.TimePickerDialog
import androidx.compose.material3.getSelectedDate
import androidx.compose.material3.getSelectedEndDate
import androidx.compose.material3.getSelectedStartDate
import androidx.compose.material3.rememberDatePickerState
import androidx.compose.material3.rememberDateRangePickerState
import androidx.compose.material3.rememberTimePickerState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.autofill.ContentType
import androidx.compose.ui.autofill.contentType
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.platform.LocalResources
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.onClick
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import coil3.compose.AsyncImage
import java.time.LocalDate
import java.time.LocalTime
import java.time.format.DateTimeFormatter
import java.time.format.FormatStyle
import java.util.GregorianCalendar
import kotlin.math.abs
import kotlin.math.round
import androidx.compose.ui.semantics.Role as Semantics

/** Something in a section or in a list. */
@Composable
internal fun Item(node: Node, renderer: Renderer, modifier: Modifier) {
    val item = node.presented ?: return
    when (item.kind) {
        Kind.Row -> RowItem(item, renderer, modifier)
        Kind.Text -> Text(item.props.title, modifier.inset())
        Kind.Image -> ImageItem(item, modifier)
        Kind.Field -> FieldItem(item, modifier)
        Kind.Editor -> EditorItem(item, modifier)
        Kind.Toggle -> ToggleItem(item, renderer, modifier)
        Kind.Choice -> ChoiceItem(item, renderer, modifier)
        Kind.DatePicker -> DateItem(item, renderer, modifier)
        Kind.DateRange -> DateRangeItem(item, renderer, modifier)
        Kind.Slider -> SliderItem(item, renderer, modifier)
        Kind.RangeSlider -> RangeSliderItem(item, renderer, modifier)
        Kind.Filters -> FiltersItem(item, renderer, modifier)
        Kind.Tokens -> TokensItem(item, renderer, modifier)
        Kind.Action -> ActionButton(item, renderer, modifier.inset())
        Kind.Menu -> MenuItem(item, renderer, modifier)
        Kind.Custom -> CustomItem(item, renderer, modifier)
        Kind.Loading -> Box(modifier.fillMaxWidth().padding(32.dp), Alignment.Center) { LoadingIndicator() }
        Kind.Empty, Kind.Failed -> StandIn(item, renderer, modifier)
        else -> error("a ${item.kind} is not an item")
    }
}

/** The room Material gives the text of a list item, for what is not one. */
internal fun Modifier.inset(): Modifier = padding(horizontal = 16.dp, vertical = 8.dp)

/** The page or the sheet behind an item shows through it. */
@Composable
private fun seeThrough() = ListItemDefaults.colors(
    containerColor = Color.Transparent,
    contentColor = MaterialTheme.colorScheme.onSurface,
)

@Composable
private fun RowItem(row: Node, renderer: Renderer, modifier: Modifier) {
    val props = row.props
    val symbol = slot(props.symbol) { SymbolIcon(it) }
    val detail = slot(props.detail) { Text(it) }
    if (props.opens) {
        ListItem(
            onClick = { renderer.perform(row) },
            modifier = modifier,
            leadingContent = symbol,
            supportingContent = detail,
            colors = seeThrough(),
        ) { Text(props.title) }
    } else {
        ListItem(modifier, leadingContent = symbol, supportingContent = detail, colors = seeThrough()) {
            Text(props.title)
        }
    }
}

/** A picture as wide as the page, in its own proportions. One of the app's own is a drawable. */
@SuppressLint("DiscouragedApi") // The name comes from Rust, so there is no `R.drawable` to write.
@Composable
private fun ImageItem(image: Node, modifier: Modifier) {
    val (resources, owner) = LocalResources.current to LocalContext.current.packageName
    val model: Any? = when (val source = image.props.source) {
        is Source.Asset -> remember(resources, source) { resources.getIdentifier(source.name, "drawable", owner) }
        is Source.Url -> source.address
        null -> null
    }
    AsyncImage(
        model = model,
        contentDescription = image.props.title,
        modifier = modifier.fillMaxWidth().inset().clip(MaterialTheme.shapes.medium),
        contentScale = ContentScale.FillWidth,
    )
}

/** Reports each change of typed text, and once more when the input method has finished composing it. */
@Composable
internal fun Track(typing: Typing) {
    LaunchedEffect(typing) {
        snapshotFlow { typing.state.text.toString() to typing.state.composition }.collect { typing.settle() }
    }
}

@Composable
private fun FieldItem(field: Node, modifier: Modifier) {
    val typing = field.typing ?: return
    val purpose = field.props.purpose
    val focus = LocalFocusManager.current
    Track(typing)
    val place = modifier.fillMaxWidth().inset().then(purpose.autofill?.let { Modifier.contentType(it) } ?: Modifier)
    if (purpose == Purpose.Password) {
        OutlinedSecureTextField(
            state = typing.state,
            modifier = place,
            label = { Text(field.props.title) },
            keyboardOptions = purpose.keyboard,
            onKeyboardAction = { focus.clearFocus() },
        )
    } else {
        OutlinedTextField(
            state = typing.state,
            modifier = place,
            label = { Text(field.props.title) },
            leadingIcon = slot(Symbol.Search.takeIf { purpose == Purpose.Search }) { SymbolIcon(it) },
            keyboardOptions = purpose.keyboard,
            onKeyboardAction = { focus.clearFocus() },
            lineLimits = TextFieldLineLimits.SingleLine,
        )
    }
}

@Composable
private fun EditorItem(editor: Node, modifier: Modifier) {
    val typing = editor.typing ?: return
    Track(typing)
    OutlinedTextField(
        state = typing.state,
        modifier = modifier.fillMaxWidth().inset(),
        label = { Text(editor.props.title) },
        keyboardOptions = KeyboardOptions(KeyboardCapitalization.Sentences),
        lineLimits = TextFieldLineLimits.MultiLine(),
    )
}

private val Purpose.autofill: ContentType?
    get() = when (this) {
        Purpose.Email -> ContentType.EmailAddress
        Purpose.Password -> ContentType.Password
        Purpose.OneTimeCode -> ContentType.SmsOtpCode
        Purpose.Plain, Purpose.Number, Purpose.Search -> null
    }

private val Purpose.keyboard: KeyboardOptions
    get() = when (this) {
        Purpose.Plain -> KeyboardOptions(KeyboardCapitalization.Sentences, imeAction = ImeAction.Done)
        Purpose.Email -> exact(KeyboardType.Email)
        Purpose.Password -> exact(KeyboardType.Password)
        Purpose.OneTimeCode -> exact(KeyboardType.Number)
        Purpose.Number -> exact(KeyboardType.Decimal)
        Purpose.Search -> KeyboardOptions(imeAction = ImeAction.Search)
    }

/** A keyboard for what is not prose, and must not be corrected. */
private fun exact(type: KeyboardType) =
    KeyboardOptions(autoCorrectEnabled = false, keyboardType = type, imeAction = ImeAction.Done)

@Composable
private fun ToggleItem(toggle: Node, renderer: Renderer, modifier: Modifier) {
    val props = toggle.props
    ListItem(
        modifier.toggleable(props.on == true, role = Semantics.Switch) { on ->
            renderer.change(toggle, Event.Toggled(toggle.id, on)) { it.copy(on = on) }
        },
        trailingContent = { Switch(props.on == true, onCheckedChange = null) },
        colors = seeThrough(),
    ) { Text(props.title) }
}

@Composable
private fun ChoiceItem(choice: Node, renderer: Renderer, modifier: Modifier) {
    val props = choice.props
    var isOpen by remember { mutableStateOf(false) }
    ExposedDropdownMenuBox(isOpen, onExpandedChange = { isOpen = it }, modifier.fillMaxWidth().inset()) {
        OutlinedTextField(
            value = props.selected?.let(props.options::get).orEmpty(),
            onValueChange = {},
            modifier = Modifier.fillMaxWidth().menuAnchor(ExposedDropdownMenuAnchorType.PrimaryNotEditable),
            readOnly = true,
            label = { Text(props.title) },
            trailingIcon = { ExposedDropdownMenuDefaults.TrailingIcon(isOpen) },
            singleLine = true,
        )
        ExposedDropdownMenu(isOpen, onDismissRequest = { isOpen = false }) {
            props.options.forEachIndexed { index, name ->
                DropdownMenuItem(
                    text = { Text(name) },
                    onClick = {
                        isOpen = false
                        if (index != props.selected) {
                            renderer.change(choice, Event.Selected(choice.id, index)) { it.copy(selected = index) }
                        }
                    },
                    trailingIcon = slot(Symbol.Done.takeIf { index == props.selected }) { SymbolIcon(it) },
                    contentPadding = ExposedDropdownMenuDefaults.ItemContentPadding,
                )
            }
        }
    }
}

/** What a picker holds, [said] in words, and the [dialog] that changes it. The core hears of it when the user confirms. */
@Composable
private fun PickerItem(
    title: String,
    said: String,
    modifier: Modifier,
    dialog: @Composable (onDismiss: () -> Unit) -> Unit,
) {
    var isPicking by rememberSaveable { mutableStateOf(false) }
    ListItem(
        onClick = { isPicking = true },
        modifier = modifier,
        supportingContent = { Text(said) },
        colors = seeThrough(),
    ) { Text(title) }
    if (isPicking) dialog { isPicking = false }
}

@Composable
private fun DateItem(picker: Node, renderer: Renderer, modifier: Modifier) {
    val props = picker.props
    val moment = props.moment ?: return
    PickerItem(props.title, moment.inWords(), modifier) { onDismiss ->
        val onPick = { picked: Moment ->
            onDismiss()
            if (picked != moment) {
                renderer.change(picker, Event.Picked(picker.id, picked)) { it.copy(moment = picked) }
            }
        }
        when (moment) {
            is Moment.Day -> DayDialog(moment.date, onDismiss) { onPick(Moment.Day(it)) }
            is Moment.Hour -> HourDialog(props.title, moment.time, onDismiss) { onPick(Moment.Hour(it)) }
        }
    }
}

@Composable
private fun DateRangeItem(picker: Node, renderer: Renderer, modifier: Modifier) {
    val props = picker.props
    val period = props.period ?: return
    PickerItem(props.title, period.inWords(), modifier) { onDismiss ->
        PeriodDialog(period, onDismiss) { picked ->
            onDismiss()
            if (picked != period) {
                renderer.change(picker, Event.PeriodPicked(picker.id, picked.from, picked.to)) {
                    it.copy(period = picked)
                }
            }
        }
    }
}

/** The years Material offers, and those of [dates] when they are outside. */
private fun yearRange(vararg dates: LocalDate): IntRange {
    val usual = DatePickerDefaults.YearRange
    return minOf(usual.first, dates.minOf { it.year })..maxOf(usual.last, dates.maxOf { it.year })
}

/** The dialog both day pickers share. */
@Composable
private fun DateDialog(
    onDismiss: () -> Unit,
    onConfirm: () -> Unit,
    content: @Composable ColumnScope.() -> Unit,
) {
    DatePickerDialog(
        onDismissRequest = onDismiss,
        confirmButton = { SystemButton(android.R.string.ok, onConfirm) },
        dismissButton = { SystemButton(android.R.string.cancel, onDismiss) },
    ) { content() }
}

@Composable
private fun DayDialog(date: LocalDate, onDismiss: () -> Unit, onPick: (LocalDate) -> Unit) {
    val state = rememberDatePickerState(initialSelectedDate = date, yearRange = yearRange(date))
    DateDialog(onDismiss, { onPick(state.getSelectedDate() ?: date) }) { DatePicker(state) }
}

/** Until the last day is chosen, the period is the first day alone. */
@Composable
private fun PeriodDialog(period: Period, onDismiss: () -> Unit, onPick: (Period) -> Unit) {
    val state = rememberDateRangePickerState(
        initialSelectedStartDate = period.from,
        initialSelectedEndDate = period.to,
        yearRange = yearRange(period.from, period.to),
    )
    val onConfirm = {
        val from = state.getSelectedStartDate() ?: period.from
        onPick(Period(from, state.getSelectedEndDate() ?: from))
    }
    DateDialog(onDismiss, onConfirm) { DateRangePicker(state, Modifier.weight(1f)) }
}

@Composable
private fun HourDialog(title: String, time: LocalTime, onDismiss: () -> Unit, onPick: (LocalTime) -> Unit) {
    val state = rememberTimePickerState(time.hour, time.minute)
    TimePickerDialog(
        onDismissRequest = onDismiss,
        confirmButton = { SystemButton(android.R.string.ok) { onPick(LocalTime.of(state.hour, state.minute)) } },
        title = { Text(title) },
        dismissButton = { SystemButton(android.R.string.cancel, onDismiss) },
    ) { TimePicker(state) }
}

/** As the user has asked the system to write it, 24 hours or 12 included. */
@Composable
private fun LocalDate.inWords(): String = format(DateTimeFormatter.ofLocalizedDate(FormatStyle.MEDIUM))

@Composable
private fun Period.inWords(): String {
    val first = from.inWords()
    val last = to.inWords()
    return "$first – $last"
}

@Composable
private fun Moment.inWords(): String = when (this) {
    is Moment.Day -> date.inWords()
    // The formatter wants an instant. This one is on a day when no clock changes, so every time exists.
    is Moment.Hour -> DateFormat.getTimeFormat(LocalContext.current)
        .format(GregorianCalendar(2001, 0, 1, time.hour, time.minute).time)
}

/** The one value or span the finger holds, until it lets go: then the core hears where it stopped. */
private class Held<T : Any> {
    var value: T? by mutableStateOf(null)

    fun letGo(commit: (T) -> Unit) {
        value?.let(commit)
        value = null
    }
}

/** The title and the slider under it. */
@Composable
private fun SliderFrame(title: String, modifier: Modifier, slider: @Composable () -> Unit) {
    Column(modifier.inset()) {
        // The slider itself says it to a screen reader.
        Text(title, Modifier.clearAndSetSemantics {})
        slider()
    }
}

@Composable
private fun SliderItem(slider: Node, renderer: Renderer, modifier: Modifier) {
    val props = slider.props
    val stops = remember(props.range, props.step) { props.stops() }
    val state = remember(props.range, stops) {
        SliderState(props.amount.toFloat(), stops, props.range.start.toFloat()..props.range.endInclusive.toFloat())
    }
    val held = remember { Held<Float>() }
    state.value = held.value ?: props.amount.toFloat()

    SliderFrame(props.title, modifier) {
        Slider(
            state = state,
            onValueChange = { held.value = it },
            modifier = Modifier.semantics { contentDescription = props.title },
            onValueChangeFinished = {
                held.letGo {
                    val amount = props.nearest(it.toDouble())
                    renderer.change(slider, Event.Slid(slider.id, amount)) { it.copy(amount = amount) }
                }
            },
        )
    }
}

@Composable
private fun RangeSliderItem(slider: Node, renderer: Renderer, modifier: Modifier) {
    val props = slider.props
    val span = props.span ?: return
    val stops = remember(props.range, props.step) { props.stops() }
    val state = remember(props.range, stops) {
        RangeSliderState(
            span.start.toFloat(),
            span.endInclusive.toFloat(),
            stops,
            props.range.start.toFloat()..props.range.endInclusive.toFloat(),
        )
    }
    val held = remember { Held<ClosedFloatingPointRange<Float>>() }
    val shown = held.value
    state.moveTo(shown?.start ?: span.start.toFloat(), shown?.endInclusive ?: span.endInclusive.toFloat())

    SliderFrame(props.title, modifier) {
        RangeSlider(
            state = state,
            onValueChange = { held.value = it },
            modifier = Modifier.semantics { contentDescription = props.title },
            onValueChangeFinished = {
                held.letGo {
                    val from = props.nearest(it.start.toDouble())
                    val to = props.nearest(it.endInclusive.toDouble())
                    renderer.change(slider, Event.Spanned(slider.id, from, to)) { it.copy(span = from..to) }
                }
            },
        )
    }
}

/** Moves both ends without letting the old span clamp either of them. */
private fun RangeSliderState.moveTo(start: Float, end: Float) {
    if (start > endValue) endValue = end
    startValue = start
    endValue = end
}

/** More steps than these are too close to tell apart on a phone. */
private const val MOST_STEPS = 100

/**
 * How many values to mark between the ends of a slider. Material can only mark steps that divide the
 * range evenly. The others are not marked, and [nearest] still holds the value to them.
 */
private fun Props.stops(): Int {
    val steps = (range.endInclusive - range.start) / (step ?: return 0)
    val whole = round(steps)
    return if (whole in 1.0..MOST_STEPS.toDouble() && abs(steps - whole) < 1e-6) whole.toInt() - 1 else 0
}

/** The allowed value closest to [amount], which was a [Float] on the slider and has lost some digits. */
private fun Props.nearest(amount: Double): Double {
    val exact = step?.let { range.start + round((amount - range.start) / it) * it } ?: amount
    return exact.coerceIn(range)
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun FiltersItem(filter: Node, renderer: Renderer, modifier: Modifier) {
    val props = filter.props
    Column(modifier.fillMaxWidth().inset(), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Text(props.title)
        FlowRow(
            horizontalArrangement = Arrangement.spacedBy(8.dp),
            verticalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            props.options.forEachIndexed { index, name ->
                FilterChip(
                    selected = index in props.chosen,
                    onClick = {
                        val chosen = if (index in props.chosen) {
                            props.chosen - index
                        } else {
                            (props.chosen + index).sorted()
                        }
                        renderer.change(filter, Event.Chosen(filter.id, chosen)) { it.copy(chosen = chosen) }
                    },
                    label = { Text(name) },
                )
            }
        }
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun TokensItem(item: Node, renderer: Renderer, modifier: Modifier) {
    val props = item.props
    val draft = rememberTextFieldState()
    fun commit() {
        val text = draft.text.toString().trim()
        if (text.isEmpty()) return
        val tokens = item.props.tokens + text
        renderer.change(item, Event.TokensEdited(item.id, tokens)) { it.copy(tokens = tokens) }
        draft.setTextAndPlaceCursorAtEnd("")
    }
    val remove = stringResource(R.string.ferrux_remove)
    Column(modifier.fillMaxWidth().inset(), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        if (props.tokens.isNotEmpty()) {
            FlowRow(
                horizontalArrangement = Arrangement.spacedBy(8.dp),
                verticalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                props.tokens.forEachIndexed { index, token ->
                    val take = {
                        val tokens = item.props.tokens.filterIndexed { at, _ -> at != index }
                        renderer.change(item, Event.TokensEdited(item.id, tokens)) { it.copy(tokens = tokens) }
                    }
                    InputChip(
                        selected = false,
                        onClick = take,
                        modifier = Modifier.semantics {
                            onClick(label = remove) {
                                take()
                                true
                            }
                        },
                        label = { Text(token) },
                        trailingIcon = {
                            Icon(
                                painterResource(R.drawable.ferrux_close),
                                null,
                                Modifier.size(InputChipDefaults.IconSize),
                            )
                        },
                    )
                }
            }
        }
        OutlinedTextField(
            state = draft,
            modifier = Modifier.fillMaxWidth().onFocusChanged { if (!it.isFocused) commit() },
            label = { Text(item.props.title) },
            keyboardOptions = KeyboardOptions(imeAction = ImeAction.Done),
            onKeyboardAction = { commit() },
            lineLimits = TextFieldLineLimits.SingleLine,
        )
    }
}

@Composable
private fun MenuItem(menu: Node, renderer: Renderer, modifier: Modifier) {
    val props = menu.props
    var isOpen by remember { mutableStateOf(false) }
    ListItem(
        onClick = { isOpen = true },
        modifier = modifier,
        leadingContent = slot(props.symbol) { SymbolIcon(it) },
        trailingContent = {
            Box {
                SymbolIcon(Symbol.More)
                ActionMenu(menu, renderer, isOpen, onDismiss = { isOpen = false })
            }
        },
        colors = seeThrough(),
    ) { Text(props.title) }
}

/** `Empty` and `Failed`: what there is to know, and the way out. */
@Composable
private fun StandIn(state: Node, renderer: Renderer, modifier: Modifier) {
    val (colors, type) = MaterialTheme.colorScheme to MaterialTheme.typography
    Column(
        modifier.fillMaxWidth().padding(32.dp),
        Arrangement.spacedBy(16.dp, Alignment.CenterVertically),
        Alignment.CenterHorizontally,
    ) {
        Text(state.props.title, textAlign = TextAlign.Center, style = type.titleLarge)
        state.props.detail?.let {
            Text(it, color = colors.onSurfaceVariant, textAlign = TextAlign.Center, style = type.bodyMedium)
        }
        state.child(Kind.Action)?.let { ActionButton(it, renderer) }
    }
}
