package dev.ferrux

import android.content.ContentResolver
import android.content.Context
import android.net.Uri
import android.provider.OpenableColumns
import android.util.Log
import android.webkit.MimeTypeMap
import androidx.core.content.ContextCompat
import androidx.core.content.FileProvider
import java.io.File
import java.io.IOException
import java.util.UUID
import java.util.concurrent.Executor
import java.util.concurrent.ExecutorService
import java.util.concurrent.Executors

/** One source for [AskFiles.copyAll]: content from a provider, with the type and name when known. */
data class AskCopy(val uri: Uri, val contentType: String? = null, val name: String? = null)

/**
 * The copies Ferrux makes for answers that carry files.
 *
 * They live in one directory of Ferrux's own inside the cache directory, emptied once per process
 * before the core starts. The app owns a file once it receives it; anything else is removed when
 * its answer cannot be delivered, and crash leftovers are gone at the next start.
 */
object AskFiles {
    private lateinit var root: File
    private lateinit var main: Executor
    private val worker: ExecutorService by lazy {
        Executors.newSingleThreadExecutor { task ->
            Thread(task, "ferrux-ask").apply { isDaemon = true }
        }
    }

    /** Empties the directory once per process, before the core starts. */
    @Synchronized
    internal fun reset(context: Context) {
        val app = context.applicationContext
        val directory = File(app.cacheDir, DIRECTORY)
        if (directory.exists() && !directory.deleteRecursively()) {
            Log.e("Ferrux", "could not clear the ask directory")
        }
        if (!directory.exists() && !directory.mkdirs() && !directory.isDirectory) {
            Log.e("Ferrux", "could not create the ask directory")
        }
        root = try {
            directory.canonicalFile
        } catch (error: IOException) {
            logFailure(error)
            directory.absoluteFile
        }
        main = ContextCompat.getMainExecutor(app)
    }

    /** Runs [work] on one background thread and [then] on the main thread. */
    internal fun <T> offMain(work: () -> T, then: (Result<T>) -> Unit) {
        worker.execute {
            val outcome: Result<T> = try {
                Result.success(work())
            } catch (error: IOException) {
                Result.failure(error)
            } catch (error: RuntimeException) {
                Result.failure(error)
            }
            main.execute { then(outcome) }
        }
    }

    /**
     * Copies every source into the directory off the main thread and answers the session with the
     * files, or `Failed` when there is nothing to copy or a copy fails, deleting the partial copies.
     */
    fun copyAll(context: Context, session: AskSession, sources: () -> List<AskCopy>) {
        offMain({
            val copies = sources()
            val files = mutableListOf<AskFile>()
            discardingOnFailure(files) {
                for (copy in copies) files += copy(context, copy.uri, copy.contentType, copy.name)
            }
            files
        }) { outcome ->
            outcome.fold(
                { files ->
                    val answer = if (files.isEmpty()) AskAnswer.Refused(Refusal.Failed) else AskAnswer.Files(files)
                    session.send(answer)
                },
                { error -> session.send(AskAnswer.failed(error)) },
            )
        }
    }

    /** Copies the content at [uri] into the directory, keeping the provider's name aside. */
    internal fun copy(context: Context, uri: Uri, contentType: String? = null, name: String? = null): AskFile {
        val resolver = context.applicationContext.contentResolver
        val original = cleanName(name ?: displayName(resolver, uri) ?: uri.lastPathSegment)
        val type = contentType?.takeIf { it.isNotBlank() } ?: typeOf(resolver, uri)
        return store(type, original) { destination ->
            val input = resolver.openInputStream(uri) ?: throw IOException("the provider opened nothing")
            input.use { source ->
                destination.outputStream().use { target -> source.copyTo(target, BUFFER) }
            }
        }
    }

    /** Uses [file] as it is when it is in the directory, and copies it there otherwise. */
    internal fun adopt(context: Context, file: AskFile): AskFile {
        val source = canonical(File(file.path))
        if (source.path.startsWith(root.path + File.separator)) {
            if (!source.isFile) throw IOException("there is no such file")
            return file
        }
        if (!source.isFile) throw IOException("there is no such file")
        val type = file.contentType.ifBlank { "application/octet-stream" }
        return store(type, cleanName(file.name)) { destination ->
            source.inputStream().use { input ->
                destination.outputStream().use { output -> input.copyTo(output, BUFFER) }
            }
        }
    }

    /** Copies every file outside the directory into it, deleting the new copies on failure. */
    internal fun adoptAll(context: Context, files: List<AskFile>): List<AskFile> {
        val copied = mutableListOf<AskFile>()
        val adopted = mutableListOf<AskFile>()
        discardingOnFailure(copied) {
            for (file in files) {
                val copy = adopt(context, file)
                if (copy !== file) copied += copy
                adopted += copy
            }
        }
        return adopted
    }

    /** Removes the files of an answer that will not reach its app. */
    internal fun discard(answer: AskAnswer) {
        when (answer) {
            is AskAnswer.Files -> discard(answer.files)
            is AskAnswer.File -> remove(answer.file)
            else -> Unit
        }
    }

    /** Removes partial copies after a failed copy. */
    internal fun discard(files: List<AskFile>) {
        for (file in files) remove(file)
    }

    internal fun uri(context: Context, file: AskFile): Uri {
        val target = inside(file.path) ?: throw IOException("a file is outside the ask directory")
        if (!target.isFile) throw IOException("there is no such file")
        val displayName = file.name.ifBlank { target.name }
        return FileProvider.getUriForFile(context, authority(context), target, displayName)
    }

    /** Makes an empty file for the camera to write, and the uri that sends it there. */
    internal fun photo(context: Context): Pair<File, Uri> {
        val file = newFile("jpg")
        try {
            return file to FileProvider.getUriForFile(context, authority(context), file)
        } catch (error: IllegalArgumentException) {
            file.delete()
            throw error
        }
    }

    private fun authority(context: Context): String =
        "${context.applicationContext.packageName}.ferrux.files"

    private fun canonical(file: File): File = file.canonicalFile

    /** The file [path] names, when it is inside the directory; never a path a caller made up. */
    private fun inside(path: String): File? {
        val target = canonical(File(path))
        return target.takeIf { it.path.startsWith(root.path + File.separator) }
    }

    private fun newFile(extension: String?): File {
        val suffix = if (extension == null) "" else ".$extension"
        val file = File(root, UUID.randomUUID().toString() + suffix)
        if (!file.createNewFile()) throw IOException("could not make an ask file")
        return file
    }

    private fun store(type: String, name: String, write: (File) -> Unit): AskFile {
        val destination = newFile(extensionFor(type))
        try {
            write(destination)
        } catch (error: IOException) {
            destination.delete()
            throw error
        } catch (error: RuntimeException) {
            destination.delete()
            throw error
        }
        return AskFile(destination.absolutePath, type, name)
    }

    private inline fun <T> discardingOnFailure(files: MutableList<AskFile>, block: () -> T): T = try {
        block()
    } catch (error: IOException) {
        discard(files)
        throw error
    } catch (error: RuntimeException) {
        discard(files)
        throw error
    }

    /** The stored suffix comes from the content type, never from the provider's name. */
    private fun extensionFor(type: String): String? {
        val normalized = MimeTypeMap.getSingleton().getExtensionFromMimeType(type)?.lowercase() ?: return null
        return normalized.takeIf { it.length in 1..16 && it.all { letter -> letter in 'a'..'z' || letter in '0'..'9' } }
    }

    private fun typeOf(resolver: ContentResolver, uri: Uri): String {
        val type = try {
            resolver.getType(uri)
        } catch (error: RuntimeException) {
            logFailure(error)
            null
        }
        return type?.takeIf { it.isNotBlank() } ?: "application/octet-stream"
    }

    private fun displayName(resolver: ContentResolver, uri: Uri): String? = try {
        resolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)?.use { cursor ->
            if (!cursor.moveToFirst()) return@use null
            val column = cursor.getColumnIndex(OpenableColumns.DISPLAY_NAME)
            if (column < 0) null else cursor.getString(column)
        }
    } catch (error: RuntimeException) {
        logFailure(error)
        null
    }

    private fun cleanName(value: String?): String =
        value?.trim()?.takeIf { it.isNotEmpty() } ?: "file"

    private fun remove(file: AskFile) {
        try {
            val target = inside(file.path) ?: return
            if (!target.delete() && target.exists()) Log.e("Ferrux", "could not delete an ask file")
        } catch (error: IOException) {
            logFailure(error)
        } catch (error: SecurityException) {
            logFailure(error)
        }
    }

    private const val BUFFER = 64 * 1024
    private const val DIRECTORY = "ferrux"
}
