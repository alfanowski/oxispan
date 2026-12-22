package dev.ferrux

import java.nio.ByteBuffer
import java.nio.ByteOrder
import java.time.LocalDateTime
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertThrows
import org.junit.Test

class AskWireTest {
    private fun file(name: String = "a.png") = AskFile("/cache/ferrux/1", "image/png", name)

    private val contact = AskContact("c-1", "Ada Lovelace", listOf("+44 1", "+44 2"), listOf("12 St James's Square"))
    private val place = AskPlace("Analytical Engine", 51.5074, -0.1278)
    private val credential = AskCredential("user-1", "Ada", "ada@example.com", "token", "code")

    private val requests: List<AskRequest> = listOf(
        AskRequest.Share("text", "https://example.com", listOf(file(), file("b.png"))),
        AskRequest.Share(null, null, emptyList()),
        AskRequest.Browse("https://example.com"),
        AskRequest.PickMedia(5),
        AskRequest.PickMedia(0xffff_ffffL),
        AskRequest.TakePhoto,
        AskRequest.PickFile(true),
        AskRequest.PickFile(false),
        AskRequest.Scan,
        AskRequest.ComposeMail(listOf("a@b.c", "d@e.f"), "Subject", "Body"),
        AskRequest.ComposeMail(emptyList(), null, null),
        AskRequest.ComposeMessage(listOf("+15555550100"), "Hello"),
        AskRequest.ComposeMessage(emptyList(), null),
        AskRequest.PickContact,
        AskRequest.ShowContact(contact),
        AskRequest.AddEvent("Launch", LocalDateTime.of(2026, 12, 31, 9, 30), LocalDateTime.of(2027, 1, 1, 10, 0), "Notes"),
        AskRequest.AddEvent("Empty", LocalDateTime.of(2026, 1, 1, 0, 0), LocalDateTime.of(2026, 1, 1, 1, 0), null),
        AskRequest.Preview(listOf(file())),
        AskRequest.Preview(emptyList()),
        AskRequest.SignIn("nonce-1"),
        AskRequest.AddPass(file("pass.pkpass")),
        AskRequest.Define("serendipity"),
        AskRequest.CurrentLocation,
        AskRequest.EditVideo(file("clip.mov")),
        AskRequest.ShowPlace(place),
        AskRequest.LookAround(place),
    )

    private val answers: List<AskAnswer> = listOf(
        AskAnswer.Nothing,
        AskAnswer.Files(listOf(file(), file("b.png"))),
        AskAnswer.Files(emptyList()),
        AskAnswer.File(file("only.png")),
        AskAnswer.Contact(contact),
        AskAnswer.Place(place),
        AskAnswer.Credential(credential),
        AskAnswer.Credential(AskCredential("user-2", null, "a@b.c", null, null)),
        AskAnswer.Cancelled,
        AskAnswer.Refused(Refusal.Denied),
        AskAnswer.Refused(Refusal.Unavailable),
        AskAnswer.Refused(Refusal.Failed),
    )

    @Test
    fun everyRequestSurvivesTheTrip() {
        for (request in requests) {
            assertEquals(request, AskWire.readRequest(AskWire.writeRequest(request)))
        }
    }

    @Test
    fun everyAnswerSurvivesTheTrip() {
        for (answer in answers) {
            assertEquals(answer, AskWire.readAnswer(AskWire.writeAnswer(answer)))
        }
    }

    @Test
    fun theBytesAreThoseOfTheProtocol() {
        assertArrayEquals(bytes(3), AskWire.writeRequest(AskRequest.TakePhoto))
        assertArrayEquals(bytes(1, 1, 'a'.code), AskWire.writeRequest(AskRequest.Browse("a")))
        assertArrayEquals(bytes(2, 5), AskWire.writeRequest(AskRequest.PickMedia(5)))
        assertArrayEquals(bytes(4, 1), AskWire.writeRequest(AskRequest.PickFile(true)))
        assertArrayEquals(bytes(0, 0, 0, 0), AskWire.writeRequest(AskRequest.Share(null, null, emptyList())))
        assertArrayEquals(
            bytes(
                10, 1, 'T'.code, 0xea, 0x0f, 12, 31, 9, 30, 0xeb, 0x0f, 1, 1, 10, 0, 0,
            ),
            AskWire.writeRequest(
                AskRequest.AddEvent(
                    "T",
                    LocalDateTime.of(2026, 12, 31, 9, 30),
                    LocalDateTime.of(2027, 1, 1, 10, 0),
                    null,
                ),
            ),
        )
        assertArrayEquals(bytes(0), AskWire.writeAnswer(AskAnswer.Nothing))
        assertArrayEquals(bytes(5), AskWire.writeAnswer(AskAnswer.Cancelled))
        assertArrayEquals(bytes(6, 2), AskWire.writeAnswer(AskAnswer.Refused(Refusal.Failed)))
        assertArrayEquals(bytes(2, 1, 'c'.code, 0, 0, 0), AskWire.writeAnswer(AskAnswer.Contact(AskContact("c", "", emptyList(), emptyList()))))
    }

    @Test
    fun anAnsweredEventCarriesItsAskNodeAndAnswer() {
        val event = Event.Answered(7, AskAnswer.Refused(Refusal.Unavailable))
        assertArrayEquals(bytes(1, 30, 7, 6, 1), event.bytes())
        val file = AskFile("/cache/ferrux/1", "image/png", "a.png")
        assertArrayEquals(
            bytes(1, 30, 7, 7, *text("/cache/ferrux/1"), *text("image/png"), *text("a.png")),
            Event.Answered(7, AskAnswer.File(file)).bytes(),
        )
    }

    @Test
    fun aBatchCarriesTheRequestPropertyAndClearsIt() {
        val browse = AskWire.writeRequest(AskRequest.Browse("hi")).map { it.toInt() and 0xff }.toIntArray()
        val create = bytes(1, 1, 2, 0, 1, 60, 1, 1, 50, *browse)
        val node = Batch.read(create).ops.single() as Op.Create
        assertEquals(Kind.Ask, node.kind)
        assertEquals(AskRequest.Browse("hi"), node.props.request)

        val set = Batch.read(bytes(1, 2, 1, 1, 1, 50, *browse)).ops.single() as Op.Set
        assertEquals(AskRequest.Browse("hi"), set.change(Props()).request)
        val clear = Batch.read(bytes(1, 3, 1, 2, 1, 50)).ops.single() as Op.Set
        assertNull(clear.change(Props(request = AskRequest.Browse("hi"))).request)
    }

    @Test
    fun refusesEveryCutShortOrOverlongMessage() {
        for (request in requests) {
            val encoded = AskWire.writeRequest(request)
            for (length in encoded.indices) refusesRequest(encoded.copyOf(length))
            refusesRequest(encoded + 0)
        }
        for (answer in answers) {
            val encoded = AskWire.writeAnswer(answer)
            for (length in encoded.indices) refusesAnswer(encoded.copyOf(length))
            refusesAnswer(encoded + 0)
        }
    }

    @Test
    fun refusesWhatTheProtocolDoesNotHave() {
        refusesRequest(bytes(19))
        refusesRequest(bytes(255))
        refusesRequest(bytes(2, 0))
        refusesRequest(bytes(2, 0x80, 0x80, 0x80, 0x80, 0x10))
        refusesRequest(bytes(4, 2))
        refusesRequest(bytes(10, 1, 'T'.code, 0xea, 0x0f, 12, 31, 9, 30, 0xea, 0x0f, 12, 31, 9, 30, 0))
        refusesRequest(bytes(10, 1, 'T'.code, 0xea, 0x0f, 2, 30, 9, 30, 0xeb, 0x0f, 1, 1, 10, 0, 0))
        refusesRequest(bytes(17, 0, *double(91.0), *double(0.0)))
        refusesRequest(bytes(17, 0, *double(90.0), *double(181.0)))
        refusesRequest(bytes(0, 2, 0))
        refusesAnswer(bytes(8))
        refusesAnswer(bytes(6, 3))
        refusesAnswer(bytes(3, 0, *double(91.0), *double(0.0)))
    }

    private fun refusesRequest(bytes: ByteArray) {
        assertThrows(WireError::class.java) { AskWire.readRequest(bytes) }
    }

    private fun refusesAnswer(bytes: ByteArray) {
        assertThrows(WireError::class.java) { AskWire.readAnswer(bytes) }
    }

    private fun bytes(vararg values: Int) = ByteArray(values.size) { values[it].toByte() }

    private fun text(value: String): IntArray {
        val encoded = value.toByteArray()
        return intArrayOf(encoded.size) + encoded.map { it.toInt() and 0xff }
    }

    private fun double(value: Double): IntArray =
        ByteBuffer.allocate(Double.SIZE_BYTES).order(ByteOrder.LITTLE_ENDIAN).putDouble(value).array()
            .map { it.toInt() and 0xff }.toIntArray()
}
