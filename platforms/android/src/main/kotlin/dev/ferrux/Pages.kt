package dev.ferrux

import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.pager.HorizontalPager
import androidx.compose.foundation.pager.rememberPagerState
import androidx.compose.material3.BadgedBox
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.PrimaryScrollableTabRow
import androidx.compose.material3.PrimaryTabRow
import androidx.compose.material3.Tab
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.launch

/** `Pages`: sibling pages under a tab row, swiped sideways. Only a settled swipe is reported. */
@Composable
internal fun Pages(pages: Node, renderer: Renderer) {
    val items = pages.children.filter { it.kind == Kind.Page }
    if (items.isEmpty()) return
    val selected = (pages.props.selected ?: 0).coerceIn(0, items.lastIndex)
    val pager = rememberPagerState(initialPage = selected) { items.size }
    // The core moves the page: it animates, and the settled page is already the one the core named.
    LaunchedEffect(items.size, selected) {
        if (pager.currentPage != selected || pager.currentPageOffsetFraction != 0f) {
            pager.animateScrollToPage(selected)
        }
    }
    LaunchedEffect(pager) {
        snapshotFlow { pager.settledPage }.collect { index ->
            val core = (pages.props.selected ?: 0).coerceIn(0, (pager.pageCount - 1).coerceAtLeast(0))
            if (index in 0 until pager.pageCount && index != core) {
                renderer.change(pages, Event.Selected(pages.id, index)) { it.copy(selected = index) }
            }
        }
    }
    val scope = rememberCoroutineScope()
    Column(Modifier.fillMaxSize()) {
        PageTabs(items, pager.currentPage.coerceIn(0, items.lastIndex)) { index ->
            scope.launch { pager.animateScrollToPage(index) }
        }
        HorizontalPager(
            state = pager,
            modifier = Modifier.weight(1f),
            key = { index -> items[index].id },
        ) { index -> Page(items[index], renderer, onBack = null) }
    }
}

/** Fixed tabs while they fit; a scrollable row when they do not, at the width and text size there is. */
@Composable
private fun PageTabs(pages: List<Node>, selected: Int, onSelect: (Int) -> Unit) {
    val measure = rememberTextMeasurer()
    val density = LocalDensity.current
    val style = MaterialTheme.typography.titleSmall
    BoxWithConstraints(Modifier.fillMaxWidth()) {
        val needed = pages.fold(0.dp) { total, page ->
            val title = with(density) {
                measure.measure(
                    page.props.title,
                    style = style,
                    softWrap = false,
                    maxLines = 1,
                    density = density,
                ).size.width.toDp()
            }
            val badge = if (page.props.badge > 0) 24.dp else 0.dp
            total + maxOf(title + 32.dp, 90.dp) + badge
        }
        val tabs: @Composable () -> Unit = {
            pages.forEachIndexed { index, page ->
                Tab(
                    selected = index == selected,
                    onClick = { if (index != selected) onSelect(index) },
                ) {
                    if (page.props.badge > 0) {
                        BadgedBox(badge = { CountBadge(page.props.badge) }) { Text(page.props.title) }
                    } else {
                        Text(page.props.title)
                    }
                }
            }
        }
        if (needed > maxWidth) {
            PrimaryScrollableTabRow(selected, tabs = tabs)
        } else {
            PrimaryTabRow(selected, tabs = tabs)
        }
    }
}
