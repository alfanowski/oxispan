package dev.ferrux

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class WebNavigationRuleTest {
    private data class Case(
        val name: String,
        val address: String?,
        val hosts: List<String>,
        val url: String?,
        val frame: WebFrame,
        val isLink: Boolean,
        val expected: WebDecision,
    )

    @Test
    fun navigationRule() {
        val cases = listOf(
            Case(
                "the first load of the address host stays inside",
                "https://example.com",
                emptyList(),
                "https://example.com/",
                WebFrame.Main,
                false,
                WebDecision.Allow,
            ),
            Case(
                "an additional host stays inside",
                "https://example.com",
                listOf("docs.example.com"),
                "https://docs.example.com/a",
                WebFrame.Main,
                false,
                WebDecision.Allow,
            ),
            Case(
                "a sub-frame of an outside host stays inside",
                "https://example.com",
                emptyList(),
                "https://ads.example/banner",
                WebFrame.Subframe,
                true,
                WebDecision.Allow,
            ),
            Case(
                "an outside link in the main frame opens in the browser",
                "https://example.com",
                emptyList(),
                "https://other.example/a",
                WebFrame.Main,
                true,
                WebDecision.OpenInBrowser,
            ),
            Case(
                "an outside http link too",
                "https://example.com",
                emptyList(),
                "http://other.example/a",
                WebFrame.Main,
                true,
                WebDecision.OpenInBrowser,
            ),
            Case(
                "a scripted outside navigation is cancelled",
                "https://example.com",
                emptyList(),
                "https://other.example/a",
                WebFrame.Main,
                false,
                WebDecision.Cancel,
            ),
            Case(
                "an outside link with another scheme is cancelled",
                "https://example.com",
                emptyList(),
                "mailto:a@example.com",
                WebFrame.Main,
                true,
                WebDecision.Cancel,
            ),
            Case(
                "inside in a new window loads in the main frame",
                "https://example.com",
                emptyList(),
                "https://example.com/page",
                WebFrame.NewWindow,
                true,
                WebDecision.LoadInMainFrame,
            ),
            Case(
                "an outside link in a new window opens in the browser",
                "https://example.com",
                emptyList(),
                "https://other.example/",
                WebFrame.NewWindow,
                true,
                WebDecision.OpenInBrowser,
            ),
            Case(
                "a scripted outside new window is cancelled",
                "https://example.com",
                emptyList(),
                "https://other.example/",
                WebFrame.NewWindow,
                false,
                WebDecision.Cancel,
            ),
            Case(
                "a redirect of a followed outside link opens in the browser",
                "https://example.com",
                emptyList(),
                "https://other.example/",
                WebFrame.Main,
                true,
                WebDecision.OpenInBrowser,
            ),
            Case(
                "a redirect of a scripted navigation is cancelled",
                "https://example.com",
                emptyList(),
                "https://other.example/",
                WebFrame.Main,
                false,
                WebDecision.Cancel,
            ),
            Case(
                "a missing address is cancelled",
                "https://example.com",
                emptyList(),
                null,
                WebFrame.Main,
                true,
                WebDecision.Cancel,
            ),
            Case(
                "an http address without a host is cancelled",
                "https://example.com",
                emptyList(),
                "http:///path",
                WebFrame.Main,
                true,
                WebDecision.Cancel,
            ),
            Case(
                "a sub-frame with another scheme stays inside",
                "https://example.com",
                emptyList(),
                "about:blank",
                WebFrame.Subframe,
                false,
                WebDecision.Allow,
            ),
            Case(
                "host names are compared without case",
                "https://Example.COM",
                emptyList(),
                "https://example.com/",
                WebFrame.Main,
                false,
                WebDecision.Allow,
            ),
        )
        for (case in cases) {
            val rule = WebNavigationRule(case.address, case.hosts)
            assertEquals(case.name, case.expected, rule.decide(case.url, case.frame, case.isLink))
        }
    }

    @Test
    fun addressRedirects() {
        class Step(val begin: Boolean = false, val settle: Boolean = false, val url: String? = null, val isLink: Boolean = false, val expected: WebDecision? = null)

        val cases = listOf(
            Triple("a redirect of the address joins the host it ends on", "https://example.com", emptyList<String>()) to listOf(
                Step(begin = true),
                Step(url = "https://www.example.com/", expected = WebDecision.Allow),
                Step(settle = true),
                Step(url = "https://www.example.com/next", isLink = true, expected = WebDecision.Allow),
            ),
            Triple("a redirect chain stays inside", "https://example.com", emptyList<String>()) to listOf(
                Step(begin = true),
                Step(url = "https://example.net/", expected = WebDecision.Allow),
                Step(url = "https://www.example.com/", expected = WebDecision.Allow),
                Step(settle = true),
                Step(url = "https://www.example.com/page", expected = WebDecision.Allow),
            ),
            Triple("a redirect to another scheme is cancelled", "https://example.com", emptyList<String>()) to listOf(
                Step(begin = true),
                Step(url = "ftp://example.com/file", expected = WebDecision.Cancel),
            ),
            Triple("an outside link followed during the address load opens in the browser", "https://example.com", emptyList<String>()) to listOf(
                Step(begin = true),
                Step(url = "https://other.example/", isLink = true, expected = WebDecision.OpenInBrowser),
            ),
            Triple("an outside script after the address load is cancelled", "https://example.com", emptyList<String>()) to listOf(
                Step(begin = true),
                Step(settle = true),
                Step(url = "https://other.example/", expected = WebDecision.Cancel),
            ),
        )
        for ((setup, steps) in cases) {
            val (name, address, hosts) = setup
            val rule = WebNavigationRule(address, hosts)
            for (step in steps) {
                when {
                    step.begin -> rule.loadAddress()
                    step.settle -> rule.settle()
                    else -> assertEquals(name, step.expected, rule.decide(step.url, WebFrame.Main, step.isLink))
                }
            }
        }
    }

    @Test
    fun hostsChangeWhileLoading() {
        val rule = WebNavigationRule("https://example.com", emptyList())
        assertFalse(rule.isLoadingAddress)
        rule.loadAddress()
        assertTrue(rule.isLoadingAddress)
        rule.setHosts(listOf("docs.example.com"))
        assertTrue(rule.isLoadingAddress)
        assertEquals(WebDecision.Allow, rule.decide("https://redirect.example/", WebFrame.Main, false))
        rule.settle()
        assertFalse(rule.isLoadingAddress)
        assertEquals(WebDecision.Allow, rule.decide("https://redirect.example/next", WebFrame.Main, true))
        assertEquals(WebDecision.Cancel, rule.decide("https://other.example/", WebFrame.Main, false))
        assertEquals(WebDecision.Allow, rule.decide("https://docs.example.com/a", WebFrame.Main, true))
    }

    @Test
    fun newAddressForgetsTheHostTheOldOneReached() {
        val rule = WebNavigationRule("https://example.com", emptyList())
        rule.loadAddress()
        assertEquals(WebDecision.Allow, rule.decide("https://redirect.example/", WebFrame.Main, false))
        rule.settle()
        rule.setAddress("https://example.org")
        assertEquals(WebDecision.OpenInBrowser, rule.decide("https://redirect.example/", WebFrame.Main, true))
        assertEquals(WebDecision.Allow, rule.decide("https://example.org/", WebFrame.Main, false))
    }

    @Test
    fun onlyHttpAddressesWithAHostCanLoad() {
        assertTrue(WebNavigationRule.isWebAddress("https://example.com"))
        assertTrue(WebNavigationRule.isWebAddress("http://example.com/a"))
        assertFalse(WebNavigationRule.isWebAddress(null))
        assertFalse(WebNavigationRule.isWebAddress(""))
        assertFalse(WebNavigationRule.isWebAddress("http:///path"))
        assertFalse(WebNavigationRule.isWebAddress("file:///etc/passwd"))
        assertFalse(WebNavigationRule.isWebAddress("mailto:a@example.com"))
        assertFalse(WebNavigationRule.isWebAddress("https://example.com/a b"))
    }
}
