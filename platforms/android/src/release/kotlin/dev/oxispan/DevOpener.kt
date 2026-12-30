package dev.oxispan

import android.content.Context
import android.content.Intent
import dev.oxispan.custom.Drawing

/** A release build has no development code: the app always runs its own core. */
@Suppress("UNUSED_PARAMETER")
internal fun coreOpener(
    intent: Intent?,
    context: Context,
    drawings: List<Drawing<*, *>>,
): (ByteArray?, (Batch) -> Unit) -> Link = ::Core
