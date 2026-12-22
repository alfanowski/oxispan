package dev.ferrux.askscan

import android.app.Activity
import androidx.activity.ComponentActivity
import androidx.activity.result.IntentSenderRequest
import androidx.activity.result.contract.ActivityResultContracts
import androidx.core.content.ContextCompat
import com.google.mlkit.vision.documentscanner.GmsDocumentScannerOptions
import com.google.mlkit.vision.documentscanner.GmsDocumentScanning
import com.google.mlkit.vision.documentscanner.GmsDocumentScanningResult
import dev.ferrux.AskAnswer
import dev.ferrux.AskCopy
import dev.ferrux.AskFiles
import dev.ferrux.AskRequest
import dev.ferrux.AskScreen
import dev.ferrux.AskSession
import dev.ferrux.Module
import dev.ferrux.Refusal
import dev.ferrux.Registry

/** Registers the ML Kit document scanner. */
object AskScan : Module {
    override fun register(registry: Registry) {
        registry.register { request ->
            if (request !is AskRequest.Scan) return@register null
            val screen: AskScreen = { session, activity -> scan(session, activity) }
            screen
        }
    }
}

private fun scan(session: AskSession, activity: ComponentActivity) {
    val context = activity.applicationContext
    val executor = ContextCompat.getMainExecutor(activity)
    val options = GmsDocumentScannerOptions.Builder()
        .setScannerMode(GmsDocumentScannerOptions.SCANNER_MODE_FULL)
        .setResultFormats(GmsDocumentScannerOptions.RESULT_FORMAT_JPEG)
        .setGalleryImportAllowed(false)
        .build()
    val scanner = GmsDocumentScanning.getClient(options)
    scanner.getStartScanIntent(activity)
        .addOnSuccessListener(executor) { sender ->
            if (session.isFinished) return@addOnSuccessListener
            val input = IntentSenderRequest.Builder(sender).build()
            session.launch(ActivityResultContracts.StartIntentSenderForResult(), input) { result ->
                if (result.resultCode != Activity.RESULT_OK) {
                    session.send(AskAnswer.Cancelled)
                    return@launch
                }
                val data = result.data
                if (data == null) {
                    session.send(AskAnswer.Refused(Refusal.Failed))
                    return@launch
                }
                AskFiles.copyAll(context, session) {
                    val pages = GmsDocumentScanningResult.fromActivityResultIntent(data)?.pages.orEmpty()
                    pages.mapIndexed { index, page ->
                        AskCopy(page.imageUri, "image/jpeg", "scan-${index + 1}.jpg")
                    }
                }
            }
        }
        .addOnFailureListener(executor) {
            if (!session.isFinished) session.send(AskAnswer.Refused(Refusal.Unavailable))
        }
}
