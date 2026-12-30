package dev.oxispan

import android.content.Context
import android.content.Intent
import dev.oxispan.custom.Drawing
import java.io.IOException
import java.net.Socket

/**
 * The extra of the start intent that carries the dev tool's port and secret:
 * `<port>:<64 lowercase hex digits>`.
 */
private const val DEV_EXTRA = "dev.oxispan.dev"
private const val DEV_UNREADABLE =
    "oxispan dev: the start extra $DEV_EXTRA cannot be read; run the tool again and start the app"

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
            val contracts = drawings.map { DevContract(it.component.name, it.component.origin.bindings) }
            opened(context, extra.secret, contracts) { socket -> DevLine.connect(socket, extra.port) }
        }
        DevExtra.Unreadable -> opened(context, ByteArray(32), emptyList()) { throw IOException(DEV_UNREADABLE) }
    }
}

private fun opened(
    context: Context,
    secret: ByteArray,
    contracts: List<DevContract>,
    connect: (Socket) -> DevLine,
): (ByteArray?, (Batch) -> Unit) -> Link =
    { _, show -> DevCore(connect, secret, contracts, context, show) }
