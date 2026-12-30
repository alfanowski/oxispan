package dev.oxispan

import android.net.Uri
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/** What the system's own parser makes of an address: only a device has it. */
class WebAddressTest {
    private fun same(first: String, second: String) = pageOf(Uri.parse(first)).same(pageOf(Uri.parse(second)))

    @Test
    fun anEscapeIsPartOfTheAddress() {
        assertFalse(same("https://example.com/a%2Fb", "https://example.com/a/b"))
        assertFalse(same("https://example.com/?q=a%26b", "https://example.com/?q=a&b"))
        assertFalse(same("https://example.com/?q={a}", "https://example.com/?q=%7Ba%7D"))
        assertTrue(same("https://example.com/a%2Fb?q=a%26b", "https://example.com/a%2Fb?q=a%26b"))
    }

    @Test
    fun whatTheWebViewEscapesIsTheSamePage() {
        assertTrue(same("https://example.com/caffè", "https://example.com/caff%C3%A8"))
        assertTrue(same("https://example.com/a b?q=l'è", "https://example.com/a%20b?q=l%27%C3%A8"))
        assertTrue(same("https://example.com/{a}?q={a}", "https://example.com/%7Ba%7D?q={a}"))
    }

    @Test
    fun anAddressWrittenPlainlyStaysTheApps() {
        val nav = WebNavigation(null, emptyList())
        nav.setAddress(pageOf(Uri.parse("https://example.com/caffè")))
        assertEquals(WebEffect.Load("https://example.com/caffè"), nav.start())
        val answered = pageOf(Uri.parse("https://example.com/caff%C3%A8"))
        assertEquals(WebDecision.Allow, nav.started(answered))
        assertTrue(nav.isLoadingAddress)
        assertEquals(WebFinish(null), nav.finished(answered))
        nav.start()
        assertTrue(nav.failed(answered))
    }

    @Test
    fun theSamePageSpelledTwoWaysIsOnePage() {
        assertTrue(same("https://example.com", "https://EXAMPLE.com/"))
        assertFalse(same("https://example.com/", "https://example.com/?q="))
    }
}
