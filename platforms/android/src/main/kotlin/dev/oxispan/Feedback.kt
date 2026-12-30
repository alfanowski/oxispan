package dev.oxispan

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.material3.Badge
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp

/** A count waiting inside, or nothing when there is none. */
@Composable
internal fun CountBadge(count: Long) {
    if (count <= 0) return
    Badge { Text(count.toString()) }
}

/** `Progress`: a titled bar. A screen reader says both the title and how full it is. */
@Composable
internal fun ProgressItem(progress: Node, modifier: Modifier) {
    val props = progress.props
    val fraction = props.amount.toFloat().coerceIn(0f, 1f)
    Column(modifier.fillMaxWidth().inset(), verticalArrangement = Arrangement.spacedBy(6.dp)) {
        Text(props.title, Modifier.clearAndSetSemantics {})
        LinearProgressIndicator(
            progress = { fraction },
            modifier = Modifier.fillMaxWidth().semantics { contentDescription = props.title },
        )
    }
}
