package dev.ferrux

import android.content.Context
import android.content.Intent
import dev.ferrux.custom.Drawing
import java.io.IOException

/**
 * The extra of the start intent that carries the dev tool's port and secret:
 * `<port>:<64 lowercase hex digits>`.
 */
private const val DEV_EXTRA = "dev.ferrux.dev"
private const val DEV_UNREADABLE =
    "ferrux dev: the start extra $DEV_EXTRA cannot be read; run the tool again and start the app"

/** In a debug build a start intent that carries [DEV_EXTRA] opens [DevCore]; without it [Core]. */
internal fun coreOpener(
    intent: Intent?,
    context: Context,
    drawings: List<Drawing<*, *>>,
): (ByteArray?, (Batch) -> Unit) -> Link {
    // The extra's secret is on the device's command line for a moment, in the tool's `am start`
    // call and in the intent. That is acceptable because it only opens a port of this computer,
    // for this run, and only debug builds ever read it.
    return when (val extra = DevExtra.parse(intent?.getStringExtra(DEV_EXTRA))) {
        DevExtra.Absent -> ::Core
        is DevExtra.Reachable -> {
            val endpoint = extra.endpoint
            val contracts = drawings.map { DevContract(it.component.name, it.component.origin.bindings) }
            opened(context) {
                val line = DevLine.connect(endpoint.port)
                line.sendHello(endpoint.secret, contracts)
                line
            }
        }
        DevExtra.Unreadable -> opened(context) { throw IOException(DEV_UNREADABLE) }
    }
}

private fun opened(context: Context, open: () -> DevLine): (ByteArray?, (Batch) -> Unit) -> Link =
    { _, show -> DevCore(open, context, show) }
