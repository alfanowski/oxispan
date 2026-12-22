package dev.ferrux

import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.material3.carousel.HorizontalMultiBrowseCarousel
import androidx.compose.material3.carousel.rememberCarouselState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.key
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp

/** `Carousel`: the same cells as a grid, along one line. A multi-browse carousel keeps the next cells in sight. */
@Composable
internal fun CarouselGroup(group: Node, renderer: Renderer, modifier: Modifier = Modifier) {
    val cells = group.children
    if (cells.isEmpty()) return
    val state = rememberCarouselState(itemCount = { cells.size })
    BoxWithConstraints(modifier) {
        HorizontalMultiBrowseCarousel(
            state = state,
            preferredItemWidth = maxWidth * 0.62f,
            modifier = Modifier.fillMaxWidth(),
            itemSpacing = 8.dp,
            contentPadding = PaddingValues(horizontal = 16.dp),
        ) { index ->
            val node = cells.getOrNull(index) ?: return@HorizontalMultiBrowseCarousel
            // The item's key is its node, so cells keep their state when cells are added, moved or removed.
            key(node.id) {
                if (node.kind == Kind.Row) {
                    GridCell(node, renderer, Modifier.fillMaxWidth())
                } else {
                    Item(node, renderer, Modifier.fillMaxWidth())
                }
            }
        }
    }
}
