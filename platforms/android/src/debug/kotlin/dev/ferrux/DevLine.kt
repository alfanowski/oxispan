package dev.ferrux

import java.io.BufferedInputStream
import java.io.BufferedOutputStream
import java.io.ByteArrayOutputStream
import java.io.Closeable
import java.io.DataInputStream
import java.io.EOFException
import java.io.IOException
import java.io.InputStream
import java.io.OutputStream
import java.net.InetSocketAddress
import java.net.Socket
import java.nio.charset.CharacterCodingException
import java.util.concurrent.LinkedBlockingQueue

/** The largest frame either side may send, as in tools/dev/src/frame.rs. */
internal const val DEV_FRAME_LIMIT = 16 * 1024 * 1024
private const val SECRET_BYTES = 32

/** One custom component's name and the fingerprint of its bindings. */
internal class DevContract(val name: String, val fingerprint: Long)

/** Where the app reaches the tool: the loopback port and the 32-byte secret. */
internal class DevEndpoint(val port: Int, val secret: ByteArray) {
    companion object {
        /**
         * Reads the start intent extra, `<port>:<64 hex digits>`, or null when it is absent or
         * malformed. Without it a debug app runs its own core, as a release one always does.
         */
        fun parse(text: String?): DevEndpoint? {
            if (text == null) return null
            val colon = text.indexOf(':')
            if (colon <= 0 || colon != text.lastIndexOf(':')) return null
            val port = text.substring(0, colon).toIntOrNull() ?: return null
            if (port !in 1..65535) return null
            val hex = text.substring(colon + 1)
            if (hex.length != SECRET_BYTES * 2) return null
            val secret = ByteArray(SECRET_BYTES)
            for (index in secret.indices) {
                val high = hex[index * 2].digitToIntOrNull(16) ?: return null
                val low = hex[index * 2 + 1].digitToIntOrNull(16) ?: return null
                secret[index] = ((high shl 4) or low).toByte()
            }
            return DevEndpoint(port, secret)
        }
    }
}

/** What the start extra says: absent, a reachable endpoint, or present but unreadable. */
internal sealed interface DevExtra {
    data object Absent : DevExtra
    class Reachable(val endpoint: DevEndpoint) : DevExtra
    data object Unreadable : DevExtra

    companion object {
        fun parse(text: String?): DevExtra =
            if (text == null) {
                Absent
            } else {
                DevEndpoint.parse(text)?.let(::Reachable) ?: Unreadable
            }
    }
}

/**
 * The hello and the frames after it, over any two streams. It knows no Android type, so a plain
 * JVM test can drive it over a real socket. A wrong frame, a closed connection in the middle and a
 * refusal are an [IOException] whose message is the sentence to show.
 */
internal class DevLine(
    input: InputStream,
    private val output: OutputStream,
    private val closer: Closeable,
) : Closeable {
    private val input = DataInputStream(input)

    fun sendHello(secret: ByteArray, contracts: List<DevContract>) {
        writing("the connection failed") {
            output.write(helloBytes(secret, WIRE_VERSION, contracts))
            output.flush()
        }
    }

    /** Accepts the tool's answer, or throws the refusal or reason as an [IOException]. */
    fun readAnswer() {
        val bytes = readFrame() ?: throw IOException(
            "ferrux dev: the tool closed the connection before accepting it; run the tool again and start the app",
        )
        when (bytes[0].toInt() and 0xff) {
            0 -> if (bytes.size == 1) return
            1 -> {
                val sentence = try {
                    bytes.decodeToString(1, bytes.size, throwOnInvalidSequence = true)
                } catch (_: CharacterCodingException) {
                    throw IOException("ferrux dev: the tool's refusal is not UTF-8")
                }
                throw IOException(sentence)
            }
        }
        throw IOException("ferrux dev: the tool's answer to the hello cannot be read")
    }

    /**
     * Reads one length-prefixed frame, or null at a clean end. The length is checked before the
     * payload is allocated; an end inside a frame or a failed read throws its sentence.
     */
    fun readFrame(): ByteArray? {
        val first = reading("the connection ended inside a frame length") { input.read() }
        if (first < 0) return null
        val lengthBytes = ByteArray(4)
        lengthBytes[0] = first.toByte()
        reading("the connection ended inside a frame length") { input.readFully(lengthBytes, 1, 3) }
        val length = (lengthBytes[0].toLong() and 0xff) or
            ((lengthBytes[1].toLong() and 0xff) shl 8) or
            ((lengthBytes[2].toLong() and 0xff) shl 16) or
            ((lengthBytes[3].toLong() and 0xff) shl 24)
        if (length == 0L || length > DEV_FRAME_LIMIT) {
            throw IOException("ferrux dev: the tool sent a frame of $length bytes; the limit is $DEV_FRAME_LIMIT bytes")
        }
        val bytes = ByteArray(length.toInt())
        reading("the connection ended inside a frame of ${bytes.size} bytes") { input.readFully(bytes) }
        return bytes
    }

    fun writeFrame(bytes: ByteArray) {
        writing("the connection failed while sending") {
            writeFrameTo(output, bytes)
            output.flush()
        }
    }

    override fun close() {
        try {
            closer.close()
        } catch (_: IOException) {
        }
    }

    private fun <T> reading(what: String, block: () -> T): T =
        try {
            block()
        } catch (error: EOFException) {
            throw IOException("ferrux dev: $what", error)
        } catch (error: IOException) {
            throw IOException(failed(error), error)
        }

    private fun <T> writing(what: String, block: () -> T): T =
        try {
            block()
        } catch (error: IOException) {
            throw IOException("ferrux dev: $what: ${error.message ?: error.javaClass.simpleName}", error)
        }

    private fun failed(error: IOException) =
        "ferrux dev: the connection failed: ${error.message ?: error.javaClass.simpleName}"

    companion object {
        const val CONNECT_TIMEOUT_MS = 3000

        fun connect(port: Int, timeoutMs: Int = CONNECT_TIMEOUT_MS): DevLine {
            val socket = Socket()
            try {
                socket.tcpNoDelay = true
                socket.connect(InetSocketAddress("127.0.0.1", port), timeoutMs)
                return DevLine(
                    BufferedInputStream(socket.getInputStream()),
                    BufferedOutputStream(socket.getOutputStream()),
                    socket,
                )
            } catch (error: IOException) {
                try {
                    socket.close()
                } catch (_: IOException) {
                }
                throw IOException(
                    "ferrux dev: cannot reach the tool on 127.0.0.1:$port; run the tool again and start the app",
                    error,
                )
            }
        }

        /** The hello as tools/dev/src/hello.rs reads it: secret, version, contracts. */
        fun helloBytes(secret: ByteArray, version: Int, contracts: List<DevContract>): ByteArray {
            require(secret.size == SECRET_BYTES) { "the secret is 32 bytes" }
            require(version in 0..255) { "the version is one byte" }
            val out = ByteArrayOutputStream(secret.size + 3)
            out.write(secret)
            out.write(version)
            writeU16(out, contracts.size)
            for (contract in contracts) {
                val name = contract.name.encodeToByteArray()
                writeU16(out, name.size)
                out.write(name)
                for (shift in 0 until Long.SIZE_BITS step Byte.SIZE_BITS) {
                    out.write((contract.fingerprint ushr shift).toInt())
                }
            }
            return out.toByteArray()
        }

        fun frameBytes(payload: ByteArray): ByteArray {
            val out = ByteArrayOutputStream(4 + payload.size)
            writeFrameTo(out, payload)
            return out.toByteArray()
        }

        private fun writeU16(out: OutputStream, value: Int) {
            out.write(value and 0xff)
            out.write((value ushr 8) and 0xff)
        }

        private fun writeFrameTo(out: OutputStream, bytes: ByteArray) {
            if (bytes.isEmpty() || bytes.size > DEV_FRAME_LIMIT) {
                throw IOException("a frame is 1 to $DEV_FRAME_LIMIT bytes")
            }
            val length = bytes.size
            out.write(length and 0xff)
            out.write((length ushr 8) and 0xff)
            out.write((length ushr 16) and 0xff)
            out.write((length ushr 24) and 0xff)
            out.write(bytes)
        }
    }
}

/**
 * Sends events on a thread of its own, in the order they were handed over. [send] only appends
 * to the queue, so the main thread never waits for the socket. [onFailure] runs on the sender
 * thread with the sentence to show, unless [stop] was asked for.
 */
internal class DevSender(
    private val line: DevLine,
    private val onFailure: (String) -> Unit,
) {
    private val lock = Any()
    private val queue = LinkedBlockingQueue<Any>()
    private val done = Any()
    private var stopped = false

    init {
        Thread(::run, "ferrux-dev-sender").apply {
            isDaemon = true
            start()
        }
    }

    fun send(event: Event) {
        synchronized(lock) {
            if (!stopped) queue.add(event)
        }
    }

    fun stop() {
        synchronized(lock) {
            if (stopped) return
            stopped = true
            queue.clear()
            queue.add(done)
        }
    }

    private fun fail(error: IOException) {
        val first = synchronized(lock) {
            if (stopped) {
                false
            } else {
                stopped = true
                queue.clear()
                true
            }
        }
        if (first) onFailure(error.message ?: "ferrux dev: the connection failed while sending")
    }

    private fun run() {
        while (true) {
            val next = try {
                queue.take()
            } catch (_: InterruptedException) {
                return
            }
            if (next === done) return
            try {
                line.writeFrame((next as Event).bytes())
            } catch (error: IOException) {
                fail(error)
                return
            }
        }
    }
}
