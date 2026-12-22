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
    private val place = AskPlace("Analytical Engine", Coordinate(51.5074, -0.1278))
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
    fun readsEveryRequest() {
        for (request in requests) {
            assertEquals(request, readRequest(requestBytes(request)))
        }
    }

    @Test
    fun writesEveryAnswer() {
        for (answer in answers) {
            assertArrayEquals(bytes(1, 30, 7, *answerBytes(answer)), Event.Answered(7, answer).bytes())
        }
    }

    @Test
    fun theBytesAreThoseOfTheProtocol() {
        assertEquals(AskRequest.TakePhoto, readRequest(intArrayOf(3)))
        assertEquals(AskRequest.Browse("a"), readRequest(intArrayOf(1, 1, 'a'.code)))
        assertEquals(AskRequest.PickMedia(5), readRequest(intArrayOf(2, 5)))
        assertEquals(AskRequest.PickFile(true), readRequest(intArrayOf(4, 1)))
        assertEquals(AskRequest.Share(null, null, emptyList()), readRequest(intArrayOf(0, 0, 0, 0)))
        assertEquals(
            AskRequest.AddEvent(
                "T",
                LocalDateTime.of(2026, 12, 31, 9, 30),
                LocalDateTime.of(2027, 1, 1, 10, 0),
                null,
            ),
            readRequest(intArrayOf(10, 1, 'T'.code, 0xea, 0x0f, 12, 31, 9, 30, 0xeb, 0x0f, 1, 1, 10, 0, 0)),
        )
        assertArrayEquals(bytes(1, 30, 7, 0), Event.Answered(7, AskAnswer.Nothing).bytes())
        assertArrayEquals(bytes(1, 30, 7, 5), Event.Answered(7, AskAnswer.Cancelled).bytes())
        assertArrayEquals(bytes(1, 30, 7, 6, 2), Event.Answered(7, AskAnswer.Refused(Refusal.Failed)).bytes())
        assertArrayEquals(
            bytes(1, 30, 7, 2, 1, 'c'.code, 0, 0, 0),
            Event.Answered(7, AskAnswer.Contact(AskContact("c", "", emptyList(), emptyList()))).bytes(),
        )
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
        val browse = bytes(1, 1, 'h'.code, 'i'.code).map { it.toInt() and 0xff }.toIntArray()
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
            val message = batch(requestBytes(request))
            for (length in message.indices) refusesBatch(message.copyOf(length))
            refusesBatch(message + byteArrayOf(0))
        }
    }

    @Test
    fun refusesWhatTheProtocolDoesNotHave() {
        refusesRequest(intArrayOf(19))
        refusesRequest(intArrayOf(255))
        refusesRequest(intArrayOf(2, 0))
        refusesRequest(intArrayOf(2, 0x80, 0x80, 0x80, 0x80, 0x10))
        refusesRequest(intArrayOf(4, 2))
        refusesRequest(intArrayOf(10, 1, 'T'.code, 0xea, 0x0f, 12, 31, 9, 30, 0xea, 0x0f, 12, 31, 9, 30, 0))
        refusesRequest(intArrayOf(10, 1, 'T'.code, 0xea, 0x0f, 2, 30, 9, 30, 0xeb, 0x0f, 1, 1, 10, 0, 0))
        refusesRequest(intArrayOf(17, 0, *double(91.0), *double(0.0)))
        refusesRequest(intArrayOf(17, 0, *double(90.0), *double(181.0)))
        refusesRequest(intArrayOf(0, 2, 0))
        assertThrows(IllegalArgumentException::class.java) { Coordinate(91.0, 0.0) }
        assertThrows(IllegalArgumentException::class.java) { AskPlace("off", Coordinate(0.0, 181.0)) }
    }

    private fun readRequest(payload: IntArray): AskRequest {
        val node = Batch.read(batch(payload)).ops.single() as Op.Create
        assertEquals(Kind.Ask, node.kind)
        return node.props.request ?: error("the batch carried no request")
    }

    private fun batch(payload: IntArray) = bytes(1, 1, 2, 0, 1, 60, 1, 1, 50, *payload)

    private fun refusesRequest(payload: IntArray) = refusesBatch(batch(payload))

    private fun refusesBatch(message: ByteArray) {
        assertThrows(WireError::class.java) { Batch.read(message) }
    }

    private fun requestBytes(request: AskRequest): IntArray = when (request) {
        is AskRequest.Share -> intArrayOf(0) + optionalText(request.text) + optionalText(request.address) + filesBytes(request.files)
        is AskRequest.Browse -> intArrayOf(1) + text(request.address)
        is AskRequest.PickMedia -> intArrayOf(2) + varint(request.limit)
        AskRequest.TakePhoto -> intArrayOf(3)
        is AskRequest.PickFile -> intArrayOf(4, if (request.multiple) 1 else 0)
        AskRequest.Scan -> intArrayOf(5)
        is AskRequest.ComposeMail ->
            intArrayOf(6) + texts(request.to) + optionalText(request.subject) + optionalText(request.body)
        is AskRequest.ComposeMessage -> intArrayOf(7) + texts(request.to) + optionalText(request.body)
        AskRequest.PickContact -> intArrayOf(8)
        is AskRequest.ShowContact -> intArrayOf(9) + contactBytes(request.contact)
        is AskRequest.AddEvent ->
            intArrayOf(10) + text(request.title) + datetime(request.start) + datetime(request.end) + optionalText(request.notes)
        is AskRequest.Preview -> intArrayOf(11) + filesBytes(request.files)
        is AskRequest.SignIn -> intArrayOf(12) + text(request.nonce)
        is AskRequest.AddPass -> intArrayOf(13) + fileBytes(request.file)
        is AskRequest.Define -> intArrayOf(14) + text(request.term)
        AskRequest.CurrentLocation -> intArrayOf(15)
        is AskRequest.EditVideo -> intArrayOf(16) + fileBytes(request.file)
        is AskRequest.ShowPlace -> intArrayOf(17) + placeBytes(request.place)
        is AskRequest.LookAround -> intArrayOf(18) + placeBytes(request.place)
    }

    private fun answerBytes(answer: AskAnswer): IntArray = when (answer) {
        AskAnswer.Nothing -> intArrayOf(0)
        is AskAnswer.Files -> intArrayOf(1) + filesBytes(answer.files)
        is AskAnswer.Contact -> intArrayOf(2) + contactBytes(answer.contact)
        is AskAnswer.Place -> intArrayOf(3) + placeBytes(answer.place)
        is AskAnswer.Credential -> intArrayOf(4) + credentialBytes(answer.credential)
        AskAnswer.Cancelled -> intArrayOf(5)
        is AskAnswer.Refused -> intArrayOf(6, answer.refusal.tag)
        is AskAnswer.File -> intArrayOf(7) + fileBytes(answer.file)
    }

    private fun optionalText(value: String?): IntArray =
        if (value == null) intArrayOf(0) else intArrayOf(1) + text(value)

    private fun text(value: String): IntArray {
        val encoded = value.encodeToByteArray()
        return intArrayOf(encoded.size) + encoded.map { it.toInt() and 0xff }
    }

    private fun texts(values: List<String>): IntArray =
        varint(values.size.toLong()) + values.flatMap { text(it).toList() }.toIntArray()

    private fun varint(value: Long): IntArray {
        val out = mutableListOf<Int>()
        var rest = value
        while (rest ushr 7 != 0L) {
            out += rest.toInt() and 0x7f or 0x80
            rest = rest ushr 7
        }
        out += rest.toInt()
        return out.toIntArray()
    }

    private fun fileBytes(value: AskFile): IntArray = text(value.path) + text(value.contentType) + text(value.name)

    private fun filesBytes(values: List<AskFile>): IntArray =
        varint(values.size.toLong()) + values.flatMap { fileBytes(it).toList() }.toIntArray()

    private fun contactBytes(value: AskContact): IntArray =
        text(value.identifier) + text(value.name) + texts(value.phoneNumbers) + texts(value.addresses)

    private fun placeBytes(value: AskPlace): IntArray =
        text(value.name) + double(value.coordinate.latitude) + double(value.coordinate.longitude)

    private fun credentialBytes(value: AskCredential): IntArray =
        text(value.identifier) + optionalText(value.name) + optionalText(value.email) +
            optionalText(value.token) + optionalText(value.code)

    private fun datetime(value: LocalDateTime): IntArray =
        varint(value.year.toLong()) +
            intArrayOf(value.monthValue, value.dayOfMonth, value.hour, value.minute)

    private fun bytes(vararg values: Int) = ByteArray(values.size) { values[it].toByte() }

    private fun double(value: Double): IntArray =
        ByteBuffer.allocate(Double.SIZE_BYTES).order(ByteOrder.LITTLE_ENDIAN).putDouble(value).array()
            .map { it.toInt() and 0xff }.toIntArray()
}
