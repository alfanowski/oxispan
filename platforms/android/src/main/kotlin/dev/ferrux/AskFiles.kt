package dev.ferrux

import android.content.ContentResolver
import android.content.Context
import android.net.Uri
import android.os.Handler
import android.os.Looper
import android.provider.OpenableColumns
import android.util.Log
import android.webkit.MimeTypeMap
import androidx.core.content.FileProvider
import java.io.File
import java.io.IOException
import java.util.UUID
import java.util.concurrent.ExecutorService
import java.util.concurrent.Executors

/**
 * The copies Ferrux makes for answers that carry files.
 *
 * They live in one directory of Ferrux's own inside the cache directory, emptied once per process
 * before the core starts. The app owns a file once it receives it; anything else is removed when
 * its answer cannot be delivered, and crash leftovers are gone at the next start.
 */
object AskFiles {
    @Volatile private var prepared = false
    @Volatile private var rootPath: String? = null

    private val main by lazy { Handler(Looper.getMainLooper()) }
    private val worker: ExecutorService by lazy {
        Executors.newSingleThreadExecutor { task ->
            Thread(task, "ferrux-ask").apply { isDaemon = true }
        }
    }

    /** Empties the directory once per process, before the core starts. */
    @Synchronized
    internal fun reset(context: Context) {
        if (prepared) return
        val directory = File(context.applicationContext.cacheDir, DIRECTORY)
        if (directory.exists() && !directory.deleteRecursively()) {
            Log.e("Ferrux", "could not clear the ask directory")
        }
        if (!directory.exists() && !directory.mkdirs() && !directory.isDirectory) {
            Log.e("Ferrux", "could not create the ask directory")
        }
        rootPath = canonical(directory).path
        prepared = true
    }

    /** Runs [work] on one background thread and [then] on the main thread. */
    fun <T> offMain(work: () -> T, then: (Result<T>) -> Unit) {
        worker.execute {
            val result: Result<T> = try {
                Result.success(work())
            } catch (error: Exception) {
                Result.failure(error)
            }
            main.post { then(result) }
        }
    }

    /**
     * Copies the content at [uri] into the directory under a fresh name, keeping the provider's
     * name aside as the original name. The provider's name and size are never used to build a
     * path. Call it off the main thread.
     */
    fun copy(context: Context, uri: Uri, contentType: String? = null, name: String? = null): AskFile {
        val resolver = context.applicationContext.contentResolver
        val original = (name ?: displayName(resolver, uri) ?: uri.lastPathSegment ?: "file")
            .trim()
            .ifEmpty { "file" }
        val type = contentType?.takeIf { it.isNotBlank() }
            ?: try {
                resolver.getType(uri)
            } catch (_: Exception) {
                null
            }
            ?: "application/octet-stream"
        val destination = uniqueFile(context, extensionFor(type))
        try {
            val input = resolver.openInputStream(uri) ?: throw IOException("the provider opened nothing")
            input.use { source ->
                destination.outputStream().use { target -> source.copyTo(target, 64 * 1024) }
            }
        } catch (error: Exception) {
            destination.delete()
            throw error
        }
        return AskFile(destination.absolutePath, type, original)
    }

    /** Removes the files of an answer that will not reach its app. */
    fun discard(answer: AskAnswer) {
        when (answer) {
            is AskAnswer.Files -> discard(answer.files)
            is AskAnswer.File -> remove(answer.file)
            else -> Unit
        }
    }

    /** Removes partial copies after a failed copy. */
    fun discard(files: List<AskFile>) {
        for (file in files) remove(file)
    }

    internal fun uri(context: Context, file: AskFile): Uri {
        val directory = canonical(File(context.applicationContext.cacheDir, DIRECTORY))
        val target = canonical(File(file.path))
        if (!target.path.startsWith(directory.path + File.separator)) {
            throw IllegalArgumentException("a file is outside the ask directory")
        }
        if (!target.isFile) throw IOException("there is no such file")
        return FileProvider.getUriForFile(context, authority(context), target)
    }

    /** Makes an empty file for the camera to write, and the uri that sends it there. */
    internal fun photo(context: Context): Pair<File, Uri> {
        val file = uniqueFile(context, "jpg")
        try {
            return file to FileProvider.getUriForFile(context, authority(context), file)
        } catch (error: Exception) {
            file.delete()
            throw error
        }
    }

    private fun authority(context: Context): String =
        "${context.applicationContext.packageName}.ferrux.files"

    private fun canonical(file: File): File = try {
        file.canonicalFile
    } catch (_: IOException) {
        file.absoluteFile
    }

    @Synchronized
    private fun ensureRoot(context: Context): File {
        val directory = File(context.applicationContext.cacheDir, DIRECTORY)
        if (!directory.exists() && !directory.mkdirs() && !directory.isDirectory) {
            throw IOException("could not create the ask directory")
        }
        rootPath = canonical(directory).path
        return directory
    }

    private fun uniqueFile(context: Context, extension: String?): File {
        val directory = ensureRoot(context)
        val suffix = if (extension == null) "" else ".$extension"
        repeat(16) {
            val file = File(directory, UUID.randomUUID().toString() + suffix)
            if (file.createNewFile()) return file
        }
        throw IOException("could not make a unique ask file")
    }

    /** The stored suffix comes from the content type, never from the provider's name. */
    private fun extensionFor(type: String): String? {
        val extension = try {
            MimeTypeMap.getSingleton().getExtensionFromMimeType(type)
        } catch (_: Exception) {
            null
        } ?: return null
        val normalized = extension.lowercase()
        val safe = normalized.length in 1..16 && normalized.all { it in 'a'..'z' || it in '0'..'9' }
        return normalized.takeIf { safe }
    }

    private fun displayName(resolver: ContentResolver, uri: Uri): String? = try {
        resolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)?.use { cursor ->
            if (!cursor.moveToFirst()) return@use null
            val column = cursor.getColumnIndex(OpenableColumns.DISPLAY_NAME)
            if (column < 0) null else cursor.getString(column)
        }
    } catch (_: Exception) {
        null
    }

    private fun remove(file: AskFile) {
        val root = rootPath ?: return
        val target = canonical(File(file.path))
        if (!target.path.startsWith(root + File.separator)) return
        try {
            if (!target.delete() && target.exists()) Log.e("Ferrux", "could not delete an ask file")
        } catch (error: SecurityException) {
            Log.e("Ferrux", "could not delete an ask file", error)
        }
    }

    private const val DIRECTORY = "ferrux"
}
