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
            url,
        )
    }

    /** The user follows a link to [url]. */
    private fun follow(nav: WebNavigation, url: String): WebDecision =
        nav.request(page(url), WebFrame.Main, hasGesture = true, isRedirect = false)

    /** The app's own address load finishes showing [url]. */
    private fun shown(nav: WebNavigation, url: String) {
        nav.start(page(url), own = true)
        assertEquals(WebDecision.Allow, nav.started(page(url)))
        assertTrue(nav.isLoadingAddress)
        nav.commit(page(url))
        assertEquals(WebFinish.Ended(own = true), nav.finished(page(url)))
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
        nav.start(page("https://example.com/"), own = true)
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
        assertEquals(WebFinish.Ended(own = true), nav.finished(page("https://final.example/")))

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
        nav.start(page("https://example.com/"), own = true)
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
        nav.start(page("https://example.com/"), own = true)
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
        nav.start(page("https://example.com/"), own = true)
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
        nav.start(page("https://example.com/"), own = true)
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
        nav.start(page("https://example.com/"), own = true)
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
        nav.start(page("https://example.com/"), own = true)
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
        nav.start(page("https://example.com/"), own = true)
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
        nav.start(page("https://example.com/"), own = true)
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
        nav.start(page("https://example.com/"), own = true)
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
        nav.start(page("https://example.com/"), own = true)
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
        nav.start(page("https://example.com/"), own = true)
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
        assertEquals(WebFinish.Ended(own = true), nav.finished(page("https://hop.example/")))
        assertEquals(
            WebDecision.Allow,
            nav.request(page("https://hop.example/"), WebFrame.Main, hasGesture = true, isRedirect = false),
        )
    }

    @Test
    fun commitThenRedirect() {
        val nav = WebNavigation("example.com", emptyList())
        nav.start(page("https://example.com/"), own = true)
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
        assertEquals(WebFinish.Ended(own = true), nav.finished(page("https://hop.example/")))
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
        nav.start(page("https://example.com/"), own = true)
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
        nav.start(page("https://example.com/"), own = true)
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
        nav.start(page("https://example.com/"), own = true)
        assertFalse(nav.failed(page("https://old.example/")))
        assertTrue(nav.isLoadingAddress)
        assertTrue(nav.failed(page("https://example.com/")))
        assertFalse(nav.isLoadingAddress)
    }

    @Test
    fun anErrorOnTheAddressKeepsTheHostItEndedOn() {
        val before = WebNavigation("example.com", emptyList())
        before.start(page("https://example.com/"), own = true)
        before.request(page("https://hop.example/"), WebFrame.Main, hasGesture = false, isRedirect = true)
        assertTrue(before.isLoadingAddress)
        assertTrue(before.failed(page("https://hop.example/")))
        assertFalse(before.isLoadingAddress)
        // Protocol: "What it reached is forgotten when it is left before it commits, or when its view goes away."
        assertEquals(WebDecision.OpenInBrowser, follow(before, "https://hop.example/"))

        val after = WebNavigation("example.com", emptyList())
        after.start(page("https://example.com/"), own = true)
        after.request(page("https://hop.example/"), WebFrame.Main, hasGesture = false, isRedirect = true)
        after.commit(page("https://hop.example/"))
        assertTrue(after.failed(page("https://hop.example/")))
        assertFalse(after.isLoadingAddress)
        assertEquals(WebDecision.Allow, follow(after, "https://hop.example/"))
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
        nav.start(page("https://example.com/"), own = true)
        nav.commit(page("https://old.example/"))
        assertTrue(nav.isLoadingAddress)
        assertEquals(WebFinish.Stale, nav.finished(page("https://old.example/")))
        assertTrue(nav.isLoadingAddress)
    }

    @Test
    fun aReloadIsNotTheAddress() {
        val nav = WebNavigation("example.com", emptyList())
        nav.start(page("https://example.com/"), own = true)
        nav.start(page("https://example.com/other"), own = false)
        assertFalse(nav.isLoadingAddress)
        assertEquals(
            WebDecision.Allow,
            nav.started(page("https://example.com/other")),
        )
    }

    @Test
    fun aBadCertificateIsMatchedAgainstThePendingPage() {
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
        nav.start(page("https://example.com/"), own = true)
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
        nav.start(page("https://example.com/"), own = true)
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
        nav.start(page("https://example.org/"), own = true)
        nav.setAddress(page("https://example.net/"))
        assertFalse(nav.isLoadingAddress)
    }

    @Test
    fun finishedWithNoPendingNavigationEndsNothing() {
        val nav = WebNavigation("example.com", emptyList())
        assertEquals(WebFinish.Stale, nav.finished(page("https://example.com/")))
        shown(nav, "https://example.com/")
        assertEquals(WebFinish.Stale, nav.finished(page("https://example.com/")))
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
        assertEquals(WebFinish.Ended(own = false), nav.finished(page("https://example.com/")))
        assertEquals("https://example.com/", nav.shownPage?.address)
    }

    @Test
    fun anUnreadableCommitRevokesTrustButKeepsTheNavigationForItsFinish() {
        val committed = WebNavigation("example.com", emptyList())
        committed.start(page("https://example.com/"), own = true)
        committed.request(page("https://hop.example/"), WebFrame.Main, hasGesture = false, isRedirect = true)
        committed.commit(null)
        assertFalse(committed.isLoadingAddress)
        assertEquals(WebFinish.Ended(own = false), committed.finished(page("https://hop.example/")))
        assertEquals("https://hop.example/", committed.shownPage?.address)
        assertEquals(WebDecision.OpenInBrowser, follow(committed, "https://hop.example/"))
    }

    @Test
    fun anUnreadableFinishEndsWithoutJoiningOrShowing() {
        val finished = WebNavigation("example.com", emptyList())
        shown(finished, "https://example.com/a")
        finished.start(page("https://hop.example/"), own = true)
        finished.started(page("https://hop.example/"))
        assertEquals(WebFinish.Unreadable, finished.finished(null))
        assertFalse(finished.isLoadingAddress)
        assertEquals("https://example.com/a", finished.shownPage?.address)
        assertEquals(WebDecision.OpenInBrowser, follow(finished, "https://hop.example/"))
    }

    @Test
    fun aNullFinishReportsNoAddress() {
        assertEquals(null, WebFinish.Unreadable.navigated("https://example.com/c", null))
        assertEquals(null, WebFinish.Ended(own = true).navigated("https://example.com/a", null))
        assertEquals("https://example.com/b", WebFinish.Ended(own = false).navigated("https://example.com/b", null))
        assertEquals(null, WebFinish.Ended(own = false).navigated("https://example.com/b", "https://example.com/b"))
        assertEquals(null, WebFinish.Stale.navigated("https://example.com/c", null))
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
        assertEquals(WebEffect.Load("https://example.com/"), own.start(page("https://example.com/"), own = true))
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
            WebFinish.Ended(own = true),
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
            WebFinish.Ended(own = false),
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
        assertEquals(WebFinish.Ended(own = false), form.finished(page("https://example.com/form")))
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
        assertEquals(WebFinish.Ended(own = false), nav.finished(page("https://example.com/pay")))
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
        assertEquals(WebFinish.Ended(own = false), nav.finished(page("https://example.com/pay")))
        assertTrue(nav.failed(page = null))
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
        nav.setAddress(page("https://example.com/"))
        nav.start(page("https://hop.example/"), own = true)
        nav.started(page("https://hop.example/"))
        nav.commit(page("https://hop.example/"))
        nav.finished(page("https://hop.example/"))
        nav.detach()
        assertEquals(WebEffect.Load("https://example.com/"), nav.restoreShown())
    }

    @Test
    fun aReloadOutsideTheHostsFallsBackToTheSafePage() {
        val nav = WebNavigation("example.com", emptyList())
        nav.setAddress(page("https://example.com/"))
        shown(nav, "https://example.com/a")
        assertEquals(WebEffect.Load("https://example.com/a"), nav.start(page("https://outside.example/"), own = false))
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
        assertEquals(WebFinish.Stale, nav.finished(page("https://example.com/b")))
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
        assertEquals(WebFinish.Stale, nav.finished(page("https://example.com/b")))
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
        assertEquals(WebFinish.Stale, nav.finished(page("https://example.com/a")))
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
        assertEquals(WebFinish.Stale, nav.finished(page("https://example.com/a")))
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
        paused.start(page("https://example.com/start"), own = true)
        assertEquals(WebDecision.Allow, paused.started(page("https://example.com/form")))
        assertEquals(WebEffect.Stop, paused.pause())
        assertEquals(WebEffect.Load("https://example.com/start"), paused.resume())

        val retried = WebNavigation("example.com", emptyList())
        retried.setAddress(page("https://example.com/start"))
        assertTrue(retried.failed(page = null))
        assertEquals(WebEffect.Load("https://example.com/start"), retried.retry())
    }

    @Test
    fun retryAndResumeAnswerNoneWithoutAnAddress() {
        val retried = WebNavigation(null, emptyList())
        assertTrue(retried.failed(page = null))
        assertEquals(WebEffect.None, retried.retry())

        val resumed = WebNavigation(null, emptyList())
        resumed.pause()
        assertEquals(WebEffect.None, resumed.resume())
    }

    @Test
    fun theFastStartPathKeepsThePendingNavigationTrust() {
        val nav = WebNavigation("example.com", emptyList())
        nav.start(page("https://example.com/"), own = true)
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
