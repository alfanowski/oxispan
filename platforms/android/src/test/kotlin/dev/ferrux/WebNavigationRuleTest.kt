package dev.ferrux

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class WebNavigationRuleTest {
    private data class Case(
        val name: String,
        val addressHost: String?,
        val hosts: List<String>,
        val scheme: String?,
        val host: String?,
        val frame: WebFrame,
        val isLink: Boolean,
        val expected: WebDecision,
    )

    @Test
    fun navigationRule() {
        val cases = listOf(
            Case(
                "the first load of the address host stays inside",
                "example.com",
                emptyList(),
                "https",
                "example.com",
                WebFrame.Main,
                false,
                WebDecision.Allow,
            ),
            Case(
                "an additional host stays inside",
                "example.com",
                listOf("docs.example.com"),
                "https",
                "docs.example.com",
                WebFrame.Main,
                false,
                WebDecision.Allow,
            ),
            Case(
                "a host with an underscore stays inside",
                "my_site.example",
                emptyList(),
                "https",
                "my_site.example",
                WebFrame.Main,
                true,
                WebDecision.Allow,
            ),
            Case(
                "a sub-frame of an outside host stays inside",
                "example.com",
                emptyList(),
                "https",
                "ads.example",
                WebFrame.Subframe,
                true,
                WebDecision.Allow,
            ),
            Case(
                "an outside link in the main frame opens in the browser",
                "example.com",
                emptyList(),
                "https",
                "other.example",
                WebFrame.Main,
                true,
                WebDecision.OpenInBrowser,
            ),
            Case(
                "an outside http link too",
                "example.com",
                emptyList(),
                "http",
                "other.example",
                WebFrame.Main,
                true,
                WebDecision.OpenInBrowser,
            ),
            Case(
                "a scripted outside navigation is cancelled",
                "example.com",
                emptyList(),
                "https",
                "other.example",
                WebFrame.Main,
                false,
                WebDecision.Cancel,
            ),
            Case(
                "an outside link with another scheme is cancelled",
                "example.com",
                emptyList(),
                "mailto",
                null,
                WebFrame.Main,
                true,
                WebDecision.Cancel,
            ),
            Case(
                "a redirect of a followed outside link opens in the browser",
                "example.com",
                emptyList(),
                "https",
                "other.example",
                WebFrame.Main,
                true,
                WebDecision.OpenInBrowser,
            ),
            Case(
                "a redirect of a scripted navigation is cancelled",
                "example.com",
                emptyList(),
                "https",
                "other.example",
                WebFrame.Main,
                false,
                WebDecision.Cancel,
            ),
            Case(
                "a missing scheme is cancelled",
                "example.com",
                emptyList(),
                null,
                "example.com",
                WebFrame.Main,
                true,
                WebDecision.Cancel,
            ),
            Case(
                "an http address without a host is cancelled",
                "example.com",
                emptyList(),
                "http",
                null,
                WebFrame.Main,
                true,
                WebDecision.Cancel,
            ),
            Case(
                "a blank host is cancelled",
                "example.com",
                emptyList(),
                "https",
                " ",
                WebFrame.Main,
                true,
                WebDecision.Cancel,
            ),
            Case(
                "a sub-frame with another scheme stays inside",
                "example.com",
                emptyList(),
                "about",
                null,
                WebFrame.Subframe,
                false,
                WebDecision.Allow,
            ),
            Case(
                "host names are compared without case",
                "Example.COM",
                emptyList(),
                "https",
                "example.com",
                WebFrame.Main,
                false,
                WebDecision.Allow,
            ),
        )
        for (case in cases) {
            val rule = WebNavigationRule(case.addressHost, case.hosts)
            assertEquals(case.name, case.expected, rule.decide(case.scheme, case.host, case.frame, case.isLink))
        }
    }

    @Test
    fun addressRedirects() {
        class Step(
            val begin: Boolean = false,
            val settle: Boolean = false,
            val scheme: String? = "https",
            val host: String? = "example.com",
            val isLink: Boolean = false,
            val isRedirect: Boolean = false,
            val expected: WebDecision? = null,
        )

        val cases = listOf(
            Triple("a redirect of the address joins the host it ends on", "example.com", emptyList<String>()) to listOf(
                Step(begin = true),
                Step(host = "www.example.com", isRedirect = true, expected = WebDecision.Allow),
                Step(settle = true),
                Step(host = "www.example.com", isLink = true, expected = WebDecision.Allow),
            ),
            Triple("a redirect chain keeps only the host it ends on", "example.com", emptyList<String>()) to listOf(
                Step(begin = true),
                Step(host = "example.net", isRedirect = true, expected = WebDecision.Allow),
                Step(host = "www.example.com", isRedirect = true, expected = WebDecision.Allow),
                Step(settle = true),
                Step(host = "example.net", isLink = true, expected = WebDecision.OpenInBrowser),
                Step(host = "www.example.com", isLink = true, expected = WebDecision.Allow),
            ),
            Triple("a redirect to another scheme is cancelled", "example.com", emptyList<String>()) to listOf(
                Step(begin = true),
                Step(scheme = "ftp", host = "example.com", isRedirect = true, expected = WebDecision.Cancel),
            ),
            Triple("a script during the address load is judged as ordinary", "example.com", emptyList<String>()) to listOf(
                Step(begin = true),
                Step(host = "other.example", expected = WebDecision.Cancel),
                Step(settle = true),
                Step(host = "other.example", isLink = true, expected = WebDecision.OpenInBrowser),
            ),
            Triple("a form during the address load is judged as ordinary", "example.com", emptyList<String>()) to listOf(
                Step(begin = true),
                Step(host = "other.example", expected = WebDecision.Cancel),
            ),
            Triple("an inside script during the address load ends redirect trust", "example.com", emptyList<String>()) to listOf(
                Step(begin = true),
                Step(host = "example.com", expected = WebDecision.Allow),
                Step(host = "other.example", isRedirect = true, expected = WebDecision.Cancel),
            ),
            Triple("a redirect of a followed link keeps the link", "example.com", emptyList<String>()) to listOf(
                Step(begin = true),
                Step(host = "other.example", isLink = true, expected = WebDecision.OpenInBrowser),
                Step(host = "elsewhere.example", isLink = true, isRedirect = true, expected = WebDecision.OpenInBrowser),
            ),
            Triple("an outside link followed during the address load opens in the browser", "example.com", emptyList<String>()) to listOf(
                Step(begin = true),
                Step(host = "other.example", isLink = true, expected = WebDecision.OpenInBrowser),
            ),
            Triple("an outside script after the address load is cancelled", "example.com", emptyList<String>()) to listOf(
                Step(begin = true),
                Step(settle = true),
                Step(host = "other.example", expected = WebDecision.Cancel),
            ),
            Triple("a redirect after the address load is cancelled outside", "example.com", emptyList<String>()) to listOf(
                Step(begin = true),
                Step(settle = true),
                Step(host = "other.example", isRedirect = true, expected = WebDecision.Cancel),
            ),
        )
        for ((setup, steps) in cases) {
            val (name, addressHost, hosts) = setup
            val rule = WebNavigationRule(addressHost, hosts)
            for (step in steps) {
                when {
                    step.begin -> rule.loadAddress()
                    step.settle -> rule.settle()
                    else -> assertEquals(
                        name,
                        step.expected,
                        rule.decide(
                            step.scheme,
                            step.host,
                            WebFrame.Main,
                            step.isLink,
                            step.isRedirect,
                        ),
                    )
                }
            }
        }
    }

    @Test
    fun commitEndsTheAddressRedirectTrust() {
        val rule = WebNavigationRule("example.com", emptyList())
        rule.loadAddress()
        assertEquals(
            WebDecision.Allow,
            rule.decide("https", "www.example.com", WebFrame.Main, isLink = false, isRedirect = true),
        )
        rule.settle()
        assertEquals(
            WebDecision.Cancel,
            rule.decide("https", "other.example", WebFrame.Main, isLink = false, isRedirect = true),
        )
        assertEquals(
            WebDecision.Allow,
            rule.decide("https", "www.example.com", WebFrame.Main, isLink = true),
        )
        assertEquals(
            WebDecision.Cancel,
            rule.decide("https", "other.example", WebFrame.Main, isLink = false),
        )
    }

    @Test
    fun hostsChangeWhileLoading() {
        val rule = WebNavigationRule("example.com", emptyList())
        assertFalse(rule.isLoadingAddress)
        rule.loadAddress()
        assertTrue(rule.isLoadingAddress)
        rule.setHosts(listOf("docs.example.com"))
        assertTrue(rule.isLoadingAddress)
        assertEquals(WebDecision.Allow, rule.decide("https", "redirect.example", WebFrame.Main, false, isRedirect = true))
        rule.settle()
        assertFalse(rule.isLoadingAddress)
        assertEquals(WebDecision.Allow, rule.decide("https", "redirect.example", WebFrame.Main, true))
        assertEquals(WebDecision.Cancel, rule.decide("https", "other.example", WebFrame.Main, false))
        assertEquals(WebDecision.Allow, rule.decide("https", "docs.example.com", WebFrame.Main, true))
    }

    @Test
    fun newAddressForgetsTheHostTheOldOneReached() {
        val rule = WebNavigationRule("example.com", emptyList())
        rule.loadAddress()
        assertEquals(WebDecision.Allow, rule.decide("https", "redirect.example", WebFrame.Main, false, isRedirect = true))
        rule.settle()
        rule.setAddress("example.org")
        assertEquals(WebDecision.OpenInBrowser, rule.decide("https", "redirect.example", WebFrame.Main, true))
        assertEquals(WebDecision.Allow, rule.decide("https", "example.org", WebFrame.Main, false))
    }

    @Test
    fun onlyHttpAddressesWithAHostCanLoad() {
        assertTrue(WebNavigationRule.isWebAddress("https", "example.com"))
        assertTrue(WebNavigationRule.isWebAddress("http", "example.com"))
        assertTrue(WebNavigationRule.isWebAddress("HTTP", "my_site.example"))
        assertFalse(WebNavigationRule.isWebAddress(null, "example.com"))
        assertFalse(WebNavigationRule.isWebAddress("https", null))
        assertFalse(WebNavigationRule.isWebAddress("https", ""))
        assertFalse(WebNavigationRule.isWebAddress("https", " "))
        assertFalse(WebNavigationRule.isWebAddress("file", null))
        assertFalse(WebNavigationRule.isWebAddress("mailto", null))
    }
}
