package dev.oxispan

import android.annotation.SuppressLint
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.size
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalResources
import androidx.compose.ui.unit.dp
import coil3.compose.AsyncImage

/** A picture from [source], or [symbol] when there is none. [description] is for whoever cannot see it. */
@SuppressLint("DiscouragedApi") // The name comes from Rust, so there is no `R.drawable` to write.
@Composable
internal fun Picture(
    source: Source?,
    symbol: Symbol?,
    description: String?,
    modifier: Modifier = Modifier,
    contentScale: ContentScale = ContentScale.FillWidth,
) {
    if (source != null) {
        val (resources, owner) = LocalResources.current to LocalContext.current.packageName
        val model: Any? = when (source) {
            is Source.Asset -> remember(resources, owner, source) {
                resources.getIdentifier(source.name, "drawable", owner)
            }
            is Source.Url -> source.address
        }
        AsyncImage(
            model = model,
            contentDescription = description,
            modifier = modifier,
            contentScale = contentScale,
        )
    } else if (symbol != null) {
        Box(modifier, Alignment.Center) {
            SymbolIcon(symbol, description = description, modifier = Modifier.size(40.dp))
        }
    }
}

/** The picture that stands beside, or above, a row's title. The title is already spoken, so the picture is silent. */
@Composable
internal fun RowPicture(
    props: Props,
    modifier: Modifier = Modifier,
    contentScale: ContentScale = ContentScale.FillWidth,
) = Picture(
    source = props.source,
    symbol = props.symbol,
    description = null,
    modifier = if (props.source != null) modifier.clip(MaterialTheme.shapes.small) else modifier,
    contentScale = contentScale,
)
