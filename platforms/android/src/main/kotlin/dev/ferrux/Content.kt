package dev.ferrux

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.GridItemSpan
import androidx.compose.foundation.lazy.grid.LazyGridScope
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items as gridItems
import androidx.compose.foundation.lazy.grid.rememberLazyGridState
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.pulltorefresh.PullToRefreshBox
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp

private val ContentKinds = setOf(Kind.Section, Kind.List, Kind.Grid, Kind.Carousel)
private val FillingKinds = setOf(Kind.Web, Kind.Video, Kind.Map, Kind.Drawing)
private val PageViewKinds = setOf(Kind.Web, Kind.Video, Kind.Map)

/** Whether it takes the place of a collection's rows. */
internal val Node.isStandIn: Boolean
    get() = kind == Kind.Loading || kind == Kind.Empty || kind == Kind.Failed

/** The room a grid cell or a carousel card needs at the current text size. */
@Composable
internal fun cellWidth(): Dp = 160.dp * LocalDensity.current.fontScale

/** The view word filling this page, as Android presents it, or null when the page has none. */
private fun Node.pageFiller(): Node? = children.firstOrNull { it.kind in FillingKinds }?.presented

/** A view word in a section: as wide as the page, with one sensible height from the renderer. */
@Composable
internal fun ViewItem(node: Node, renderer: Renderer, modifier: Modifier) {
    val ratio = when (node.kind) {
        Kind.Web, Kind.Map -> 4f / 3f
        Kind.Video -> 16f / 9f
        else -> error("a ${node.kind} is not a view")
    }
    Box(modifier.fillMaxWidth().inset().clip(MaterialTheme.shapes.medium).aspectRatio(ratio)) {
        ViewContentHost(node, renderer, Modifier.fillMaxSize())
    }
}

/** What a page holds: one filling view, or its sections and collections, pulled together to ask them all again. */
@Composable
internal fun Content(
    page: Node,
    renderer: Renderer,
    modifier: Modifier = Modifier,
    padding: PaddingValues = PaddingValues(),
) {
    val reveal = remember { RowReveal() }
    CompositionLocalProvider(LocalRowReveal provides reveal) {
        PageBody(page, renderer, modifier, padding, reveal)
    }
}

/** What a page holds, inside the one reveal shared by every row on it. */
@Composable
private fun PageBody(
    page: Node,
    renderer: Renderer,
    modifier: Modifier,
    padding: PaddingValues,
    reveal: RowReveal,
) {
    val filler = page.pageFiller()
    if (filler != null) {
        if (filler.kind in PageViewKinds) {
            ViewContentHost(filler, renderer, modifier.fillMaxSize(), padding)
        } else {
            // The word's Elsewhere child stands in its place, as a lone page item.
            Box(modifier.fillMaxSize().padding(padding)) { Item(filler, renderer, Modifier.fillMaxWidth()) }
        }
        return
    }
    if (page.children.any { it.kind in FillingKinds }) return
    val groups = page.children.filter { it.kind in ContentKinds }
    val refreshable = groups.filter { it.kind != Kind.Section && it.props.refreshing != null }
    if (refreshable.isEmpty()) {
        PageContent(groups, renderer, modifier, padding, reveal)
        return
    }
    PullToRefreshBox(
        isRefreshing = refreshable.any { it.props.refreshing == true },
        onRefresh = { for (target in refreshable) renderer.send(Event.Refreshed(target.id)) },
        modifier = modifier,
    ) {
        PageContent(groups, renderer, Modifier.fillMaxSize(), padding, reveal)
    }
}

/** One lazy grid for every page, unless a stand-in alone in a collection takes the whole page. */
@Composable
private fun PageContent(
    groups: List<Node>,
    renderer: Renderer,
    modifier: Modifier,
    padding: PaddingValues,
    reveal: RowReveal,
) {
    val only = groups.singleOrNull()
    val alone = only?.takeIf { it.children.size == 1 }?.children?.single()?.takeIf { it.isStandIn }
    if (only != null && alone != null) {
        AloneStandIn(only, alone, renderer, modifier, padding)
        return
    }
    val grid = rememberLazyGridState()
    LaunchedEffect(grid, reveal) {
        snapshotFlow { grid.isScrollInProgress }.collect { scrolling -> if (scrolling) reveal.close() }
    }
    LazyVerticalGrid(
        columns = GridCells.Adaptive(cellWidth()),
        modifier = modifier,
        state = grid,
        contentPadding = padding,
    ) {
        for (group in groups) group(group, renderer)
    }
}

/** A stand-in that is alone on the page fills it, in a scrollable line so a pull still refreshes. */
@Composable
private fun AloneStandIn(
    group: Node,
    standIn: Node,
    renderer: Renderer,
    modifier: Modifier,
    padding: PaddingValues,
) {
    LazyColumn(modifier, contentPadding = padding) {
        val title = group.props.title
        if (title.isNotEmpty()) {
            item(key = "title ${group.id}", contentType = "title") { GroupTitle(title, Modifier.animateItem()) }
        }
        item(key = standIn.id, contentType = standIn.kind) {
            Item(standIn, renderer, Modifier.fillParentMaxSize())
        }
        group.props.detail?.let { detail ->
            item(key = "detail ${group.id}", contentType = "detail") { GroupDetail(detail, Modifier.animateItem()) }
        }
    }
}

/** A group between its title and its detail: a grid's cells take columns, everything else the line. */
private fun LazyGridScope.group(group: Node, renderer: Renderer) {
    val title = group.props.title
    if (title.isNotEmpty()) {
        item(key = "title ${group.id}", contentType = "title", span = { GridItemSpan(maxLineSpan) }) {
            GroupTitle(title, Modifier.animateItem())
        }
    }
    if (group.kind == Kind.Carousel) {
        item(key = "carousel ${group.id}", contentType = "carousel", span = { GridItemSpan(maxLineSpan) }) {
            CarouselGroup(group, renderer, Modifier.fillMaxWidth().animateItem())
        }
    } else {
        gridItems(
            group.children,
            key = Node::id,
            span = { node ->
                if (group.kind == Kind.Grid && node.kind == Kind.Row) GridItemSpan(1) else GridItemSpan(maxLineSpan)
            },
            contentType = Node::kind,
        ) { node ->
            val place = Modifier.animateItem()
            if (group.kind == Kind.Grid && node.kind == Kind.Row) {
                GridCell(node, renderer, place)
            } else {
                Item(node, renderer, place)
            }
        }
    }
    group.props.detail?.let { detail ->
        item(key = "detail ${group.id}", contentType = "detail", span = { GridItemSpan(maxLineSpan) }) {
            GroupDetail(detail, Modifier.animateItem())
        }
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
