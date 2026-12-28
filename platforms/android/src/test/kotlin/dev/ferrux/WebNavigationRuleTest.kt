package dev.ferrux

import java.net.URL
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class WebNavigationRuleTest {
    private fun page(url: String): WebPage {
        val parsed = URL(url)
        return WebPage(
            parsed.protocol,
            parsed.host.takeIf { it.isNotEmpty() },
            parsed.port,
            parsed.path.orEmpty(),
            parsed.query,
        )
    }

    /** The user follows a link to [url]. */
    private fun follow(nav: WebNavigation, url: String): WebDecision =
        nav.request(page(url), WebFrame.Main, hasGesture = true, isRedirect = false).decision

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
    fun addressWithTwoRedirects() {
        val nav = WebNavigation("example.com", emptyList())
        nav.start(page("https://example.com/"), own = true)
        assertTrue(nav.isLoadingAddress)
        assertEquals(
            WebStart(WebDecision.Allow, own = true, ownEnded = false),
            nav.started(page("https://example.com/")),
        )
        assertEquals(
            WebRequest(WebDecision.Allow, ownEnded = false),
            nav.request(page("https://first.example/"), WebFrame.Main, hasGesture = false, isRedirect = true),
        )
        assertEquals(
            WebStart(WebDecision.Allow, own = true, ownEnded = false),
            nav.started(page("https://first.example/")),
        )
        assertEquals(
            WebRequest(WebDecision.Allow, ownEnded = false),
            nav.request(page("https://final.example/"), WebFrame.Main, hasGesture = false, isRedirect = true),
        )
        assertEquals(
            WebStart(WebDecision.Allow, own = true, ownEnded = false),
            nav.started(page("https://final.example/")),
        )
        nav.commit(page("https://final.example/"))
        assertFalse(nav.isLoadingAddress)
        assertEquals(WebFinish(ended = true, own = true), nav.finished(page("https://final.example/")))

        assertEquals(
            WebDecision.OpenInBrowser,
            nav.request(page("https://first.example/"), WebFrame.Main, hasGesture = true, isRedirect = false).decision,
        )
        assertEquals(
            WebDecision.Allow,
            nav.request(page("https://final.example/"), WebFrame.Main, hasGesture = true, isRedirect = false).decision,
        )
        assertEquals(
            WebDecision.Allow,
            nav.request(page("https://example.com/"), WebFrame.Main, hasGesture = false, isRedirect = false).decision,
        )
    }

    @Test
    fun oldPageScriptBeforeAddressAnswersAndItsRedirect() {
        val nav = WebNavigation("example.com", emptyList())
        nav.start(page("https://example.com/"), own = true)
        val script = nav.request(
            page("https://example.com/scripted"),
            WebFrame.Main,
            hasGesture = false,
            isRedirect = false,
        )
        assertEquals(WebRequest(WebDecision.Allow, ownEnded = true), script)
        assertFalse(nav.isLoadingAddress)
        assertEquals(
            WebStart(WebDecision.Allow, own = false, ownEnded = false),
            nav.started(page("https://example.com/scripted")),
        )
        val redirect = nav.request(
            page("https://outside.example/"),
            WebFrame.Main,
            hasGesture = false,
            isRedirect = true,
        )
        assertEquals(WebRequest(WebDecision.Cancel, ownEnded = false), redirect)
    }

    @Test
    fun oldPageScriptToOutsideBeforeAddressAnswersIsCancelled() {
        val nav = WebNavigation("example.com", emptyList())
        nav.start(page("https://example.com/"), own = true)
        val script = nav.request(
            page("https://outside.example/"),
            WebFrame.Main,
            hasGesture = false,
            isRedirect = false,
        )
        assertEquals(WebRequest(WebDecision.Cancel, ownEnded = true), script)
        assertFalse(nav.isLoadingAddress)
    }

    @Test
    fun scriptDuringTheLoad() {
        val nav = WebNavigation("example.com", emptyList())
        nav.start(page("https://example.com/"), own = true)
        assertEquals(
            WebStart(WebDecision.Allow, own = true, ownEnded = false),
            nav.started(page("https://example.com/")),
        )
        val script = nav.request(
            page("https://outside.example/"),
            WebFrame.Main,
            hasGesture = false,
            isRedirect = false,
        )
        assertEquals(WebRequest(WebDecision.Cancel, ownEnded = true), script)
        assertFalse(nav.isLoadingAddress)
        val redirect = nav.request(
            page("https://elsewhere.example/"),
            WebFrame.Main,
            hasGesture = false,
            isRedirect = true,
        )
        assertEquals(WebRequest(WebDecision.Cancel, ownEnded = false), redirect)
    }

    @Test
    fun scriptInsideDuringTheLoadEndsAddressTrust() {
        val nav = WebNavigation("example.com", emptyList())
        nav.start(page("https://example.com/"), own = true)
        assertEquals(
            WebStart(WebDecision.Allow, own = true, ownEnded = false),
            nav.started(page("https://example.com/")),
        )
        val script = nav.request(
            page("https://example.com/scripted"),
            WebFrame.Main,
            hasGesture = false,
            isRedirect = false,
        )
        assertEquals(WebRequest(WebDecision.Allow, ownEnded = true), script)
        assertFalse(nav.isLoadingAddress)
        val redirect = nav.request(
            page("https://outside.example/"),
            WebFrame.Main,
            hasGesture = false,
            isRedirect = true,
        )
        assertEquals(WebRequest(WebDecision.Cancel, ownEnded = false), redirect)
    }

    @Test
    fun formPostWithoutAnOverrideIsJudgedAtTheStart() {
        val nav = WebNavigation("example.com", emptyList())
        nav.start(page("https://example.com/"), own = true)
        assertEquals(
            WebStart(WebDecision.Allow, own = true, ownEnded = false),
            nav.started(page("https://example.com/")),
        )
        val form = nav.started(page("https://outside.example/form"))
        assertEquals(WebStart(WebDecision.Cancel, own = false, ownEnded = true), form)
        assertFalse(nav.isLoadingAddress)
    }

    @Test
    fun formPostInsideItsRedirectIsCancelled() {
        val nav = WebNavigation("example.com", emptyList())
        nav.start(page("https://example.com/"), own = true)
        assertEquals(
            WebStart(WebDecision.Allow, own = true, ownEnded = false),
            nav.started(page("https://example.com/")),
        )
        val form = nav.started(page("https://example.com/form"))
        assertEquals(WebStart(WebDecision.Allow, own = false, ownEnded = true), form)
        assertFalse(nav.isLoadingAddress)
        val redirect = nav.request(
            page("https://outside.example/"),
            WebFrame.Main,
            hasGesture = false,
            isRedirect = true,
        )
        assertEquals(WebRequest(WebDecision.Cancel, ownEnded = false), redirect)
    }

    @Test
    fun linkTappedBeforeTheFirstLoadEnded() {
        val nav = WebNavigation("example.com", emptyList())
        nav.start(page("https://example.com/"), own = true)
        assertEquals(
            WebStart(WebDecision.Allow, own = true, ownEnded = false),
            nav.started(page("https://example.com/")),
        )
        val tapped = nav.request(
            page("https://outside.example/"),
            WebFrame.Main,
            hasGesture = true,
            isRedirect = false,
        )
        assertEquals(WebRequest(WebDecision.OpenInBrowser, ownEnded = true), tapped)
        assertFalse(nav.isLoadingAddress)
    }

    @Test
    fun insideLinkTappedBeforeTheFirstLoadEndedKeepsItsLinkNature() {
        val nav = WebNavigation("example.com", emptyList())
        nav.start(page("https://example.com/"), own = true)
        assertEquals(
            WebStart(WebDecision.Allow, own = true, ownEnded = false),
            nav.started(page("https://example.com/")),
        )
        val tapped = nav.request(
            page("https://example.com/next"),
            WebFrame.Main,
            hasGesture = true,
            isRedirect = false,
        )
        assertEquals(WebRequest(WebDecision.Allow, ownEnded = true), tapped)
        assertFalse(nav.isLoadingAddress)
        assertEquals(
            WebStart(WebDecision.Allow, own = false, ownEnded = false),
            nav.started(page("https://example.com/next")),
        )
        val redirect = nav.request(
            page("https://outside.example/"),
            WebFrame.Main,
            hasGesture = false,
            isRedirect = true,
        )
        assertEquals(WebRequest(WebDecision.OpenInBrowser, ownEnded = false), redirect)
    }

    @Test
    fun backIsAnOrdinaryNonLinkNavigation() {
        val nav = WebNavigation("example.com", listOf("docs.example.com"))
        nav.start(page("https://example.com/"), own = true)
        nav.started(page("https://example.com/"))
        nav.commit(page("https://example.com/"))
        nav.finished(page("https://example.com/"))
        val next = nav.request(
            page("https://docs.example.com/"),
            WebFrame.Main,
            hasGesture = true,
            isRedirect = false,
        )
        assertEquals(WebRequest(WebDecision.Allow, ownEnded = false), next)
        nav.started(page("https://docs.example.com/"))
        nav.commit(page("https://docs.example.com/"))
        nav.finished(page("https://docs.example.com/"))

        val back = nav.started(page("https://example.com/"))
        assertEquals(WebStart(WebDecision.Allow, own = false, ownEnded = false), back)
        val redirect = nav.request(
            page("https://outside.example/"),
            WebFrame.Main,
            hasGesture = false,
            isRedirect = true,
        )
        assertEquals(WebRequest(WebDecision.Cancel, ownEnded = false), redirect)
    }

    @Test
    fun backDuringAnAddressLoadLeavesThatLoad() {
        val nav = WebNavigation("example.com", emptyList())
        nav.start(page("https://example.com/"), own = true)
        assertEquals(
            WebStart(WebDecision.Allow, own = true, ownEnded = false),
            nav.started(page("https://example.com/")),
        )
        val back = nav.started(page("https://example.com/previous"))
        assertEquals(WebStart(WebDecision.Allow, own = false, ownEnded = true), back)
        assertFalse(nav.isLoadingAddress)
    }

    @Test
    fun rotationInTheMiddle() {
        val nav = WebNavigation("example.com", emptyList())
        nav.start(page("https://example.com/"), own = true)
        assertEquals(
            WebStart(WebDecision.Allow, own = true, ownEnded = false),
            nav.started(page("https://example.com/")),
        )
        assertEquals(
            WebRequest(WebDecision.Allow, ownEnded = false),
            nav.request(page("https://hop.example/"), WebFrame.Main, hasGesture = false, isRedirect = true),
        )
        nav.detach()
        assertEquals(
            WebRequest(WebDecision.Cancel, ownEnded = false),
            nav.request(page("https://stray.example/"), WebFrame.Main, hasGesture = false, isRedirect = true),
        )
        nav.start(page("https://example.com/"), own = true)
        assertEquals(
            WebRequest(WebDecision.Allow, ownEnded = false),
            nav.request(page("https://hop.example/"), WebFrame.Main, hasGesture = false, isRedirect = true),
        )
        assertEquals(
            WebStart(WebDecision.Allow, own = true, ownEnded = false),
            nav.started(page("https://hop.example/")),
        )
        nav.commit(page("https://hop.example/"))
        assertFalse(nav.isLoadingAddress)
        assertEquals(WebFinish(ended = true, own = true), nav.finished(page("https://hop.example/")))
        assertEquals(
            WebDecision.Allow,
            nav.request(page("https://hop.example/"), WebFrame.Main, hasGesture = true, isRedirect = false).decision,
        )
    }

    @Test
    fun commitThenRedirect() {
        val nav = WebNavigation("example.com", emptyList())
        nav.start(page("https://example.com/"), own = true)
        nav.started(page("https://example.com/"))
        assertEquals(
            WebRequest(WebDecision.Allow, ownEnded = false),
            nav.request(page("https://hop.example/"), WebFrame.Main, hasGesture = false, isRedirect = true),
        )
        assertEquals(
            WebStart(WebDecision.Allow, own = true, ownEnded = false),
            nav.started(page("https://hop.example/")),
        )
        nav.commit(page("https://hop.example/"))
        assertFalse(nav.isLoadingAddress)
        val late = nav.request(
            page("https://outside.example/"),
            WebFrame.Main,
            hasGesture = false,
            isRedirect = true,
        )
        assertEquals(WebRequest(WebDecision.Cancel, ownEnded = false), late)
        assertEquals(WebFinish(ended = true, own = true), nav.finished(page("https://hop.example/")))
    }

    @Test
    fun redirectWithoutAPendingNavigationIsJudgedOrdinary() {
        val nav = WebNavigation("example.com", emptyList())
        assertEquals(
            WebRequest(WebDecision.Cancel, ownEnded = false),
            nav.request(page("https://outside.example/"), WebFrame.Main, hasGesture = false, isRedirect = true),
        )
        assertEquals(
            WebRequest(WebDecision.Allow, ownEnded = false),
            nav.request(page("https://example.com/"), WebFrame.Main, hasGesture = false, isRedirect = true),
        )
    }

    @Test
    fun aRedirectToAnotherSchemeIsCancelled() {
        val nav = WebNavigation("example.com", emptyList())
        nav.start(page("https://example.com/"), own = true)
        nav.started(page("https://example.com/"))
        val ftp = nav.request(
            WebPage("ftp", "example.com", -1, "/", null),
            WebFrame.Main,
            hasGesture = false,
            isRedirect = true,
        )
        assertEquals(WebRequest(WebDecision.Cancel, ownEnded = true), ftp)
        assertFalse(nav.isLoadingAddress)
    }

    @Test
    fun repeatedStartOfTheAddressRefusesOwnTrust() {
        val nav = WebNavigation("example.com", emptyList())
        nav.start(page("https://example.com/"), own = true)
        assertEquals(
            WebStart(WebDecision.Allow, own = true, ownEnded = false),
            nav.started(page("https://example.com/")),
        )
        assertEquals(
            WebStart(WebDecision.Allow, own = false, ownEnded = true),
            nav.started(page("https://example.com/")),
        )
        assertFalse(nav.isLoadingAddress)
        assertEquals(
            WebRequest(WebDecision.Cancel, ownEnded = false),
            nav.request(page("https://outside.example/"), WebFrame.Main, hasGesture = false, isRedirect = true),
        )
    }

    @Test
    fun aHostReachedBeforeARotationIsForgotten() {
        val nav = WebNavigation("example.com", emptyList())
        nav.start(page("https://example.com/"), own = true)
        nav.started(page("https://example.com/"))
        nav.request(page("https://hop.example/"), WebFrame.Main, hasGesture = false, isRedirect = true)
        nav.detach()
        assertFalse(nav.isLoadingAddress)

        nav.start(page("https://example.com/"), own = true)
        nav.started(page("https://example.com/"))
        nav.commit(page("https://example.com/"))
        nav.finished(page("https://example.com/"))

        assertEquals(WebDecision.OpenInBrowser, follow(nav, "https://hop.example/"))
    }

    @Test
    fun aRotationResumesWhereTheRedirectLed() {
        val nav = WebNavigation("example.com", emptyList())
        nav.start(page("https://hop.example/"), own = true)
        nav.started(page("https://hop.example/"))
        nav.commit(page("https://hop.example/"))

        assertEquals(WebDecision.Allow, follow(nav, "https://hop.example/"))
    }

    @Test
    fun aFormSentToThePageOfALinkDoesNotInheritTheLink() {
        val nav = WebNavigation("example.com", emptyList())
        assertEquals(WebDecision.Allow, follow(nav, "https://example.com/next"))
        nav.started(page("https://example.com/next"))
        assertEquals(
            WebStart(WebDecision.Allow, own = false, ownEnded = false),
            nav.started(page("https://example.com/next")),
        )
        assertEquals(
            WebDecision.Cancel,
            nav.request(page("https://outside.example/"), WebFrame.Main, hasGesture = false, isRedirect = true).decision,
        )
    }

    @Test
    fun anErrorOfThePageBeforeDoesNotFailTheAddress() {
        val nav = WebNavigation("example.com", emptyList())
        nav.start(page("https://example.com/"), own = true)
        assertEquals(null, nav.failed(loading = true, page("https://old.example/")))
        assertTrue(nav.isLoadingAddress)
        assertEquals(WebError(own = true), nav.failed(loading = true, page("https://example.com/")))
        assertFalse(nav.isLoadingAddress)
    }

    @Test
    fun anErrorOnTheAddressKeepsTheHostItEndedOn() {
        val nav = WebNavigation("example.com", emptyList())
        nav.start(page("https://example.com/"), own = true)
        nav.request(page("https://hop.example/"), WebFrame.Main, hasGesture = false, isRedirect = true)
        assertEquals(WebError(own = true), nav.failed(loading = true, page("https://hop.example/")))
        assertEquals(WebDecision.Allow, follow(nav, "https://hop.example/"))
    }

    @Test
    fun anErrorFromOutsideDoesNotReplaceAShownPage() {
        val nav = WebNavigation("example.com", emptyList())
        assertEquals(null, nav.failed(loading = false, page("https://outside.example/")))
        assertEquals(WebError(own = false), nav.failed(loading = false, page("https://example.com/")))
    }

    @Test
    fun aLateCommitOfAnotherPageEndsNothing() {
        val nav = WebNavigation("example.com", emptyList())
        nav.start(page("https://example.com/"), own = true)
        nav.commit(page("https://old.example/"))
        assertTrue(nav.isLoadingAddress)
        assertEquals(WebFinish(ended = false, own = false), nav.finished(page("https://old.example/")))
        assertTrue(nav.isLoadingAddress)
    }

    @Test
    fun aReloadIsNotTheAddress() {
        val nav = WebNavigation("example.com", emptyList())
        nav.start(page("https://example.com/"), own = true)
        nav.start(page("https://example.com/other"), own = false)
        assertFalse(nav.isLoadingAddress)
        assertEquals(
            WebStart(WebDecision.Allow, own = false, ownEnded = false),
            nav.started(page("https://example.com/other")),
        )
    }

    @Test
    fun aBadCertificateBelongsToThePageLoadingOrShown() {
        val nav = WebNavigation("example.com", emptyList())
        val (loading, shown, frame) =
            listOf("https://example.com/a", "https://example.com/b", "https://ads.example/").map(::page)
        assertTrue(nav.sslBelongsTo(loading, loading, shown))
        assertTrue(nav.sslBelongsTo(shown, loading, shown))
        assertFalse(nav.sslBelongsTo(frame, loading, shown))
        assertFalse(nav.sslBelongsTo(frame, null, null))
    }

    @Test
    fun hostsChangeWhileLoading() {
        val nav = WebNavigation("example.com", emptyList())
        assertFalse(nav.isLoadingAddress)
        nav.start(page("https://example.com/"), own = true)
        assertTrue(nav.isLoadingAddress)
        nav.setHosts(listOf("docs.example.com"))
        assertTrue(nav.isLoadingAddress)
        assertEquals(
            WebDecision.Allow,
            nav.request(page("https://redirect.example/"), WebFrame.Main, false, isRedirect = true).decision,
        )
        nav.commit(page("https://redirect.example/"))
        assertFalse(nav.isLoadingAddress)
        assertEquals(
            WebDecision.Allow,
            nav.request(page("https://redirect.example/"), WebFrame.Main, true, isRedirect = false).decision,
        )
        assertEquals(
            WebDecision.Cancel,
            nav.request(page("https://other.example/"), WebFrame.Main, false, isRedirect = false).decision,
        )
        assertEquals(
            WebDecision.Allow,
            nav.request(page("https://docs.example.com/"), WebFrame.Main, true, isRedirect = false).decision,
        )
    }

    @Test
    fun newAddressForgetsTheHostTheOldOneReached() {
        val nav = WebNavigation("example.com", emptyList())
        nav.start(page("https://example.com/"), own = true)
        assertEquals(
            WebDecision.Allow,
            nav.request(page("https://redirect.example/"), WebFrame.Main, false, isRedirect = true).decision,
        )
        nav.commit(page("https://redirect.example/"))
        nav.finished(page("https://redirect.example/"))
        nav.setAddress("example.org")
        assertEquals(
            WebDecision.OpenInBrowser,
            nav.request(page("https://redirect.example/"), WebFrame.Main, true, isRedirect = false).decision,
        )
        assertEquals(
            WebDecision.Allow,
            nav.request(page("https://example.org/"), WebFrame.Main, false, isRedirect = false).decision,
        )
        nav.start(page("https://example.org/"), own = true)
        nav.setAddress("example.net")
        assertFalse(nav.isLoadingAddress)
    }

    @Test
    fun onlyHttpAddressesWithAHostCanLoad() {
        assertTrue(WebNavigation.isWebAddress("https", "example.com"))
        assertTrue(WebNavigation.isWebAddress("http", "example.com"))
        assertTrue(WebNavigation.isWebAddress("HTTP", "my_site.example"))
        assertFalse(WebNavigation.isWebAddress(null, "example.com"))
        assertFalse(WebNavigation.isWebAddress("https", null))
        assertFalse(WebNavigation.isWebAddress("https", ""))
        assertFalse(WebNavigation.isWebAddress("https", " "))
        assertFalse(WebNavigation.isWebAddress("file", null))
        assertFalse(WebNavigation.isWebAddress("mailto", null))
    }
}
