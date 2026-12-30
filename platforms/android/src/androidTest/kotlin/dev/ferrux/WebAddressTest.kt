package dev.ferrux

import android.net.Uri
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
        assertTrue(same("https://example.com/a%2Fb?q=a%26b", "https://example.com/a%2Fb?q=a%26b"))
    }

    @Test
    fun theSamePageSpelledTwoWaysIsOnePage() {
        assertTrue(same("https://example.com", "https://EXAMPLE.com/"))
        assertFalse(same("https://example.com/", "https://example.com/?q="))
    }
}
