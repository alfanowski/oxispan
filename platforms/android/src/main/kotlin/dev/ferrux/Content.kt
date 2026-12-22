package dev.ferrux

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.GridItemSpan
import androidx.compose.foundation.lazy.grid.LazyGridScope
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items as gridItems
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.pulltorefresh.PullToRefreshBox
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp

private val ContentKinds = setOf(Kind.Section, Kind.List, Kind.Grid, Kind.Carousel)

/** Whether it takes the place of a collection's rows. */
internal val Node.isStandIn: Boolean
    get() = kind == Kind.Loading || kind == Kind.Empty || kind == Kind.Failed

/** What a page holds: its sections and collections, pulled together to ask them all again. */
@Composable
internal fun Content(
    page: Node,
    renderer: Renderer,
    modifier: Modifier = Modifier,
    padding: PaddingValues = PaddingValues(),
) {
    val groups = page.children.filter { it.kind in ContentKinds }
    val refreshable = groups.filter { it.kind != Kind.Section && it.props.refreshing != null }
    if (refreshable.isEmpty()) {
        PageScroll(groups, renderer, modifier, padding)
        return
    }
    PullToRefreshBox(
        isRefreshing = refreshable.any { it.props.refreshing == true },
        onRefresh = { for (target in refreshable) renderer.send(Event.Refreshed(target.id)) },
        modifier = modifier,
    ) {
        PageScroll(groups, renderer, Modifier.fillMaxSize(), padding)
    }
}

/** One lazy scroller for the page: a grid when it has one, a column otherwise, and never one inside the other. */
@Composable
private fun PageScroll(groups: List<Node>, renderer: Renderer, modifier: Modifier, padding: PaddingValues) {
    if (groups.any { it.kind == Kind.Grid }) {
        val minCell = 160.dp * LocalDensity.current.fontScale
        LazyVerticalGrid(
            columns = GridCells.Adaptive(minCell),
            modifier = modifier,
            contentPadding = padding,
            verticalArrangement = Arrangement.spacedBy(8.dp),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            for (group in groups) {
                if (group.kind == Kind.Grid) gridGroup(group, renderer) else spannedGroup(group, renderer)
            }
        }
    } else {
        LazyColumn(modifier, contentPadding = padding) {
            val isAlone = groups.size == 1
            for (group in groups) grouped(group, isAlone, renderer)
        }
    }
}

/** `Section` and `List`, each item under its own key, between its title and its detail. */
private fun LazyListScope.grouped(group: Node, isAlone: Boolean, renderer: Renderer) {
    val (title, detail) = group.props.title to group.props.detail
    if (title.isNotEmpty()) {
        item(key = "title ${group.id}", contentType = "title") { GroupTitle(title, Modifier.animateItem()) }
    }
    if (group.kind == Kind.Carousel) {
        item(key = "carousel ${group.id}", contentType = "carousel") {
            CarouselGroup(group, renderer, Modifier.fillMaxWidth().animateItem())
        }
    } else {
        items(group.children, key = Node::id, contentType = Node::kind) { node ->
            // What stands in for the only collection of a page has the page to itself.
            val place = if (isAlone && node.isStandIn) Modifier.fillParentMaxSize() else Modifier.animateItem()
            Item(node, renderer, place)
        }
    }
    if (detail != null) {
        item(key = "detail ${group.id}", contentType = "detail") { GroupDetail(detail, Modifier.animateItem()) }
    }
}

/** A `Grid` inside the page's grid: rows are its cells, stand-ins take the whole line. */
private fun LazyGridScope.gridGroup(group: Node, renderer: Renderer) {
    val title = group.props.title
    if (title.isNotEmpty()) {
        item(key = "title ${group.id}", contentType = "title", span = { GridItemSpan(maxLineSpan) }) {
            GroupTitle(title, Modifier.animateItem())
        }
    }
    gridItems(
        group.children,
        key = Node::id,
        span = { node -> if (node.kind == Kind.Row) GridItemSpan(1) else GridItemSpan(maxLineSpan) },
        contentType = Node::kind,
    ) { node ->
        val place = Modifier.animateItem()
        if (node.kind == Kind.Row) GridCell(node, renderer, place) else Item(node, renderer, place)
    }
    group.props.detail?.let { detail ->
        item(key = "detail ${group.id}", contentType = "detail", span = { GridItemSpan(maxLineSpan) }) {
            GroupDetail(detail, Modifier.animateItem())
        }
    }
}

/** What stands beside a grid in the page's one lazy scroller: a full line each. */
private fun LazyGridScope.spannedGroup(group: Node, renderer: Renderer) {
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
            span = { _ -> GridItemSpan(maxLineSpan) },
            contentType = Node::kind,
        ) { node -> Item(node, renderer, Modifier.animateItem()) }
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
