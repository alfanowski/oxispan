package dev.oxispan

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.adaptive.navigationsuite.NavigationSuiteScaffold
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.saveable.rememberSaveableStateHolder
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.navigation3.runtime.NavEntry
import androidx.navigation3.ui.NavDisplay

/** Everything the app shows, and the question it may be asking over it. */
@Composable
internal fun Screen(renderer: Renderer) {
    Surface(Modifier.fillMaxSize()) {
        // Nothing yet, until the first batch comes.
        renderer.start?.let { start ->
            when (start.kind) {
                Kind.Tabs -> Tabs(start, renderer)
                Kind.Stack -> Stack(start, renderer)
                Kind.Pages -> Pages(start, renderer)
                Kind.Split -> Split(start, renderer)
                Kind.Page -> Page(start, renderer, onBack = null)
                else -> error("an app starts on tabs, a stack, pages or a split")
            }
        }
    }
    Question(renderer)
}

/** `Tabs`: a bar, a rail or a drawer, as the window allows. Each stack keeps its place while another is open. */
@Composable
private fun Tabs(tabs: Node, renderer: Renderer) {
    val stacks = tabs.children
    if (stacks.isEmpty()) return
    val open = (tabs.props.selected ?: 0L).coerceIn(0L, stacks.lastIndex.toLong()).toInt()
    val places = rememberSaveableStateHolder()
    fun select(index: Int) {
        if (index.toLong() == tabs.props.selected) return
        renderer.change(tabs, Event.Selected(tabs.id, index.toLong())) { it.copy(selected = index.toLong()) }
    }

    // As everywhere on Android, back goes to the first destination before it leaves the app. A page
    // that can go back is composed later, so it is asked first.
    BackHandler(enabled = open != 0) { select(0) }
    NavigationSuiteScaffold(
        navigationSuiteItems = {
            stacks.forEachIndexed { index, stack ->
                item(
                    selected = index == open,
                    onClick = { select(index) },
                    icon = { stack.props.symbol?.let { SymbolIcon(it) } },
                    label = { TabLabel(stack.props) },
                    badge = if (stack.props.badge > 0) {
                        { CountBadge(stack.props.badge) }
                    } else {
                        null
                    },
                )
            }
        },
    ) {
        val stack = stacks[open]
        places.SaveableStateProvider(stack.id) { Stack(stack, renderer) }
    }
}

/** The name of a destination. Beside a label Material silences the icon and the badge on it, so the label says the count. */
@Composable
private fun TabLabel(props: Props) {
    val spoken = "${props.title}, ${props.badge}"
    Text(props.title, if (props.badge > 0) Modifier.semantics { contentDescription = spoken } else Modifier)
}

/** `Stack`: pages on top of each other, with the system's predictive back between them. */
@Composable
private fun Stack(stack: Node, renderer: Renderer) =
    PageStack(stack.children.filterNot(Node::left), renderer)

/** The stack of pages that both `Stack` and a collapsed `Split` show. */
@Composable
internal fun PageStack(pages: List<Node>, renderer: Renderer) {
    if (pages.isEmpty()) return
    val first = pages.first()
    NavDisplay(
        backStack = pages,
        // Called when a gesture is completed. One that is abandoned never gets here.
        onBack = { pages.last().left = true },
        entryProvider = { page ->
            NavEntry(page, contentKey = page.id) {
                Page(page, renderer, onBack = if (page === first) null else ({ page.left = true }))
                // A page that was left goes when its transition ends, and only then does the core hear of it.
                DisposableEffect(page) {
                    onDispose { if (page.left) renderer.leave(page) }
                }
            }
        },
    )
}
