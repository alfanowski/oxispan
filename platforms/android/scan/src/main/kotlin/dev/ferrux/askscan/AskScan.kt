package dev.ferrux.askscan

import android.app.Activity
import android.content.Context
import android.os.Handler
import android.os.Looper
import androidx.activity.ComponentActivity
import androidx.activity.result.IntentSenderRequest
import androidx.activity.result.contract.ActivityResultContracts
import com.google.mlkit.vision.documentscanner.GmsDocumentScannerOptions
import com.google.mlkit.vision.documentscanner.GmsDocumentScanning
import com.google.mlkit.vision.documentscanner.GmsDocumentScanningResult
import dev.ferrux.AskAnswer
import dev.ferrux.AskFile
import dev.ferrux.AskFiles
import dev.ferrux.AskRequest
import dev.ferrux.AskScreen
import dev.ferrux.AskSession
import dev.ferrux.Module
import dev.ferrux.Refusal
import dev.ferrux.Registry
import java.util.concurrent.Executor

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
    val main = Handler(Looper.getMainLooper())
    val executor = Executor { command -> main.post(command) }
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
                copyPages(context, data, session)
            }
        }
        .addOnFailureListener(executor) {
            if (!session.isFinished) session.send(AskAnswer.Refused(Refusal.Unavailable))
        }
}

private fun copyPages(context: Context, data: android.content.Intent, session: AskSession) {
    AskFiles.offMain({
        val result = GmsDocumentScanningResult.fromActivityResultIntent(data)
            ?: throw IllegalStateException("the scanner returned nothing")
        val pages = result.pages ?: throw IllegalStateException("the scanner returned no pages")
        if (pages.isEmpty()) throw IllegalStateException("the scanner returned no pages")
        val files = mutableListOf<AskFile>()
        try {
            pages.forEachIndexed { index, page ->
                files += AskFiles.copy(context, page.imageUri, "image/jpeg", "scan-${index + 1}.jpg")
            }
            files
        } catch (error: Exception) {
            AskFiles.discard(files)
            throw error
        }
    }) { outcome ->
        outcome.fold(
            { files -> session.send(AskAnswer.Files(files)) },
            { session.send(AskAnswer.Refused(Refusal.Failed)) },
        )
    }
}
