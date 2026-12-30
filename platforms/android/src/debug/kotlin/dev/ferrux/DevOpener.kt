package dev.ferrux

import android.content.Context
import android.content.Intent
import dev.ferrux.custom.Drawing

/**
 * The extra of the start intent that carries the dev tool's port and secret:
 * `<port>:<64 lowercase hex digits>`.
 */
private const val DEV_EXTRA = "dev.ferrux.dev"

/** In a debug build a start intent that carries [DEV_EXTRA] opens [DevCore]; without it [Core]. */
internal fun coreOpener(
    intent: Intent?,
    context: Context,
    drawings: List<Drawing<*, *>>,
): (ByteArray?, (Batch) -> Unit) -> Link {
    // The extra's secret is on the device's command line for a moment, in the tool's `am start`
    // call and in the intent. That is acceptable because it only opens a port of this computer,
    // for this run, and only debug builds ever read it.
    val endpoint = DevEndpoint.parse(intent?.getStringExtra(DEV_EXTRA)) ?: return ::Core
    val contracts = drawings.map { DevContract(it.component.name, it.component.origin.fingerprint) }
    return { _, show -> DevCore(endpoint, contracts, context, show) }
}
