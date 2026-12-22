package dev.ferrux

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.ime
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.plus
import androidx.compose.foundation.layout.union
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.text.input.TextFieldLineLimits
import androidx.compose.foundation.text.input.setTextAndPlaceCursorAtEnd
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.Scaffold
import androidx.compose.material3.ScaffoldDefaults
import androidx.compose.material3.SheetValue
import androidx.compose.material3.Text
import androidx.compose.material3.TopAppBar
import androidx.compose.material3.TopAppBarColors
import androidx.compose.material3.TopAppBarDefaults
import androidx.compose.material3.TopAppBarScrollBehavior
import androidx.compose.material3.rememberBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.input.nestedscroll.nestedScroll
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.unit.dp

/** What a floating button covers at the end of a page: its own 56 dp, and 16 on each side. */
private val FloatingButtonSpace = PaddingValues(bottom = 88.dp)

/** `Page`, on the whole screen. Its primary action floats, the others are in the bar. */
@Composable
internal fun Page(page: Node, renderer: Renderer, onBack: (() -> Unit)?) {
    val (primary, others) = page.offers()
    val search = page.child(Kind.Search)
    val scrolling = TopAppBarDefaults.pinnedScrollBehavior()
    Scaffold(
        modifier = Modifier.nestedScroll(scrolling.nestedScrollConnection),
        topBar = {
            PageBar(
                page = page,
                search = search,
                onBack = onBack,
                actions = { BarActions(others, renderer) },
                scrollBehavior = scrolling,
            )
        },
        floatingActionButton = { primary?.let { FloatingAction(it, renderer) } },
        contentWindowInsets = ScaffoldDefaults.contentWindowInsets.union(WindowInsets.ime),
    ) { insets ->
        Content(page, renderer, padding = if (primary == null) insets else insets + FloatingButtonSpace)
    }
    Sheets(page, renderer)
}

/** `Page`, inside a sheet: as tall as what it holds, with its primary action beside the title. */
@Composable
private fun SheetPage(page: Node, renderer: Renderer) {
    val (primary, others) = page.offers()
    val search = page.child(Kind.Search)
    Column(Modifier.imePadding()) {
        PageBar(
            page = page,
            search = search,
            onBack = null,
            actions = {
                BarActions(others, renderer)
                primary?.let { ActionButton(it, renderer, Modifier.padding(horizontal = 8.dp)) }
            },
            windowInsets = WindowInsets(0, 0, 0, 0),
            colors = TopAppBarDefaults.topAppBarColors(containerColor = Color.Transparent),
        )
        Content(page, renderer, Modifier.weight(1f, fill = false))
    }
    Sheets(page, renderer)
}

@Composable
private fun BackIcon(onClick: () -> Unit) {
    IconButton(onClick) {
        Icon(painterResource(R.drawable.ferrux_back), stringResource(R.string.ferrux_back))
    }
}

/** The bar a page and a sheet share: its title, its actions, and the search field in place of the title when open. */
@Composable
private fun PageBar(
    page: Node,
    search: Node?,
    onBack: (() -> Unit)?,
    actions: @Composable RowScope.() -> Unit,
    windowInsets: WindowInsets = TopAppBarDefaults.windowInsets,
    colors: TopAppBarColors = TopAppBarDefaults.topAppBarColors(),
    scrollBehavior: TopAppBarScrollBehavior? = null,
) {
    val typing = search?.typing
    var open by remember(search) { mutableStateOf(typing?.state?.text?.isNotEmpty() == true) }
    val close = {
        if (typing != null) {
            typing.state.setTextAndPlaceCursorAtEnd("")
            typing.settle()
        }
        open = false
    }
    BackHandler(enabled = open) { close() }
    TopAppBar(
        title = {
            if (open && typing != null) SearchField(typing) else Text(page.props.title)
        },
        navigationIcon = {
            if (open) BackIcon { close() } else if (onBack != null) BackIcon(onBack)
        },
        actions = {
            if (search != null && !open) {
                IconButton(onClick = { open = true }) {
                    Icon(painterResource(R.drawable.ferrux_search), stringResource(android.R.string.search_go))
                }
            }
            actions()
        },
        windowInsets = windowInsets,
        colors = colors,
        scrollBehavior = scrollBehavior,
    )
}

/** `Search`, open: a single-line field of the same [Typing] as a field, in the title, focused until closed. */
@Composable
private fun SearchField(typing: Typing) {
    val focus = remember { FocusRequester() }
    val keyboard = LocalFocusManager.current
    Track(typing)
    BasicTextField(
        state = typing.state,
        modifier = Modifier.fillMaxWidth().focusRequester(focus),
        // A basic field takes nothing from the bar: left alone, it is black on black in the dark.
        textStyle = MaterialTheme.typography.titleLarge.copy(color = LocalContentColor.current),
        keyboardOptions = KeyboardOptions(imeAction = ImeAction.Search),
        onKeyboardAction = { keyboard.clearFocus() },
        lineLimits = TextFieldLineLimits.SingleLine,
        cursorBrush = SolidColor(MaterialTheme.colorScheme.primary),
    )
    LaunchedEffect(Unit) { focus.requestFocus() }
}

/** The action a page is for, if it has one, and the other things it offers to do. */
private fun Node.offers(): Pair<Node?, List<Node>> {
    val offers = children.filter { it.kind == Kind.Action || it.kind == Kind.Menu }
    val primary = offers.firstOrNull { it.props.role == Role.Primary && it.props.on == null }
    return primary to offers.filter { it !== primary }
}

@Composable
private fun Content(
    page: Node,
    renderer: Renderer,
    modifier: Modifier = Modifier,
    padding: PaddingValues = PaddingValues(),
) {
    LazyColumn(modifier, contentPadding = padding) {
        val groups = page.children.filter { it.kind == Kind.Section || it.kind == Kind.List }
        for (group in groups) grouped(group, isAlone = groups.size == 1, renderer)
    }
}

/** `Section` and `List`: the items of [group], each under its own key, between its title and its detail. */
private fun LazyListScope.grouped(group: Node, isAlone: Boolean, renderer: Renderer) {
    val (title, detail) = group.props.title to group.props.detail
    if (title.isNotEmpty()) {
        item(key = "title ${group.id}", contentType = "title") { GroupTitle(title, Modifier.animateItem()) }
    }
    items(group.children, key = Node::id, contentType = Node::kind) { node ->
        // What stands in for the only list of a page has the page to itself.
        val place = if (isAlone && node.isStandIn) Modifier.fillParentMaxSize() else Modifier.animateItem()
        Item(node, renderer, place)
    }
    if (detail != null) {
        item(key = "detail ${group.id}", contentType = "detail") { GroupDetail(detail, Modifier.animateItem()) }
    }
}

@Composable
private fun GroupTitle(title: String, modifier: Modifier) = Text(
    title,
    modifier.padding(start = 16.dp, top = 24.dp, end = 16.dp, bottom = 8.dp).semantics { heading() },
    color = MaterialTheme.colorScheme.primary,
    style = MaterialTheme.typography.titleSmall,
)

@Composable
private fun GroupDetail(detail: String, modifier: Modifier) = Text(
    detail,
    modifier.padding(horizontal = 16.dp, vertical = 8.dp),
    color = MaterialTheme.colorScheme.onSurfaceVariant,
    style = MaterialTheme.typography.bodySmall,
)

/** Whether it takes the place of a list's rows. */
private val Node.isStandIn: Boolean
    get() = kind == Kind.Loading || kind == Kind.Empty || kind == Kind.Failed

/** The sheet over [page], if any. When another takes its place, the first leaves before the second comes. */
@Composable
private fun Sheets(page: Node, renderer: Renderer) {
    val wanted = page.children.lastOrNull { it.kind == Kind.Sheet && !it.left }
    var shown by remember { mutableStateOf(wanted) }
    LaunchedEffect(wanted, shown) { if (shown == null) shown = wanted }
    shown?.let { sheet ->
        key(sheet) { Sheet(sheet, isLeaving = sheet !== wanted, renderer, onGone = { shown = null }) }
    }
}

/** `Sheet`: a modal bottom sheet. */
@Composable
private fun Sheet(sheet: Node, isLeaving: Boolean, renderer: Renderer, onGone: () -> Unit) {
    val state = rememberBottomSheetState(
        initialValue = SheetValue.Hidden,
        enabledValues = setOf(SheetValue.Hidden, SheetValue.Expanded),
    )
    if (isLeaving) {
        LaunchedEffect(state) {
            // A finger on the sheet cancels the animation, but the sheet has to go all the same.
            try {
                state.hide()
            } finally {
                onGone()
            }
        }
    }
    ModalBottomSheet(
        // Called when the user has dismissed it and it is out of sight.
        onDismissRequest = {
            if (!isLeaving && !sheet.left) {
                sheet.left = true
                renderer.send(Event.Left(sheet.id))
            }
        },
        sheetState = state,
    ) {
        sheet.child(Kind.Page)?.let { SheetPage(it, renderer) }
    }
}
