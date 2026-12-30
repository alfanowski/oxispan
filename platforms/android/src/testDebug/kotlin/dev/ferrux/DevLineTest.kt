package dev.ferrux

import java.io.BufferedInputStream
import java.io.BufferedOutputStream
import java.io.ByteArrayInputStream
import java.io.ByteArrayOutputStream
import java.io.Closeable
import java.io.File
import java.io.IOException
import java.io.InputStream
import java.net.InetAddress
import java.net.ServerSocket
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class DevLineTest {
    private val noClose = object : Closeable {
        override fun close() = Unit
    }

    private fun vectors(): Map<String, ByteArray> {
        val start = File(System.getProperty("user.dir") ?: ".").absoluteFile
        val file = generateSequence(start) { it.parentFile }
            .map { File(it, "tools/dev/vectors/dev.txt") }
            .firstOrNull(File::isFile)
            ?: error("tools/dev/vectors/dev.txt is not above $start")
        return file.readLines().mapNotNull { line ->
            if (line.isEmpty() || line.startsWith('#')) return@mapNotNull null
            val (name, hex) = line.split(' ', limit = 2)
            name to hexBytes(hex)
        }.toMap()
    }

    private fun hexBytes(hex: String): ByteArray = ByteArray(hex.length / 2) { index ->
        hex.substring(index * 2, index * 2 + 2).toInt(16).toByte()
    }

    private fun line(input: InputStream, output: ByteArrayOutputStream = ByteArrayOutputStream()) =
        DevLine(input, output, noClose)

    private fun withServer(bytes: ByteArray, test: (DevLine) -> Unit) {
        ServerSocket(0, 1, InetAddress.getLoopbackAddress()).use { server ->
            val writer = Thread {
                server.accept().use { socket ->
                    socket.getOutputStream().write(bytes)
                    socket.getOutputStream().flush()
                }
            }
            writer.isDaemon = true
            writer.start()
            DevLine.connect(server.localPort).use(test)
            writer.join(5000)
        }
    }

    private fun failure(block: () -> Unit): IOException {
        try {
            block()
        } catch (error: IOException) {
            return error
        }
        throw AssertionError("no IOException")
    }

    @Test
    fun theHelloIsTheBytesBothSidesAgreeOn() {
        val secret = ByteArray(32) { index -> index.toByte() }
        val contracts = listOf(
            DevContract("SeatingPlan", 0x0123456789abcdefL),
            DevContract("Chart", 0xfedcba9876543210uL.toLong()),
        )
        assertArrayEquals(
            vectors().getValue("hello"),
            DevLine.helloBytes(secret, WIRE_VERSION, contracts),
        )
        assertArrayEquals(
            vectors().getValue("frame"),
            DevLine.frameBytes("hello".toByteArray()),
        )
    }

    @Test
    fun theExtraCarriesThePortAndTheSecret() {
        val text = "54321:000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f"
        val endpoint = DevEndpoint.parse(text)
        assertEquals(54321, endpoint?.port)
        assertArrayEquals(ByteArray(32) { it.toByte() }, endpoint?.secret)
        assertNull(DevEndpoint.parse(null))
        assertNull(DevEndpoint.parse(""))
        assertNull(DevEndpoint.parse("0:000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f"))
        assertNull(DevEndpoint.parse("54321:000102"))
        assertNull(DevEndpoint.parse("54321:000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1g"))
    }

    @Test
    fun anExtraThatCannotBeReadIsNotAbsent() {
        val text = "54321:000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f"
        assertEquals(DevExtra.Absent, DevExtra.parse(null))
        val reachable = DevExtra.parse(text)
        assertTrue("$reachable", reachable is DevExtra.Reachable)
        assertEquals(54321, (reachable as DevExtra.Reachable).endpoint.port)
        assertEquals(DevExtra.Unreadable, DevExtra.parse(""))
        assertEquals(DevExtra.Unreadable, DevExtra.parse("54321:000102"))
    }

    @Test
    fun framesSurviveOneByteAtATime() {
        val first = byteArrayOf(1, 2, 3)
        val second = "second".toByteArray()
        val wire = DevLine.frameBytes(first) + DevLine.frameBytes(second)
        val line = line(DripInputStream(wire))
        assertArrayEquals(first, line.readFrame())
        assertArrayEquals(second, line.readFrame())
        assertNull(line.readFrame())
    }

    @Test
    fun aFrameCutAtAnyByteIsBroken() {
        val bytes = DevLine.frameBytes("hello".toByteArray())
        for (cut in 1 until bytes.size) {
            val error = failure {
                line(ByteArrayInputStream(bytes.copyOf(cut))).readFrame()
            }
            assertTrue("a cut at $cut is ${error.message}", error.message!!.contains("inside a frame"))
        }
    }

    @Test
    fun aLengthIsCheckedBeforeAllocating() {
        fun read(length: Long): IOException {
            val header = ByteArray(4) { index -> ((length ushr (index * 8)) and 0xff).toByte() }
            return failure { line(ByteArrayInputStream(header)).readFrame() }
        }
        for (length in listOf(0L, DEV_FRAME_LIMIT.toLong() + 1, 0xffff_ffffL)) {
            val error = read(length)
            assertTrue(
                "$length: ${error.message}",
                error.message!!.contains("$length bytes; the limit is $DEV_FRAME_LIMIT bytes"),
            )
        }
    }

    @Test
    fun anAnswerIsAcceptedOrRefusedByItsByte() {
        withServer(vectors().getValue("accept")) { line ->
            line.readAnswer()
        }
        withServer(vectors().getValue("refuse")) { line ->
            val error = failure { line.readAnswer() }
            assertEquals("ferrux dev: refused", error.message)
        }
        withServer(DevLine.frameBytes(byteArrayOf(2))) { line ->
            val error = failure { line.readAnswer() }
            assertTrue(error.message!!.contains("answer to the hello cannot be read"))
        }
    }

    @Test
    fun theEndOfTheStreamIsClosedOrBroken() {
        withServer(vectors().getValue("accept") + vectors().getValue("frame")) { line ->
            line.readAnswer()
            assertArrayEquals("hello".toByteArray(), line.readFrame())
            assertNull(line.readFrame())
        }
        withServer(ByteArray(0)) { line ->
            val error = failure { line.readAnswer() }
            assertTrue(error.message!!.contains("closed the connection"))
        }
        withServer(byteArrayOf(5, 0, 0, 0, 1, 2)) { line ->
            val error = failure { line.readFrame() }
            assertTrue(error.message!!.contains("inside a frame"))
        }
    }

    @Test
    fun aThousandEventsLeaveInOrderWithoutBlockingTheCaller() {
        val server = ServerSocket(0, 1, InetAddress.getLoopbackAddress())
        val allowRead = CountDownLatch(1)
        val done = CountDownLatch(1)
        val received = mutableListOf<ByteArray>()
        var failure: Throwable? = null
        val reader = Thread {
            try {
                server.accept().use { socket ->
                    val line = DevLine(
                        BufferedInputStream(socket.getInputStream()),
                        BufferedOutputStream(socket.getOutputStream()),
                        socket,
                    )
                    check(allowRead.await(10, TimeUnit.SECONDS)) { "the sender never returned to the caller" }
                    repeat(1000) { index ->
                        val bytes = line.readFrame() ?: error("frame $index closed")
                        received += bytes
                    }
                }
            } catch (error: Throwable) {
                failure = error
            } finally {
                done.countDown()
            }
        }
        reader.isDaemon = true
        reader.start()
        val line = DevLine.connect(server.localPort)
        val errors = mutableListOf<String>()
        val sender = DevSender(line) { sentence -> errors += sentence }
        val events = List(1000) { index ->
            Event.TextEdited(1, "event-$index-" + "x".repeat(1024), index.toULong())
        }
        for (event in events) sender.send(event)
        allowRead.countDown()
        assertTrue("the reader finished", done.await(30, TimeUnit.SECONDS))
        sender.stop()
        line.close()
        server.close()
        failure?.let { throw it }
        assertTrue(errors.joinToString(), errors.isEmpty())
        assertEquals(events.size, received.size)
        for (index in events.indices) {
            assertArrayEquals(events[index].bytes(), received[index])
        }
    }

    /** An input that serves one byte a read, so every split point is exercised. */
    private class DripInputStream(private val bytes: ByteArray) : InputStream() {
        private var at = 0

        override fun read(): Int = if (at == bytes.size) -1 else bytes[at++].toInt() and 0xff

        override fun read(buffer: ByteArray, offset: Int, length: Int): Int {
            if (length == 0) return 0
            if (at == bytes.size) return -1
            buffer[offset] = bytes[at++]
            return 1
        }
    }
}
