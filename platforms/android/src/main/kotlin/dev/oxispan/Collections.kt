package dev.oxispan

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.carousel.HorizontalUncontainedCarousel
import androidx.compose.material3.carousel.rememberCarouselState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.key
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp

/** `Carousel`: the same cells as a grid, along one line, each card as wide as a grid cell. */
@Composable
internal fun CarouselGroup(group: Node, renderer: Renderer, modifier: Modifier) {
    val cells = group.children
    if (cells.isEmpty()) return
    if (cells.any { it.isStandIn }) {
        Column(modifier) {
            for (node in cells) Item(node, renderer, Modifier.fillMaxWidth())
        }
        return
    }
    val state = rememberCarouselState(itemCount = { cells.size })
    HorizontalUncontainedCarousel(
        state = state,
        itemWidth = cellWidth(),
        modifier = modifier,
        itemSpacing = 8.dp,
        contentPadding = PaddingValues(horizontal = 16.dp),
    ) { index ->
        val node = cells.getOrNull(index) ?: return@HorizontalUncontainedCarousel
        // Material's carousel is indexed: key resets this cell when another node takes the index,
        // but a node that moves gets a new cell rather than carrying its state.
        key(node.id) {
            val place = Modifier.fillMaxWidth().maskClip(MaterialTheme.shapes.medium)
            if (node.kind == Kind.Row) GridCell(node, renderer, place) else Item(node, renderer, place)
        }
    }
}
