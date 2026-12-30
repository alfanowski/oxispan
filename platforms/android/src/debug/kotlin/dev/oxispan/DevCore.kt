package dev.oxispan

import android.content.Context
import android.os.Handler
import android.os.Looper
import android.util.Log
import android.widget.Toast
import java.net.Socket

private const val TAG = "oxispan-dev"

/** The development [Link] on Android: [DevSession] decides, and this hands its results to the UI. */
internal class DevCore(
    connect: (Socket) -> DevLine,
    secret: ByteArray,
    contracts: List<DevContract>,
    context: Context,
    show: (Batch) -> Unit,
) : Link {
    private val context = context.applicationContext
    private val main = Handler(Looper.getMainLooper())
    private val session = DevSession(
        connect = connect,
        secret = secret,
        contracts = contracts,
        show = show,
        onMain = { action -> main.post(action) },
        report = { sentence ->
            Log.w(TAG, sentence)
            Toast.makeText(this.context, sentence, Toast.LENGTH_LONG).show()
        },
    )

    override fun send(event: Event) = session.send(event)

    /** In development the state lives in the tool, so there are no bytes to keep here. */
    override fun save(): ByteArray? = null

    override fun stop() {
        session.stop()
        main.removeCallbacksAndMessages(null)
    }
}
