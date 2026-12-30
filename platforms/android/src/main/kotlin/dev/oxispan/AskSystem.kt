package dev.oxispan

import android.Manifest
import android.content.ClipData
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Build
import android.provider.CalendarContract
import android.provider.MediaStore
import androidx.activity.ComponentActivity
import androidx.activity.result.PickVisualMediaRequest
import androidx.activity.result.contract.ActivityResultContracts
import androidx.browser.customtabs.CustomTabsIntent
import java.io.IOException
import java.time.ZoneId

/** The system screens that need only Android, always in the core library. */
internal fun coreAsk(request: AskRequest): AskScreen? = when (request) {
    is AskRequest.Share -> { session, activity -> share(request, session, activity) }
    is AskRequest.Browse -> { session, activity -> browse(request.address, session, activity) }
    is AskRequest.PickMedia -> { session, activity -> pickMedia(request.limit, session, activity) }
    is AskRequest.TakePhoto -> ::takePhoto
    is AskRequest.PickFile -> { session, activity -> pickFile(request.multiple, session, activity) }
    is AskRequest.ComposeMail -> { session, activity -> composeMail(request, session, activity) }
    is AskRequest.ComposeMessage -> { session, activity -> composeMessage(request, session, activity) }
    is AskRequest.AddEvent -> { session, activity -> addEvent(request, session, activity) }
    is AskRequest.Preview -> { session, activity -> preview(request, session, activity) }
    is AskRequest.AddPass -> { session, activity -> addPass(request, session, activity) }
    is AskRequest.PickContact -> ::pickContact
    is AskRequest.ShowContact -> { session, activity -> showContact(request.contact, session, activity) }
    is AskRequest.Scan,
    is AskRequest.SignIn,
    is AskRequest.Define,
    is AskRequest.CurrentLocation,
    is AskRequest.EditVideo,
    is AskRequest.ShowPlace,
    is AskRequest.LookAround -> null
}

private fun share(request: AskRequest.Share, session: AskSession, activity: ComponentActivity) {
    val text = listOfNotNull(request.text, request.address).takeIf { it.isNotEmpty() }?.joinToString("\n")
    if (text == null && request.files.isEmpty()) {
        session.send(AskAnswer.Refused(Refusal.Failed))
        return
    }
    val context = activity.applicationContext
    AskFiles.offMain({ AskFiles.adoptAll(request.files) }) { outcome ->
        outcome.fold(
            { adopted -> showShare(text, adopted.files, adopted.copies, session, context) },
            { error -> session.send(AskAnswer.failed(error)) },
        )
    }
}

private fun showShare(
    text: String?,
    files: List<AskFile>,
    copies: List<AskFile>,
    session: AskSession,
    context: Context,
) {
    if (session.isFinished) {
        AskFiles.discard(copies)
        return
    }
    val uris = try {
        files.map { AskFiles.uri(context, it) }
    } catch (error: IOException) {
        AskFiles.discard(copies)
        session.send(AskAnswer.failed(error))
        return
    }
    val send = Intent().apply {
        when {
            uris.size > 1 -> {
                action = Intent.ACTION_SEND_MULTIPLE
                val types = files.map { it.contentType }.distinct()
                type = types.singleOrNull()?.takeIf { it.isNotBlank() } ?: "*/*"
                putParcelableArrayListExtra(Intent.EXTRA_STREAM, ArrayList(uris))
            }
            uris.size == 1 -> {
                action = Intent.ACTION_SEND
                type = files.single().contentType.takeIf { it.isNotBlank() } ?: "*/*"
                putExtra(Intent.EXTRA_STREAM, uris.single())
            }
            else -> {
                action = Intent.ACTION_SEND
                type = "text/plain"
            }
        }
        if (text != null) putExtra(Intent.EXTRA_TEXT, text)
        addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
        if (uris.isNotEmpty()) {
            val clip = ClipData.newUri(context.contentResolver, null, uris.first())
            for (index in 1 until uris.size) clip.addItem(ClipData.Item(uris[index]))
            clipData = clip
        }
    }
    val chooser = Intent.createChooser(send, null).apply {
        addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
        clipData = send.clipData
    }
    if (!session.present(chooser)) AskFiles.discard(copies)
}

private fun browse(address: String, session: AskSession, activity: ComponentActivity) {
    val uri = Uri.parse(address)
    val scheme = uri.scheme?.lowercase()
    if ((scheme != "http" && scheme != "https") || uri.host.isNullOrBlank()) {
        session.send(AskAnswer.Refused(Refusal.Failed))
        return
    }
    val customTabs = CustomTabsIntent.Builder().build()
    customTabs.intent.data = uri
    session.present(customTabs.intent)
}

private fun pickMedia(limit: Long, session: AskSession, activity: ComponentActivity) {
    val context = activity.applicationContext
    val media = ActivityResultContracts.PickVisualMedia.ImageAndVideo
    val request = PickVisualMediaRequest.Builder().setMediaType(media).build()
    if (limit == 1L) {
        session.launch(ActivityResultContracts.PickVisualMedia(), request) { uri ->
            picked(listOfNotNull(uri), session, context)
        }
        return
    }
    val systemMax = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
        MediaStore.getPickImagesMaxLimit().toLong()
    } else {
        Int.MAX_VALUE.toLong()
    }
    val most = minOf(limit, systemMax).coerceAtLeast(2L).toInt()
    session.launch(ActivityResultContracts.PickMultipleVisualMedia(most), request) { uris ->
        // Where the system has no picker of its own, the one in its place has no limit.
        picked(uris.take(most), session, context)
    }
}

/** Answers with copies of [uris]: nothing picked is a picker that was closed. */
private fun picked(uris: List<Uri>, session: AskSession, context: Context) {
    if (uris.isEmpty()) session.send(AskAnswer.Cancelled) else AskFiles.copyAll(context, session) { uris.map { AskCopy(it) } }
}

private fun takePhoto(session: AskSession, activity: ComponentActivity) {
    // The activity may be made again while the question is up: only the session follows it.
    val context = activity.applicationContext
    if (declaresCamera(activity) &&
        activity.checkSelfPermission(Manifest.permission.CAMERA) != PackageManager.PERMISSION_GRANTED
    ) {
        session.launch(ActivityResultContracts.RequestPermission(), Manifest.permission.CAMERA) { granted ->
            if (granted) shoot(session, context) else session.send(AskAnswer.Refused(Refusal.Denied))
        }
        return
    }
    shoot(session, context)
}

private fun shoot(session: AskSession, context: Context) {
    val (file, uri) = try {
        AskFiles.photo(context)
    } catch (error: IOException) {
        session.send(AskAnswer.failed(error))
        return
    }
    val photo = AskFile(file.absolutePath, "image/jpeg", "photo.jpg")
    var delivered = false
    session.onClose { if (!delivered) AskFiles.discard(listOf(photo)) }
    session.launch(ActivityResultContracts.TakePicture(), uri) { saved ->
        when {
            !saved -> session.send(AskAnswer.Cancelled)
            !file.isFile || file.length() <= 0L -> session.send(AskAnswer.Refused(Refusal.Failed))
            else -> {
                delivered = true
                session.send(AskAnswer.File(photo))
            }
        }
    }
}

private fun declaresCamera(activity: ComponentActivity): Boolean {
    val manager = activity.packageManager
    val info = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
        manager.getPackageInfo(
            activity.packageName,
            PackageManager.PackageInfoFlags.of(PackageManager.GET_PERMISSIONS.toLong()),
        )
    } else {
        @Suppress("DEPRECATION")
        manager.getPackageInfo(activity.packageName, PackageManager.GET_PERMISSIONS)
    }
    return info.requestedPermissions?.contains(Manifest.permission.CAMERA) == true
}

private fun pickFile(multiple: Boolean, session: AskSession, activity: ComponentActivity) {
    val context = activity.applicationContext
    if (multiple) {
        session.launch(ActivityResultContracts.OpenMultipleDocuments(), arrayOf("*/*")) { uris ->
            picked(uris, session, context)
        }
    } else {
        session.launch(ActivityResultContracts.OpenDocument(), arrayOf("*/*")) { uri ->
            picked(listOfNotNull(uri), session, context)
        }
    }
}

private fun composeMail(request: AskRequest.ComposeMail, session: AskSession, activity: ComponentActivity) {
    val recipients = request.to.joinToString(",") { Uri.encode(it) }
    val intent = Intent(Intent.ACTION_SENDTO, Uri.parse("mailto:$recipients")).apply {
        request.subject?.let { putExtra(Intent.EXTRA_SUBJECT, it) }
        request.body?.let { putExtra(Intent.EXTRA_TEXT, it) }
    }
    session.present(intent)
}

private fun composeMessage(request: AskRequest.ComposeMessage, session: AskSession, activity: ComponentActivity) {
    val recipients = request.to.joinToString(";") { Uri.encode(it) }
    val intent = Intent(Intent.ACTION_SENDTO, Uri.parse("smsto:$recipients")).apply {
        request.body?.let { putExtra("sms_body", it) }
    }
    session.present(intent)
}

private fun addEvent(request: AskRequest.AddEvent, session: AskSession, activity: ComponentActivity) {
    val zone = ZoneId.systemDefault()
    val start = request.start.atZone(zone).toInstant().toEpochMilli()
    val end = request.end.atZone(zone).toInstant().toEpochMilli()
    val intent = Intent(Intent.ACTION_INSERT).setData(CalendarContract.Events.CONTENT_URI).apply {
        putExtra(CalendarContract.Events.TITLE, request.title)
        putExtra(CalendarContract.EXTRA_EVENT_BEGIN_TIME, start)
        putExtra(CalendarContract.EXTRA_EVENT_END_TIME, end)
        putExtra(CalendarContract.Events.EVENT_TIMEZONE, zone.id)
        request.notes?.let { putExtra(CalendarContract.Events.DESCRIPTION, it) }
    }
    session.present(intent)
}

private fun preview(request: AskRequest.Preview, session: AskSession, activity: ComponentActivity) {
    if (request.files.isEmpty()) {
        session.send(AskAnswer.Refused(Refusal.Failed))
        return
    }
    if (request.files.size != 1) {
        // ACTION_VIEW shows one file. Refuse rather than silently drop the rest.
        session.send(AskAnswer.Refused(Refusal.Unavailable))
        return
    }
    val file = request.files.single()
    val type = file.contentType.takeIf { it.isNotBlank() } ?: "*/*"
    viewFile(file, type, session, activity)
}

private fun addPass(request: AskRequest.AddPass, session: AskSession, activity: ComponentActivity) {
    val type = request.file.contentType.takeIf { it.isNotBlank() } ?: "application/vnd.apple.pkpass"
    viewFile(request.file, type, session, activity)
}

private fun viewFile(file: AskFile, type: String, session: AskSession, activity: ComponentActivity) {
    val context = activity.applicationContext
    AskFiles.offMain({ AskFiles.adopt(file) }) { outcome ->
        outcome.fold(
            { shown -> presentAdopted(shown, shown !== file, type, session, context) },
            { error -> session.send(AskAnswer.failed(error)) },
        )
    }
}

private fun presentAdopted(file: AskFile, owned: Boolean, type: String, session: AskSession, context: Context) {
    if (session.isFinished) {
        if (owned) AskFiles.discard(listOf(file))
        return
    }
    val uri = try {
        AskFiles.uri(context, file)
    } catch (error: IOException) {
        if (owned) AskFiles.discard(listOf(file))
        session.send(AskAnswer.failed(error))
        return
    }
    val intent = Intent(Intent.ACTION_VIEW).setDataAndType(uri, type).apply {
        addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
        clipData = ClipData.newUri(context.contentResolver, null, uri)
    }
    if (!session.present(intent) && owned) AskFiles.discard(listOf(file))
}
