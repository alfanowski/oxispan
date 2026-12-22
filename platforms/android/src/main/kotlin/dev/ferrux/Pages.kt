package dev.ferrux

import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.pager.HorizontalPager
import androidx.compose.foundation.pager.rememberPagerState
import androidx.compose.material3.BadgedBox
import androidx.compose.material3.PrimaryScrollableTabRow
import androidx.compose.material3.Tab
import androidx.compose.material3.TabRowDefaults
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Modifier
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
    val current = pager.currentPage.coerceIn(0, items.lastIndex)
    PageScaffold(
        page = items[current],
        renderer = renderer,
        onBack = null,
        tabs = {
            PageTabs(items, current) { index ->
                scope.launch { pager.animateScrollToPage(index) }
            }
        },
    ) { padding ->
        HorizontalPager(
            state = pager,
            modifier = Modifier.fillMaxSize(),
            key = { index -> items[index].id },
        ) { index -> Content(items[index], renderer, padding = padding) }
    }
}

/** Tabs fill the row while they fit, and scroll when they do not, at the width and text size there is. */
@Composable
private fun PageTabs(pages: List<Node>, selected: Int, onSelect: (Int) -> Unit) {
    BoxWithConstraints(Modifier.fillMaxWidth()) {
        val minTabWidth = maxOf(TabRowDefaults.ScrollableTabRowMinTabWidth, maxWidth / pages.size)
        PrimaryScrollableTabRow(
            selectedTabIndex = selected,
            modifier = Modifier.fillMaxWidth(),
            edgePadding = 0.dp,
            minTabWidth = minTabWidth,
        ) {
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
    }
}
