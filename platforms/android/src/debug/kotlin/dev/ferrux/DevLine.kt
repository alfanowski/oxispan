package dev.ferrux

import java.io.BufferedInputStream
import java.io.BufferedOutputStream
import java.io.ByteArrayOutputStream
import java.io.Closeable
import java.io.IOException
import java.io.InputStream
import java.io.OutputStream
import java.net.InetSocketAddress
import java.net.Socket
import java.nio.charset.CharacterCodingException
import java.util.concurrent.LinkedBlockingQueue
import java.util.concurrent.atomic.AtomicBoolean

/** The largest frame either side may send, as in tools/dev/src/frame.rs. */
internal const val DEV_FRAME_LIMIT = 16 * 1024 * 1024
internal const val DEV_MAX_CONTRACTS = 1024
internal const val DEV_MAX_NAME = 256
internal const val DEV_MAX_HELLO = 64 * 1024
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

/** The tool's answer to the hello. */
internal sealed interface DevAnswer {
    data object Accepted : DevAnswer
    class Refused(val sentence: String) : DevAnswer
    class Ended(val sentence: String) : DevAnswer
}

/** What one read from the tool found. */
internal sealed interface DevFrame {
    class Payload(val bytes: ByteArray) : DevFrame
    data object Closed : DevFrame

    /** A length of zero or above [DEV_FRAME_LIMIT]; its bytes were not read or allocated. */
    class BadLength(val length: Long) : DevFrame
    class Broken(val why: String) : DevFrame
}

/**
 * The hello and the frames after it, over any two streams. It knows no Android type, so a plain
 * JVM test can drive it over a real socket.
 */
internal class DevLine(
    private val input: InputStream,
    private val output: OutputStream,
    private val closer: Closeable,
) : Closeable {
    fun sendHello(secret: ByteArray, contracts: List<DevContract>) {
        output.write(helloBytes(secret, WIRE_VERSION, contracts))
        output.flush()
    }

    /** The one framed answer to the hello: byte 0 accepts, byte 1 starts a UTF-8 sentence. */
    fun readAnswer(): DevAnswer = when (val frame = readFrame()) {
        is DevFrame.Payload -> {
            val bytes = frame.bytes
            when (bytes[0].toInt() and 0xff) {
                0 -> if (bytes.size == 1) {
                    DevAnswer.Accepted
                } else {
                    DevAnswer.Ended("ferrux dev: the tool's answer to the hello cannot be read")
                }
                1 -> try {
                    DevAnswer.Refused(bytes.decodeToString(1, bytes.size, throwOnInvalidSequence = true))
                } catch (_: CharacterCodingException) {
                    DevAnswer.Ended("ferrux dev: the tool's refusal is not UTF-8")
                }
                else -> DevAnswer.Ended("ferrux dev: the tool's answer to the hello cannot be read")
            }
        }
        DevFrame.Closed -> DevAnswer.Ended(
            "ferrux dev: the tool closed the connection before accepting it; run the tool again and start the app",
        )
        is DevFrame.BadLength -> DevAnswer.Ended(
            "ferrux dev: the tool sent an answer of ${frame.length} bytes; the limit is $DEV_FRAME_LIMIT bytes",
        )
        is DevFrame.Broken -> DevAnswer.Ended("ferrux dev: ${frame.why}")
    }

    /**
     * Reads one length-prefixed frame. The length is checked before the payload is allocated, and
     * a [DevFrame.Broken] is returned for an end in the middle of a frame.
     */
    fun readFrame(): DevFrame {
        val lengthBytes = ByteArray(4)
        var lengthRead = 0
        while (lengthRead < lengthBytes.size) {
            val count = try {
                input.read(lengthBytes, lengthRead, lengthBytes.size - lengthRead)
            } catch (error: IOException) {
                return DevFrame.Broken("the connection failed: ${error.message ?: error.javaClass.simpleName}")
            }
            if (count < 0) {
                return if (lengthRead == 0) {
                    DevFrame.Closed
                } else {
                    DevFrame.Broken("the connection ended inside a frame length")
                }
            }
            lengthRead += count
        }
        val length = (lengthBytes[0].toLong() and 0xff) or
            ((lengthBytes[1].toLong() and 0xff) shl 8) or
            ((lengthBytes[2].toLong() and 0xff) shl 16) or
            ((lengthBytes[3].toLong() and 0xff) shl 24)
        if (length == 0L || length > DEV_FRAME_LIMIT) return DevFrame.BadLength(length)
        val bytes = ByteArray(length.toInt())
        var filled = 0
        while (filled < bytes.size) {
            val count = try {
                input.read(bytes, filled, bytes.size - filled)
            } catch (error: IOException) {
                return DevFrame.Broken("the connection failed: ${error.message ?: error.javaClass.simpleName}")
            }
            if (count < 0) return DevFrame.Broken("the connection ended inside a frame of ${bytes.size} bytes")
            filled += count
        }
        return DevFrame.Payload(bytes)
    }

    fun writeFrame(bytes: ByteArray) {
        writeFrameTo(output, bytes)
        output.flush()
    }

    override fun close() {
        try {
            closer.close()
        } catch (_: IOException) {
        }
    }

    companion object {
        const val CONNECT_TIMEOUT_MS = 3000

        fun connect(port: Int, timeoutMs: Int = CONNECT_TIMEOUT_MS): DevLine {
            val socket = Socket()
            socket.tcpNoDelay = true
            socket.connect(InetSocketAddress("127.0.0.1", port), timeoutMs)
            return DevLine(
                BufferedInputStream(socket.getInputStream()),
                BufferedOutputStream(socket.getOutputStream()),
                socket,
            )
        }

        /** The hello as tools/dev/src/hello.rs reads it: secret, version, contracts. */
        fun helloBytes(secret: ByteArray, version: Int, contracts: List<DevContract>): ByteArray {
            require(secret.size == SECRET_BYTES) { "the secret is 32 bytes" }
            require(version in 0..255) { "the version is one byte" }
            require(contracts.size <= DEV_MAX_CONTRACTS) { "at most $DEV_MAX_CONTRACTS contracts" }
            val out = ByteArrayOutputStream(secret.size + 3)
            out.write(secret)
            out.write(version)
            writeU16(out, contracts.size)
            var used = 0
            for (contract in contracts) {
                val name = contract.name.encodeToByteArray()
                require(name.size in 1..DEV_MAX_NAME) { "a contract name is 1 to $DEV_MAX_NAME bytes" }
                require(used + name.size + 8 <= DEV_MAX_HELLO) { "the hello is at most $DEV_MAX_HELLO bytes" }
                used += name.size + 8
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
    private val queue = LinkedBlockingQueue<Any>()
    private val stopped = AtomicBoolean(false)
    private val done = Any()

    init {
        Thread(::run, "ferrux-dev-sender").apply {
            isDaemon = true
            start()
        }
    }

    fun send(event: Event) {
        if (stopped.get()) return
        queue.add(event)
    }

    fun stop() {
        if (stopped.compareAndSet(false, true)) {
            queue.clear()
            queue.add(done)
        }
    }

    private fun run() {
        while (true) {
            val next = try {
                queue.take()
            } catch (_: InterruptedException) {
                return
            }
            if (next === done) return
            if (stopped.get()) return
            try {
                line.writeFrame((next as Event).bytes())
            } catch (error: IOException) {
                if (!stopped.get()) {
                    onFailure("ferrux dev: the connection failed while sending: ${error.message ?: error.javaClass.simpleName}")
                }
                stopped.set(true)
                queue.clear()
                return
            }
        }
    }
}
