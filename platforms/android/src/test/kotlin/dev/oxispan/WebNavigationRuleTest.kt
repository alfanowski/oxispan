package dev.oxispan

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
            url,
        )
    }

    /** The user follows a link to [url]. */
    private fun follow(nav: WebNavigation, url: String): WebDecision =
        nav.request(page(url), WebFrame.Main, hasGesture = true, isRedirect = false)

    /** The app gives [url] as its address, and the machine loads it. */
    private fun open(nav: WebNavigation, url: String): WebEffect {
        nav.setAddress(page(url))
        return nav.start()
    }

    /** A link inside finishes showing [url]. */
    private fun shown(nav: WebNavigation, url: String) {
        assertEquals(WebDecision.Allow, follow(nav, url))
        assertEquals(WebDecision.Allow, nav.started(page(url)))
        nav.commit(page(url))
        assertEquals(WebFinish(url), nav.finished(page(url)))
    }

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
        open(nav, "https://example.com/")
        assertTrue(nav.isLoadingAddress)
        assertEquals(
            WebDecision.Allow,
            nav.started(page("https://example.com/")),
        )
        assertEquals(
            WebDecision.Allow,
            nav.request(page("https://first.example/"), WebFrame.Main, hasGesture = false, isRedirect = true),
        )
        assertEquals(
            WebDecision.Allow,
            nav.started(page("https://first.example/")),
        )
        assertEquals(
            WebDecision.Allow,
            nav.request(page("https://final.example/"), WebFrame.Main, hasGesture = false, isRedirect = true),
        )
        assertEquals(
            WebDecision.Allow,
            nav.started(page("https://final.example/")),
        )
        nav.commit(page("https://final.example/"))
        assertFalse(nav.isLoadingAddress)
        assertEquals(WebFinish(null), nav.finished(page("https://final.example/")))

        assertEquals(
            WebDecision.OpenInBrowser,
            nav.request(page("https://first.example/"), WebFrame.Main, hasGesture = true, isRedirect = false),
        )
        assertEquals(
            WebDecision.Allow,
            nav.request(page("https://final.example/"), WebFrame.Main, hasGesture = true, isRedirect = false),
        )
        assertEquals(
            WebDecision.Allow,
            nav.request(page("https://example.com/"), WebFrame.Main, hasGesture = false, isRedirect = false),
        )
    }

    @Test
    fun oldPageScriptBeforeAddressAnswersAndItsRedirect() {
        val nav = WebNavigation("example.com", emptyList())
        open(nav, "https://example.com/")
        val script = nav.request(
            page("https://example.com/scripted"),
            WebFrame.Main,
            hasGesture = false,
            isRedirect = false,
        )
        assertEquals(WebDecision.Allow, script)
        assertFalse(nav.isLoadingAddress)
        assertEquals(
            WebDecision.Allow,
            nav.started(page("https://example.com/scripted")),
        )
        val redirect = nav.request(
            page("https://outside.example/"),
            WebFrame.Main,
            hasGesture = false,
            isRedirect = true,
        )
        assertEquals(WebDecision.Cancel, redirect)
    }

    @Test
    fun oldPageScriptToOutsideBeforeAddressAnswersIsCancelled() {
        val nav = WebNavigation("example.com", emptyList())
        open(nav, "https://example.com/")
        val script = nav.request(
            page("https://outside.example/"),
            WebFrame.Main,
            hasGesture = false,
            isRedirect = false,
        )
        assertEquals(WebDecision.Cancel, script)
        assertFalse(nav.isLoadingAddress)
    }

    @Test
    fun scriptDuringTheLoad() {
        val nav = WebNavigation("example.com", emptyList())
        open(nav, "https://example.com/")
        assertEquals(
            WebDecision.Allow,
            nav.started(page("https://example.com/")),
        )
        val script = nav.request(
            page("https://outside.example/"),
            WebFrame.Main,
            hasGesture = false,
            isRedirect = false,
        )
        assertEquals(WebDecision.Cancel, script)
        assertFalse(nav.isLoadingAddress)
        val redirect = nav.request(
            page("https://elsewhere.example/"),
            WebFrame.Main,
            hasGesture = false,
            isRedirect = true,
        )
        assertEquals(WebDecision.Cancel, redirect)
    }

    @Test
    fun scriptInsideDuringTheLoadEndsAddressTrust() {
        val nav = WebNavigation("example.com", emptyList())
        open(nav, "https://example.com/")
        assertEquals(
            WebDecision.Allow,
            nav.started(page("https://example.com/")),
        )
        val script = nav.request(
            page("https://example.com/scripted"),
            WebFrame.Main,
            hasGesture = false,
            isRedirect = false,
        )
        assertEquals(WebDecision.Allow, script)
        assertFalse(nav.isLoadingAddress)
        val redirect = nav.request(
            page("https://outside.example/"),
            WebFrame.Main,
            hasGesture = false,
            isRedirect = true,
        )
        assertEquals(WebDecision.Cancel, redirect)
    }

    @Test
    fun formPostWithoutAnOverrideIsJudgedAtTheStart() {
        val nav = WebNavigation("example.com", emptyList())
        open(nav, "https://example.com/")
        assertEquals(
            WebDecision.Allow,
            nav.started(page("https://example.com/")),
        )
        val form = nav.started(page("https://outside.example/form"))
        assertEquals(WebDecision.Cancel, form)
        assertFalse(nav.isLoadingAddress)
    }

    @Test
    fun formPostInsideItsRedirectIsCancelled() {
        val nav = WebNavigation("example.com", emptyList())
        open(nav, "https://example.com/")
        assertEquals(
            WebDecision.Allow,
            nav.started(page("https://example.com/")),
        )
        val form = nav.started(page("https://example.com/form"))
        assertEquals(WebDecision.Allow, form)
        assertFalse(nav.isLoadingAddress)
        val redirect = nav.request(
            page("https://outside.example/"),
            WebFrame.Main,
            hasGesture = false,
            isRedirect = true,
        )
        assertEquals(WebDecision.Cancel, redirect)
    }

    @Test
    fun linkTappedBeforeTheFirstLoadEnded() {
        val nav = WebNavigation("example.com", emptyList())
        open(nav, "https://example.com/")
        assertEquals(
            WebDecision.Allow,
            nav.started(page("https://example.com/")),
        )
        val tapped = nav.request(
            page("https://outside.example/"),
            WebFrame.Main,
            hasGesture = true,
            isRedirect = false,
        )
        assertEquals(WebDecision.OpenInBrowser, tapped)
        assertFalse(nav.isLoadingAddress)
    }

    @Test
    fun insideLinkTappedBeforeTheFirstLoadEndedKeepsItsLinkNature() {
        val nav = WebNavigation("example.com", emptyList())
        open(nav, "https://example.com/")
        assertEquals(
            WebDecision.Allow,
            nav.started(page("https://example.com/")),
        )
        val tapped = nav.request(
            page("https://example.com/next"),
            WebFrame.Main,
            hasGesture = true,
            isRedirect = false,
        )
        assertEquals(WebDecision.Allow, tapped)
        assertFalse(nav.isLoadingAddress)
        assertEquals(
            WebDecision.Allow,
            nav.started(page("https://example.com/next")),
        )
        assertFalse(nav.isLoadingAddress)
        val redirect = nav.request(
            page("https://outside.example/"),
            WebFrame.Main,
            hasGesture = false,
            isRedirect = true,
        )
        assertEquals(WebDecision.OpenInBrowser, redirect)
    }

    @Test
    fun backIsAnOrdinaryNonLinkNavigation() {
        val nav = WebNavigation("example.com", listOf("docs.example.com"))
        open(nav, "https://example.com/")
        nav.started(page("https://example.com/"))
        nav.commit(page("https://example.com/"))
        nav.finished(page("https://example.com/"))
        val next = nav.request(
            page("https://docs.example.com/"),
            WebFrame.Main,
            hasGesture = true,
            isRedirect = false,
        )
        assertEquals(WebDecision.Allow, next)
        nav.started(page("https://docs.example.com/"))
        nav.commit(page("https://docs.example.com/"))
        nav.finished(page("https://docs.example.com/"))

        val back = nav.started(page("https://example.com/"))
        assertEquals(WebDecision.Allow, back)
        assertFalse(nav.isLoadingAddress)
        val redirect = nav.request(
            page("https://outside.example/"),
            WebFrame.Main,
            hasGesture = false,
            isRedirect = true,
        )
        assertEquals(WebDecision.Cancel, redirect)
    }

    @Test
    fun backDuringAnAddressLoadLeavesThatLoad() {
        val nav = WebNavigation("example.com", emptyList())
        open(nav, "https://example.com/")
        assertEquals(
            WebDecision.Allow,
            nav.started(page("https://example.com/")),
        )
        val back = nav.started(page("https://example.com/previous"))
        assertEquals(WebDecision.Allow, back)
        assertFalse(nav.isLoadingAddress)
    }

    @Test
    fun rotationInTheMiddle() {
        val nav = WebNavigation("example.com", emptyList())
        open(nav, "https://example.com/")
        assertEquals(
            WebDecision.Allow,
            nav.started(page("https://example.com/")),
        )
        assertEquals(
            WebDecision.Allow,
            nav.request(page("https://hop.example/"), WebFrame.Main, hasGesture = false, isRedirect = true),
        )
        nav.detach()
        assertEquals(
            WebDecision.Cancel,
            nav.request(page("https://stray.example/"), WebFrame.Main, hasGesture = false, isRedirect = true),
        )
        open(nav, "https://example.com/")
        assertEquals(
            WebDecision.Allow,
            nav.request(page("https://hop.example/"), WebFrame.Main, hasGesture = false, isRedirect = true),
        )
        assertEquals(
            WebDecision.Allow,
            nav.started(page("https://hop.example/")),
        )
        nav.commit(page("https://hop.example/"))
        assertFalse(nav.isLoadingAddress)
        assertEquals(WebFinish(null), nav.finished(page("https://hop.example/")))
        assertEquals(
            WebDecision.Allow,
            nav.request(page("https://hop.example/"), WebFrame.Main, hasGesture = true, isRedirect = false),
        )
    }

    @Test
    fun commitThenRedirect() {
        val nav = WebNavigation("example.com", emptyList())
        open(nav, "https://example.com/")
        nav.started(page("https://example.com/"))
        assertEquals(
            WebDecision.Allow,
            nav.request(page("https://hop.example/"), WebFrame.Main, hasGesture = false, isRedirect = true),
        )
        assertEquals(
            WebDecision.Allow,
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
        assertEquals(WebDecision.Cancel, late)
        assertEquals(WebFinish(null), nav.finished(page("https://hop.example/")))
    }

    @Test
    fun redirectWithoutAPendingNavigationIsJudgedOrdinary() {
        val nav = WebNavigation("example.com", emptyList())
        assertEquals(
            WebDecision.Cancel,
            nav.request(page("https://outside.example/"), WebFrame.Main, hasGesture = false, isRedirect = true),
        )
        assertEquals(
            WebDecision.Allow,
            nav.request(page("https://example.com/"), WebFrame.Main, hasGesture = false, isRedirect = true),
        )
    }

    @Test
    fun aRedirectToAnotherSchemeIsCancelled() {
        val nav = WebNavigation("example.com", emptyList())
        open(nav, "https://example.com/")
        nav.started(page("https://example.com/"))
        val ftp = nav.request(
            WebPage("ftp", "example.com", -1, "/", null),
            WebFrame.Main,
            hasGesture = false,
            isRedirect = true,
        )
        assertEquals(WebDecision.Cancel, ftp)
        assertFalse(nav.isLoadingAddress)
    }

    @Test
    fun repeatedStartOfTheAddressRefusesOwnTrust() {
        val nav = WebNavigation("example.com", emptyList())
        open(nav, "https://example.com/")
        assertEquals(
            WebDecision.Allow,
            nav.started(page("https://example.com/")),
        )
        assertTrue(nav.isLoadingAddress)
        assertEquals(
            WebDecision.Allow,
            nav.started(page("https://example.com/")),
        )
        assertFalse(nav.isLoadingAddress)
        assertEquals(
            WebDecision.Cancel,
            nav.request(page("https://outside.example/"), WebFrame.Main, hasGesture = false, isRedirect = true),
        )
    }

    @Test
    fun aHostReachedBeforeARotationIsForgotten() {
        val nav = WebNavigation("example.com", emptyList())
        open(nav, "https://example.com/")
        nav.started(page("https://example.com/"))
        nav.request(page("https://hop.example/"), WebFrame.Main, hasGesture = false, isRedirect = true)
        nav.detach()
        assertFalse(nav.isLoadingAddress)

        nav.start()
        nav.started(page("https://example.com/"))
        nav.commit(page("https://example.com/"))
        nav.finished(page("https://example.com/"))

        assertEquals(WebDecision.OpenInBrowser, follow(nav, "https://hop.example/"))
    }

    @Test
    fun aRotationResumesWhereTheRedirectLed() {
        val nav = WebNavigation("example.com", emptyList())
        open(nav, "https://example.com/")
        nav.request(page("https://hop.example/"), WebFrame.Main, hasGesture = false, isRedirect = true)
        nav.detach()
        assertEquals(WebEffect.Load("https://hop.example/"), nav.resume())
        assertTrue(nav.isLoadingAddress)
    }

    @Test
    fun aFormSentToThePageOfALinkDoesNotInheritTheLink() {
        val nav = WebNavigation("example.com", emptyList())
        assertEquals(WebDecision.Allow, follow(nav, "https://example.com/next"))
        nav.started(page("https://example.com/next"))
        assertEquals(
            WebDecision.Allow,
            nav.started(page("https://example.com/next")),
        )
        assertEquals(
            WebDecision.Cancel,
            nav.request(page("https://outside.example/"), WebFrame.Main, hasGesture = false, isRedirect = true),
        )
    }

    @Test
    fun anErrorOfThePageBeforeDoesNotFailTheAddress() {
        val nav = WebNavigation("example.com", emptyList())
        open(nav, "https://example.com/")
        assertFalse(nav.failed(page("https://old.example/")))
        assertTrue(nav.isLoadingAddress)
        assertTrue(nav.failed(page("https://example.com/")))
        assertFalse(nav.isLoadingAddress)
    }

    @Test
    fun anErrorOnTheAddressKeepsTheHostItEndedOn() {
        val before = WebNavigation("example.com", emptyList())
        open(before, "https://example.com/")
        before.request(page("https://hop.example/"), WebFrame.Main, hasGesture = false, isRedirect = true)
        assertTrue(before.isLoadingAddress)
        assertTrue(before.failed(page("https://hop.example/")))
        assertFalse(before.isLoadingAddress)
        before.back()
        // Protocol: "What it reached is forgotten when it is left before it commits, or when its view goes away."
        assertEquals(WebDecision.Cancel, before.started(page("https://hop.example/")))

        val after = WebNavigation("example.com", emptyList())
        open(after, "https://example.com/")
        after.request(page("https://hop.example/"), WebFrame.Main, hasGesture = false, isRedirect = true)
        after.commit(page("https://hop.example/"))
        assertTrue(after.failed(page("https://hop.example/")))
        assertFalse(after.isLoadingAddress)
        after.back()
        assertEquals(WebDecision.Allow, after.started(page("https://hop.example/")))
    }

    @Test
    fun anErrorFromOutsideDoesNotReplaceAShownPage() {
        val nav = WebNavigation("example.com", emptyList())
        assertFalse(nav.failed(page("https://outside.example/")))
        assertFalse(nav.isLoadingAddress)
        assertTrue(nav.failed(page("https://example.com/")))
        assertFalse(nav.isLoadingAddress)
    }

    @Test
    fun aLateCommitOfAnotherPageEndsNothing() {
        val nav = WebNavigation("example.com", emptyList())
        open(nav, "https://example.com/")
        nav.commit(page("https://old.example/"))
        assertTrue(nav.isLoadingAddress)
        assertEquals(null, nav.finished(page("https://old.example/")))
        assertTrue(nav.isLoadingAddress)
    }

    @Test
    fun anErrorIsMatchedAgainstThePendingPage() {
        val nav = WebNavigation("example.com", emptyList())
        shown(nav, "https://example.com/")
        assertEquals(WebDecision.Allow, follow(nav, "https://example.com/b"))
        assertFalse(nav.failed(page("https://example.com/")))
        assertTrue(nav.failed(page("https://example.com/b")))
    }

    @Test
    fun hostsChangeWhileLoading() {
        val nav = WebNavigation("example.com", emptyList())
        assertFalse(nav.isLoadingAddress)
        open(nav, "https://example.com/")
        assertTrue(nav.isLoadingAddress)
        nav.setHosts(listOf("docs.example.com"))
        assertTrue(nav.isLoadingAddress)
        assertEquals(
            WebDecision.Allow,
            nav.request(page("https://redirect.example/"), WebFrame.Main, false, isRedirect = true),
        )
        nav.commit(page("https://redirect.example/"))
        assertFalse(nav.isLoadingAddress)
        assertEquals(
            WebDecision.Allow,
            nav.request(page("https://redirect.example/"), WebFrame.Main, true, isRedirect = false),
        )
        assertEquals(
            WebDecision.Cancel,
            nav.request(page("https://other.example/"), WebFrame.Main, false, isRedirect = false),
        )
        assertEquals(
            WebDecision.Allow,
            nav.request(page("https://docs.example.com/"), WebFrame.Main, true, isRedirect = false),
        )
    }

    @Test
    fun newAddressForgetsTheHostTheOldOneReached() {
        val nav = WebNavigation("example.com", emptyList())
        open(nav, "https://example.com/")
        assertEquals(
            WebDecision.Allow,
            nav.request(page("https://redirect.example/"), WebFrame.Main, false, isRedirect = true),
        )
        nav.commit(page("https://redirect.example/"))
        nav.finished(page("https://redirect.example/"))
        nav.setAddress(page("https://example.org/"))
        assertEquals(
            WebDecision.OpenInBrowser,
            nav.request(page("https://redirect.example/"), WebFrame.Main, true, isRedirect = false),
        )
        assertEquals(
            WebDecision.Allow,
            nav.request(page("https://example.org/"), WebFrame.Main, false, isRedirect = false),
        )
        open(nav, "https://example.org/")
        nav.setAddress(page("https://example.net/"))
        assertFalse(nav.isLoadingAddress)
    }

    @Test
    fun finishedWithNoPendingNavigationEndsNothing() {
        val nav = WebNavigation("example.com", emptyList())
        assertEquals(null, nav.finished(page("https://example.com/")))
        shown(nav, "https://example.com/")
        assertEquals(null, nav.finished(page("https://example.com/")))
    }

    @Test
    fun restoredPageCallbacksStillShowThePage() {
        // WebViewChromium.restoreState calls AwContents.restoreState, whose
        // state_serializer.cc RestoreFromPickle calls NavigationController::Restore then
        // LoadIfNecessary. Chromium therefore starts the restored entry with the ordinary callbacks
        // (AwWebContentsObserver.didFinishNavigationInPrimaryMainFrame, PageCommitVisibleCallback and
        // didStopLoading), with no matching shouldOverrideUrlLoading.
        val nav = WebNavigation("example.com", emptyList())
        assertEquals(
            WebDecision.Allow,
            nav.started(page("https://example.com/")),
        )
        assertFalse(nav.isLoadingAddress)
        nav.commit(page("https://example.com/"))
        assertEquals(WebFinish("https://example.com/"), nav.finished(page("https://example.com/")))
        assertEquals("https://example.com/", nav.shownPage?.address)
    }

    @Test
    fun anUnreadableCommitRevokesTrustButKeepsTheNavigationForItsFinish() {
        val committed = WebNavigation("example.com", emptyList())
        open(committed, "https://example.com/")
        committed.request(page("https://hop.example/"), WebFrame.Main, hasGesture = false, isRedirect = true)
        committed.commit(null)
        assertFalse(committed.isLoadingAddress)
        assertEquals(WebFinish("https://hop.example/"), committed.finished(page("https://hop.example/")))
        assertEquals("https://hop.example/", committed.shownPage?.address)
        assertEquals(WebDecision.OpenInBrowser, follow(committed, "https://hop.example/"))
    }

    @Test
    fun anUnreadableFinishEndsWithoutJoiningOrShowing() {
        val nav = WebNavigation("example.com", emptyList())
        open(nav, "https://example.com/")
        nav.request(page("https://hop.example/"), WebFrame.Main, hasGesture = false, isRedirect = true)
        nav.started(page("https://hop.example/"))
        assertEquals(WebFinish(null), nav.finished(null))
        assertFalse(nav.isLoadingAddress)
        assertEquals(null, nav.shownPage)
        assertEquals(WebDecision.OpenInBrowser, follow(nav, "https://hop.example/"))
    }

    @Test
    fun linkCutShortByPauseStaysALinkUntilCommit() {
        val nav = WebNavigation("example.com", emptyList())
        shown(nav, "https://example.com/")
        assertEquals(WebDecision.Allow, follow(nav, "https://example.com/go"))
        nav.started(page("https://example.com/go"))
        assertEquals(WebEffect.Stop, nav.pause())
        assertEquals(WebEffect.Load("https://example.com/go"), nav.resume())
        assertEquals(
            WebDecision.OpenInBrowser,
            nav.request(page("https://outside.example/"), WebFrame.Main, hasGesture = false, isRedirect = true),
        )

        val committed = WebNavigation("example.com", emptyList())
        shown(committed, "https://example.com/")
        assertEquals(WebDecision.Allow, follow(committed, "https://example.com/go"))
        committed.started(page("https://example.com/go"))
        committed.commit(page("https://example.com/go"))
        assertEquals(WebEffect.Stop, committed.pause())
        assertEquals(WebEffect.Load("https://example.com/go"), committed.resume())
        assertEquals(
            WebDecision.Cancel,
            committed.request(page("https://outside.example/"), WebFrame.Main, hasGesture = false, isRedirect = true),
        )
    }

    @Test
    fun linkCutShortByRotationStaysALinkUntilCommit() {
        val nav = WebNavigation("example.com", emptyList())
        shown(nav, "https://example.com/")
        assertEquals(WebDecision.Allow, follow(nav, "https://example.com/go"))
        nav.started(page("https://example.com/go"))
        nav.detach()
        assertEquals(WebEffect.Load("https://example.com/go"), nav.resume())
        assertEquals(
            WebDecision.OpenInBrowser,
            nav.request(page("https://outside.example/"), WebFrame.Main, hasGesture = false, isRedirect = true),
        )

        val committed = WebNavigation("example.com", emptyList())
        shown(committed, "https://example.com/")
        assertEquals(WebDecision.Allow, follow(committed, "https://example.com/go"))
        committed.started(page("https://example.com/go"))
        committed.commit(page("https://example.com/go"))
        committed.detach()
        assertEquals(WebEffect.Load("https://example.com/go"), committed.resume())
        assertEquals(
            WebDecision.Cancel,
            committed.request(page("https://outside.example/"), WebFrame.Main, hasGesture = false, isRedirect = true),
        )
    }

    @Test
    fun postedFormIsNotAskedAgainOnResumeOrRetry() {
        val paused = WebNavigation("example.com", emptyList())
        shown(paused, "https://example.com/")
        assertEquals(
            WebDecision.Allow,
            paused.started(page("https://example.com/form")),
        )
        assertFalse(paused.isLoadingAddress)
        assertEquals(WebEffect.Stop, paused.pause())
        assertEquals(WebEffect.Load("https://example.com/"), paused.resume())

        val failed = WebNavigation("example.com", emptyList())
        shown(failed, "https://example.com/")
        assertEquals(
            WebDecision.Allow,
            failed.started(page("https://example.com/form")),
        )
        assertFalse(failed.isLoadingAddress)
        assertTrue(failed.failed(page("https://example.com/form")))
        assertEquals(WebEffect.Load("https://example.com/"), failed.retry())
    }

    @Test
    fun historyStepWithoutOverrideIsNotAskedAgain() {
        val nav = WebNavigation("example.com", emptyList())
        shown(nav, "https://example.com/")
        assertEquals(
            WebDecision.Allow,
            nav.started(page("https://example.com/previous")),
        )
        assertFalse(nav.isLoadingAddress)
        assertEquals(WebEffect.Stop, nav.pause())
        assertEquals(WebEffect.Load("https://example.com/"), nav.resume())
    }

    @Test
    fun chromiumCallbackOrder() {
        // Order from Chromium's Android WebView:
        // - AwComputedFlags.pageStartedOnCommitEnabled is true, so AwWebContentsObserver
        //   didFinishNavigationInPrimaryMainFrame posts onPageStarted at commit; its
        //   PageCommitVisibleCallback posts onPageCommitVisible; didStopLoading posts onPageFinished
        //   after didFinishLoad.
        // - ClientOnPageStartedTest.testBrowserInitiatedRedirectHangingNavigation and
        //   testRendererInitiatedRedirectHangingNavigation show shouldOverrideUrlLoading for a
        //   redirect arrives before any onPageStarted, and onPageStarted is for the final URL.
        // - AwContentsClientShouldOverrideUrlLoadingTest.doTestCalledOnRedirect shows a followed
        //   link carries the gesture and its redirect does not.
        val own = WebNavigation("example.com", emptyList())
        assertEquals(WebEffect.Load("https://example.com/"), open(own, "https://example.com/"))
        assertEquals(
            WebDecision.Allow,
            own.request(page("https://redirect.example/"), WebFrame.Main, hasGesture = false, isRedirect = true),
        )
        assertEquals(
            WebDecision.Allow,
            own.started(page("https://redirect.example/")),
        )
        own.commit(page("https://redirect.example/"))
        assertEquals(
            WebFinish(null),
            own.finished(page("https://redirect.example/")),
        )
        assertEquals(WebDecision.Allow, follow(own, "https://redirect.example/"))

        val link = WebNavigation("example.com", emptyList())
        shown(link, "https://example.com/")
        assertEquals(
            WebDecision.Allow,
            link.request(page("https://example.com/next"), WebFrame.Main, hasGesture = true, isRedirect = false),
        )
        assertEquals(
            WebDecision.Allow,
            link.request(page("https://example.com/final"), WebFrame.Main, hasGesture = false, isRedirect = true),
        )
        assertEquals(
            WebDecision.Allow,
            link.started(page("https://example.com/final")),
        )
        link.commit(page("https://example.com/final"))
        assertEquals(
            WebFinish("https://example.com/final"),
            link.finished(page("https://example.com/final")),
        )

        // AwContentsClientShouldOverrideUrlLoadingTest.testNotCalledForPostNavigations: a form POST
        // reaches onPageStarted/commit/finished with no matching override.
        val form = WebNavigation("example.com", emptyList())
        shown(form, "https://example.com/")
        assertEquals(
            WebDecision.Allow,
            form.started(page("https://example.com/form")),
        )
        form.commit(page("https://example.com/form"))
        assertEquals(WebFinish("https://example.com/form"), form.finished(page("https://example.com/form")))
    }

    @Test
    fun aPostErrorBeforeItsStartFallsBackToTheSafePage() {
        val nav = WebNavigation("example.com", emptyList())
        shown(nav, "https://example.com/a")
        assertTrue(nav.failed(page("https://example.com/pay")))
        assertEquals(WebEffect.Load("https://example.com/a"), nav.retry())
    }

    @Test
    fun anErrorWithNoSafePageFallsBackToTheAddress() {
        val nav = WebNavigation("example.com", emptyList())
        nav.setAddress(page("https://example.com/start"))
        assertTrue(nav.failed(page("https://example.com/pay")))
        assertEquals(WebEffect.Load("https://example.com/start"), nav.retry())
    }

    @Test
    fun aFinishedPostChangesShownButLeavesTheSafePageForFailedRestoration() {
        val nav = WebNavigation("example.com", emptyList())
        shown(nav, "https://example.com/a")
        assertEquals(WebDecision.Allow, nav.started(page("https://example.com/pay")))
        nav.commit(page("https://example.com/pay"))
        assertEquals(WebFinish("https://example.com/pay"), nav.finished(page("https://example.com/pay")))
        assertEquals("https://example.com/pay", nav.shownPage?.address)
        nav.detach()
        assertEquals(WebEffect.Load("https://example.com/a"), nav.restoreShown())
    }

    @Test
    fun aFinishedPostAfterProcessLossFallsBackToTheSafePage() {
        val nav = WebNavigation("example.com", emptyList())
        shown(nav, "https://example.com/a")
        assertEquals(WebDecision.Allow, nav.started(page("https://example.com/pay")))
        nav.commit(page("https://example.com/pay"))
        assertEquals(WebFinish("https://example.com/pay"), nav.finished(page("https://example.com/pay")))
        nav.lost()
        assertEquals(WebEffect.Load("https://example.com/a"), nav.retry())
    }

    @Test
    fun aHostRemovedWhileAHeldLinkIsResumedFallsBackToTheSafePage() {
        val nav = WebNavigation("example.com", listOf("docs.example.com"))
        shown(nav, "https://example.com/")
        assertEquals(WebDecision.Allow, follow(nav, "https://docs.example.com/page"))
        assertEquals(WebDecision.Allow, nav.started(page("https://docs.example.com/page")))
        assertEquals(WebEffect.Stop, nav.pause())
        nav.setHosts(emptyList())
        assertEquals(WebEffect.Load("https://example.com/"), nav.resume())
    }

    @Test
    fun restorationAfterAJoinedHostIsForgottenFallsBackToTheAddress() {
        val nav = WebNavigation("example.com", emptyList())
        open(nav, "https://example.com/")
        nav.request(page("https://hop.example/"), WebFrame.Main, hasGesture = false, isRedirect = true)
        nav.started(page("https://hop.example/"))
        nav.commit(page("https://hop.example/"))
        nav.finished(page("https://hop.example/"))
        nav.detach()
        assertEquals(WebEffect.Load("https://example.com/"), nav.restoreShown())
    }

    @Test
    fun anErrorForThePageBeforeADelayedStartIsStale() {
        val nav = WebNavigation("example.com", emptyList())
        shown(nav, "https://example.com/a")
        assertEquals(WebDecision.Allow, follow(nav, "https://example.com/b"))
        assertFalse(nav.failed(page("https://example.com/a")))
        assertEquals(WebDecision.Allow, nav.started(page("https://example.com/b")))
        assertEquals(
            WebDecision.OpenInBrowser,
            nav.request(page("https://outside.example/"), WebFrame.Main, hasGesture = false, isRedirect = true),
        )
    }

    @Test
    fun aLateStartWhilePausedDoesNotReplaceTheHeldLink() {
        val nav = WebNavigation("example.com", emptyList())
        shown(nav, "https://example.com/")
        assertEquals(WebDecision.Allow, follow(nav, "https://example.com/go"))
        assertEquals(WebEffect.Stop, nav.pause())
        assertEquals(WebDecision.Allow, nav.started(page("https://example.com/go")))
        nav.detach()
        assertEquals(WebEffect.Load("https://example.com/go"), nav.resume())
        assertEquals(
            WebDecision.OpenInBrowser,
            nav.request(page("https://outside.example/"), WebFrame.Main, hasGesture = false, isRedirect = true),
        )
    }

    @Test
    fun noCallbackChangesAnythingWhilePaused() {
        val nav = WebNavigation("example.com", emptyList())
        shown(nav, "https://example.com/a")
        assertEquals(WebDecision.Allow, follow(nav, "https://example.com/b"))
        assertEquals(WebEffect.Stop, nav.pause())
        assertEquals(WebDecision.Allow, nav.started(page("https://example.com/other")))
        nav.commit(page("https://example.com/b"))
        assertEquals(null, nav.finished(page("https://example.com/b")))
        assertFalse(nav.failed(page("https://example.com/b")))
        assertEquals("https://example.com/a", nav.shownPage?.address)
        assertEquals(WebEffect.Load("https://example.com/b"), nav.resume())
        assertEquals(
            WebDecision.OpenInBrowser,
            nav.request(page("https://outside.example/"), WebFrame.Main, hasGesture = false, isRedirect = true),
        )
    }

    @Test
    fun noCallbackChangesAnythingWhileDetached() {
        val nav = WebNavigation("example.com", emptyList())
        shown(nav, "https://example.com/a")
        assertEquals(WebDecision.Allow, follow(nav, "https://example.com/b"))
        assertEquals(WebDecision.Allow, nav.started(page("https://example.com/b")))
        nav.detach()
        assertEquals(WebDecision.Allow, nav.started(page("https://example.com/b")))
        nav.commit(page("https://example.com/b"))
        assertEquals(null, nav.finished(page("https://example.com/b")))
        assertFalse(nav.failed(page("https://example.com/b")))
        assertEquals("https://example.com/a", nav.shownPage?.address)
        assertEquals(WebEffect.Load("https://example.com/b"), nav.resume())
        assertEquals(
            WebDecision.OpenInBrowser,
            nav.request(page("https://outside.example/"), WebFrame.Main, hasGesture = false, isRedirect = true),
        )
    }

    @Test
    fun aRestorationWhilePausedIsHeldUntilResume() {
        val nav = WebNavigation("example.com", emptyList())
        nav.setAddress(page("https://example.com/start"))
        shown(nav, "https://example.com/a")
        nav.pause()
        nav.detach()
        assertEquals(WebEffect.Held, nav.restoreShown())
        assertEquals(WebDecision.Allow, nav.started(page("https://example.com/a")))
        assertEquals(null, nav.finished(page("https://example.com/a")))
        assertEquals(WebEffect.Load("https://example.com/a"), nav.resume())
    }

    @Test
    fun callbacksOfARestoredPageWhilePausedChangeNothing() {
        val nav = WebNavigation("example.com", emptyList())
        nav.setAddress(page("https://example.com/start"))
        shown(nav, "https://example.com/a")
        nav.pause()
        nav.detach()
        assertEquals(WebDecision.Allow, nav.started(page("https://example.com/a")))
        nav.commit(page("https://example.com/a"))
        assertEquals(null, nav.finished(page("https://example.com/a")))
        assertFalse(nav.failed(page("https://example.com/a")))
        assertEquals("https://example.com/a", nav.shownPage?.address)
        assertEquals(WebEffect.None, nav.resume())
    }

    @Test
    fun aPostInterruptedByDetachFallsBackInResume() {
        val nav = WebNavigation("example.com", emptyList())
        shown(nav, "https://example.com/a")
        assertEquals(WebDecision.Allow, nav.started(page("https://example.com/form")))
        nav.detach()
        assertEquals(WebEffect.Load("https://example.com/a"), nav.resume())
    }

    @Test
    fun pauseAndRetryUseTheAddressWhenNothingCanBeAskedAgain() {
        val paused = WebNavigation("example.com", emptyList())
        paused.setAddress(page("https://example.com/start"))
        open(paused, "https://example.com/start")
        assertEquals(WebDecision.Allow, paused.started(page("https://example.com/form")))
        assertEquals(WebEffect.Stop, paused.pause())
        assertEquals(WebEffect.Load("https://example.com/start"), paused.resume())

        val retried = WebNavigation("example.com", emptyList())
        retried.setAddress(page("https://example.com/start"))
        retried.lost()
        assertEquals(WebEffect.Load("https://example.com/start"), retried.retry())
    }

    @Test
    fun retryAndResumeAnswerNoneWithoutAnAddress() {
        val retried = WebNavigation(null, emptyList())
        retried.lost()
        assertEquals(WebEffect.None, retried.retry())

        val resumed = WebNavigation(null, emptyList())
        resumed.pause()
        assertEquals(WebEffect.None, resumed.resume())
    }

    @Test
    fun onlyNewsIsReported() {
        val nav = WebNavigation(null, emptyList())
        open(nav, "https://example.com/")
        nav.started(page("https://example.com/"))
        assertEquals(WebFinish(null), nav.finished(page("https://example.com/")))
        nav.started(page("https://example.com/"))
        assertEquals(WebFinish(null), nav.finished(page("https://example.com/")))
        nav.started(page("https://example.com/b"))
        assertEquals(WebFinish("https://example.com/b"), nav.finished(page("https://example.com/b")))
        nav.started(page("https://example.com/"))
        assertEquals(WebFinish("https://example.com/"), nav.finished(page("https://example.com/")))
        nav.setAddress(page("https://example.com/other"))
        nav.started(page("https://example.com/"))
        assertEquals(WebFinish("https://example.com/"), nav.finished(page("https://example.com/")))
    }

    @Test
    fun aCertificateErrorOfAnImageDoesNotHideThePage() {
        val nav = WebNavigation("example.com", listOf("cdn.example"))
        assertFalse(nav.failed(page("https://example.com/a"), frameKnown = false))
        shown(nav, "https://example.com/a")
        assertFalse(nav.failed(page("https://cdn.example/image"), frameKnown = false))
        assertTrue(nav.failed(page("https://example.com/a"), frameKnown = false))
    }

    @Test
    fun aCertificateErrorCountsForThePendingPageBeforeTheOneOnTheScreen() {
        val nav = WebNavigation("example.com", emptyList())
        shown(nav, "https://example.com/a")
        assertEquals(WebDecision.Allow, follow(nav, "https://example.com/b"))
        assertFalse(nav.failed(page("https://example.com/a"), frameKnown = false))
        assertTrue(nav.failed(page("https://example.com/b"), frameKnown = false))
        assertEquals(WebEffect.Load("https://example.com/b"), nav.retry())
    }

    @Test
    fun aProcessLostWhileAwayWaitsForARetry() {
        val nav = WebNavigation("example.com", listOf("docs.example"))
        shown(nav, "https://example.com/a")
        assertEquals(WebDecision.Allow, follow(nav, "https://docs.example/b"))
        assertEquals(WebEffect.Stop, nav.pause())
        nav.lost()
        nav.detach()
        assertEquals(WebEffect.None, nav.resume())
        assertEquals(WebEffect.Load("https://docs.example/b"), nav.retry())

        nav.pause()
        nav.lost()
        nav.detach()
        nav.setHosts(emptyList())
        assertEquals(WebEffect.None, nav.resume())
        assertEquals(WebEffect.Load("https://example.com/a"), nav.retry())
    }

    @Test
    fun aProcessLostUnderAFailureKeepsWhatToTryAgain() {
        val nav = WebNavigation("example.com", emptyList())
        shown(nav, "https://example.com/a")
        assertEquals(WebDecision.Allow, follow(nav, "https://example.com/b"))
        assertTrue(nav.failed(page("https://example.com/b")))
        nav.lost()
        assertEquals(WebEffect.Load("https://example.com/b"), nav.retry())
    }

    @Test
    fun aFinishAfterAFailureChangesNothing() {
        val nav = WebNavigation("example.com", emptyList())
        assertEquals(WebDecision.Allow, follow(nav, "https://example.com/b"))
        nav.started(page("https://example.com/b"))
        assertTrue(nav.failed(page("https://example.com/b")))
        assertEquals(null, nav.finished(page("https://example.com/b")))
        assertEquals(null, nav.finished(null))
    }

    @Test
    fun aPageUnderTheStandInGoesNowhere() {
        val nav = WebNavigation("example.com", emptyList())
        shown(nav, "https://example.com/a")
        assertEquals(WebDecision.Allow, follow(nav, "https://example.com/b"))
        assertTrue(nav.failed(page("https://example.com/b")))
        val script = page("https://example.com/c")
        assertEquals(WebDecision.Cancel, nav.request(script, WebFrame.Main, hasGesture = false, isRedirect = false))
        assertEquals(WebDecision.Cancel, nav.started(script))
        assertEquals(null, nav.finished(script))
        assertFalse(nav.failed(script))
        assertEquals(WebEffect.Load("https://example.com/b"), nav.retry())
        assertEquals(WebDecision.Allow, nav.started(page("https://example.com/b")))
    }

    @Test
    fun theUserGoesBackFromTheStandIn() {
        val nav = WebNavigation("example.com", emptyList())
        nav.lost()
        assertEquals(WebDecision.Cancel, nav.started(page("https://example.com/a")))
        nav.back()
        assertEquals(WebDecision.Allow, nav.started(page("https://example.com/a")))
        assertEquals(WebFinish("https://example.com/a"), nav.finished(page("https://example.com/a")))
    }

    @Test
    fun goingBackToAPageOutsideKeepsTheStandInAndItsRetry() {
        val nav = WebNavigation("example.com", listOf("old.example"))
        shown(nav, "https://old.example/a")
        shown(nav, "https://example.com/b")
        nav.setHosts(emptyList())
        assertEquals(WebDecision.Allow, follow(nav, "https://example.com/c"))
        assertTrue(nav.failed(page("https://example.com/c")))
        nav.back()
        assertEquals(WebDecision.Cancel, follow(nav, "https://example.com/d"))
        assertEquals(WebDecision.Cancel, nav.started(page("https://old.example/a")))
        assertEquals(WebDecision.Cancel, nav.started(page("https://example.com/d")))
        assertEquals(WebEffect.Load("https://example.com/c"), nav.retry())
    }

    @Test
    fun goingBackCountsOnlyForTheStandInItWasAskedFrom() {
        val nav = WebNavigation("example.com", emptyList())
        shown(nav, "https://example.com/a")
        nav.back()
        nav.lost()
        assertEquals(WebDecision.Cancel, nav.started(page("https://example.com/a")))
        nav.back()
        nav.retry()
        nav.lost()
        assertEquals(WebDecision.Cancel, nav.started(page("https://example.com/a")))
    }

    @Test
    fun theOldPageGoesNowhereUnderAnAddressThatCannotLoad() {
        val nav = WebNavigation("example.com", listOf("example.com"))
        shown(nav, "https://example.com/a")
        nav.setAddress(null)
        assertEquals(WebEffect.None, nav.start())
        assertEquals(WebDecision.Cancel, follow(nav, "https://example.com/b"))
        assertEquals(WebEffect.Load("https://example.com/"), open(nav, "https://example.com/"))
        assertEquals(WebDecision.Allow, nav.started(page("https://example.com/")))
    }

    @Test
    fun anUnreadableFinishKeepsThePageBefore() {
        val nav = WebNavigation("example.com", emptyList())
        shown(nav, "https://example.com/a")
        assertEquals(WebDecision.Allow, follow(nav, "https://example.com/b"))
        nav.started(page("https://example.com/b"))
        assertEquals(WebFinish(null), nav.finished(null))
        assertEquals("https://example.com/a", nav.shownPage?.address)
        assertEquals(WebEffect.Load("https://example.com/a"), nav.restoreShown())
    }

    @Test
    fun aSecondFormCutShortGoesBackToTheLastPageThatWasAsked() {
        val nav = WebNavigation("example.com", emptyList())
        shown(nav, "https://example.com/a")
        for (form in listOf("https://example.com/pay", "https://example.com/confirm")) {
            assertEquals(WebDecision.Allow, nav.started(page(form)))
            if (form.endsWith("pay")) assertEquals(WebFinish(form), nav.finished(page(form)))
        }
        assertEquals(WebEffect.Stop, nav.pause())
        assertEquals(WebEffect.Load("https://example.com/a"), nav.resume())
    }

    @Test
    fun anAddressThatIsNotOfTheWebLoadsNothing() {
        val nav = WebNavigation(null, emptyList())
        assertEquals(WebEffect.None, nav.start())
        nav.setAddress(WebPage("file", null, -1, "/etc/hosts", null, "file:///etc/hosts"))
        assertEquals(WebEffect.None, nav.start())
    }

    @Test
    fun theFastStartPathKeepsThePendingNavigationTrust() {
        val nav = WebNavigation("example.com", emptyList())
        open(nav, "https://example.com/")
        assertTrue(nav.isLoadingAddress)
        assertEquals(WebDecision.Allow, nav.started(page("https://example.com/")))
        assertTrue(nav.isLoadingAddress)
        assertEquals(WebDecision.Allow, nav.started(page("https://example.com/other")))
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
