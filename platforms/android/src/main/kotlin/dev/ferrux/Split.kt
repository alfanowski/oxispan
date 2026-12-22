package dev.ferrux

import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.material3.adaptive.ExperimentalMaterial3AdaptiveApi
import androidx.compose.material3.adaptive.currentWindowAdaptiveInfoV2
import androidx.compose.material3.adaptive.layout.AnimatedPane
import androidx.compose.material3.adaptive.layout.ListDetailPaneScaffold
import androidx.compose.material3.adaptive.layout.PaneAdaptedValue
import androidx.compose.material3.adaptive.layout.ThreePaneScaffoldValue
import androidx.compose.material3.adaptive.layout.calculatePaneScaffoldDirective
import androidx.compose.runtime.Composable
import androidx.compose.runtime.key
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier

/** `Split`: the first page, and what it opens beside it. Collapsed, it is a `Stack`. */
@OptIn(ExperimentalMaterial3AdaptiveApi::class)
@Composable
internal fun Split(split: Node, renderer: Renderer) {
    val children = split.children
    val first = children.firstOrNull { it.kind == Kind.Page } ?: return
    val second = children.drop(1).firstOrNull()
    val open = second?.takeIf { it.kind == Kind.Page && !it.left }
    val beside = if (second?.kind == Kind.Page) open else second
    val directive = calculatePaneScaffoldDirective(currentWindowAdaptiveInfoV2())
    if (directive.maxHorizontalPartitions <= 1) {
        PageStack(listOfNotNull(first, open), renderer)
        return
    }
    val both = remember {
        ThreePaneScaffoldValue(PaneAdaptedValue.Expanded, PaneAdaptedValue.Expanded, PaneAdaptedValue.Hidden)
    }
    ListDetailPaneScaffold(
        directive = directive,
        value = both,
        listPane = { AnimatedPane { Page(first, renderer, onBack = null) } },
        detailPane = {
            AnimatedPane {
                val node = open ?: beside
                if (node != null) {
                    key(node.id) {
                        if (open != null) {
                            Page(open, renderer, onBack = null)
                        } else {
                            Item(node, renderer, Modifier.fillMaxSize())
                        }
                    }
                }
            }
        },
    )
}
