package dev.ferrux

import java.util.Locale

/** Which frame asked to navigate. New windows arrive as main-frame navigations: the view keeps multiple windows off. */
internal enum class WebFrame { Main, Subframe }

/** What the renderer does with a navigation. */
internal enum class WebDecision { Allow, Cancel, OpenInBrowser }

/** What the view has to do after a navigation event. */
internal sealed interface WebEffect {
    data object None : WebEffect
    /** Nothing to load now; the load is kept for a resumed view. */
    data object Held : WebEffect
    data object Stop : WebEffect
    data class Load(val url: String) : WebEffect
}

/**
 * The parts of an address a navigation is matched on, already parsed by the system. It compares
 * the same page across callbacks that spell the URL slightly differently (a missing trailing slash,
 * a host's case) without parsing anything. [address] is the exact string the WebView is asked to
 * load again; it is never used for matching.
 */
internal data class WebPage(
    val scheme: String?,
    val host: String?,
    val port: Int,
    val path: String,
    val query: String?,
    val address: String = "",
) {
    fun same(other: WebPage): Boolean =
        sameText(scheme, other.scheme) && sameText(host, other.host) && port == other.port &&
            path.ifEmpty { "/" } == other.path.ifEmpty { "/" } && query == other.query

    private companion object {
        fun sameText(first: String?, second: String?): Boolean =
            if (first == null || second == null) first == second else first.equals(second, ignoreCase = true)
    }
}

/**
 * The host rule of a `Web`: the host of its address and its additional hosts stay inside; an
 * outside http(s) link the user followed opens in the browser; everything else is cancelled.
 *
 * It holds plain strings already parsed by the system, so it parses nothing and is tested without
 * a WebView. `WebNavigation` owns which navigation is in flight and when its host may join.
 */
internal class WebNavigationRule(addressHost: String?, hosts: List<String>) {
    private var hosts: Set<String> = hosts.map(::normalize).filterNotNull().toSet()
    private var addressHost: String? = normalize(addressHost)
    private val joined = mutableSetOf<String>()

    /** Replaces the additional hosts, keeping the hosts already joined. */
    fun setHosts(hosts: List<String>) {
        this.hosts = hosts.map(::normalize).filterNotNull().toSet()
    }

    /** Changes the app's address. What the old one reached no longer belongs to the new one. */
    fun setAddress(host: String?) {
        addressHost = normalize(host)
        joined.clear()
    }

    /** The view went away: what committed address loads reached no longer belongs to anyone. */
    fun forgetJoined() {
        joined.clear()
    }

    /** Joins the host of a committed or finished own page; an unreadable page joins nothing. */
    fun join(page: WebPage) {
        if (!isWebAddress(page.scheme, page.host)) return
        joined += normalize(page.host)!!
    }

    fun decide(
        scheme: String?,
        host: String?,
        frame: WebFrame,
        isLink: Boolean,
    ): WebDecision {
        if (frame == WebFrame.Subframe) return WebDecision.Allow
        if (!isWebAddress(scheme, host)) return WebDecision.Cancel
        val lowerHost = normalize(host)!!
        if (contains(lowerHost)) return WebDecision.Allow
        return if (isLink) WebDecision.OpenInBrowser else WebDecision.Cancel
    }

    private fun contains(host: String): Boolean = host in hosts || host in joined || addressHost == host

    companion object {
        private fun normalize(host: String?): String? =
            host?.takeIf { it.isNotBlank() }?.lowercase(Locale.ROOT)

        /** Whether [scheme] with [host] is an http(s) address. */
        fun isWebAddress(scheme: String?, host: String?): Boolean {
            val lower = scheme?.lowercase(Locale.ROOT)
            return (lower == "http" || lower == "https") && normalize(host) != null
        }
    }
}

/** The outcome of a navigation override: what to do, and whether it ended the address load. */
internal data class WebRequest(val decision: WebDecision, val ownEnded: Boolean)

/** The outcome of a page start: allow or cancel, whether it is the address load, and if a load ended. */
internal data class WebStart(val decision: WebDecision, val own: Boolean, val ownEnded: Boolean)

/** The outcome of a main-frame load error: whether it was the address load. */
internal data class WebError(val own: Boolean)

/** The outcome of a page finish: whether it ended the pending navigation and whether that was the address load. */
internal data class WebFinish(val ended: Boolean, val own: Boolean)

/**
 * The navigation state of one `Web`: one pending main-frame navigation, whose navigation it is and
 * whether asking again is safe, plus the shown page and the load held while the view is away.
 * Trust belongs to that one navigation across its redirects, never to a period of time; a redirect
 * from someone else's navigation is judged as that navigation would be. It uses no Android types
 * so the WebView's callback sequences can be replayed without a WebView.
 */
internal class WebNavigation(addressHost: String?, hosts: List<String>) {
    /** Whose navigation it is: its redirects and its trust follow it until it commits. */
    private enum class Source { Own, Link, Page }

    /**
     * A load the machine may ask for again. [repeats] is true only when asking twice is safe: an
     * app load, or a navigation that reached `shouldOverrideUrlLoading` (Chromium only calls it for
     * GET). A start without a matching override is a form POST, history step or reload, and is
     * never known to be a GET.
     */
    private data class Held(val page: WebPage, val source: Source, val repeats: Boolean = true)

    private data class Pending(
        var page: WebPage,
        val source: Source,
        var repeats: Boolean,
        var redirects: Boolean = true,
        var started: Boolean = false,
    ) {
        val own get() = source == Source.Own

        /** What takes its place if it is cut short: once committed it is a page like any other. */
        fun again(): Held? =
            if (!repeats) null
            else if (redirects) Held(page, source, repeats)
            else Held(page, Source.Page, repeats)
    }

    private val rule = WebNavigationRule(addressHost, hosts)
    private var pending: Pending? = null
    private var held: Held? = null
    private var shown: WebPage? = null
    private var retryTarget: Held? = null
    private var paused = false

    val isLoadingAddress: Boolean get() = pending?.let { it.own && it.redirects } ?: false

    /** The address of the navigation in flight, when there is one. */
    val pendingPage: WebPage? get() = pending?.page

    /** The last page that finished showing. */
    val shownPage: WebPage? get() = shown

    fun setHosts(hosts: List<String>) = rule.setHosts(hosts)

    /** Drops the old navigation entirely: nothing it reached belongs to a new address. */
    fun setAddress(host: String?) {
        pending = null
        held = null
        shown = null
        retryTarget = null
        rule.setAddress(host)
    }

    /**
     * The app asked the WebView to load [page]. An address load starts one pending own navigation;
     * a reload of another page is judged when it starts, like any navigation without an override.
     */
    fun start(page: WebPage, own: Boolean): WebEffect =
        issue(Held(page, if (own) Source.Own else Source.Page))

    /** The one way a load leaves this machine. */
    private fun issue(next: Held): WebEffect {
        pending = null
        retryTarget = null
        if (paused) {
            held = next
            return WebEffect.Held
        }
        held = null
        pending = Pending(next.page, next.source, next.repeats)
        return WebEffect.Load(next.page.address)
    }

    /** `shouldOverrideUrlLoading`: a page-initiated main-frame navigation, or a redirect on one. */
    fun request(
        page: WebPage,
        frame: WebFrame,
        hasGesture: Boolean,
        isRedirect: Boolean,
        repeats: Boolean = true,
    ): WebRequest {
        if (frame == WebFrame.Subframe) {
            return WebRequest(rule.decide(page.scheme, page.host, frame, hasGesture), ownEnded = false)
        }
        if (paused) return WebRequest(WebDecision.Cancel, ownEnded = false)
        val current = pending
        if (isRedirect) {
            if (current == null || !current.redirects) {
                // The WebView cannot say which navigation this redirect continues or whether a link
                // started it: refuse both trusts and judge it as an ordinary non-link navigation.
                val decision = rule.decide(page.scheme, page.host, WebFrame.Main, isLink = false)
                if (decision == WebDecision.Allow) {
                    pending = Pending(page, Source.Page, repeats)
                    retryTarget = null
                }
                return WebRequest(decision, ownEnded = false)
            }
            if (current.own) {
                if (!WebNavigation.isWebAddress(page.scheme, page.host)) {
                    pending = null
                    return WebRequest(WebDecision.Cancel, ownEnded = true)
                }
                pending = current.copy(page = page, started = false, repeats = repeats)
                return WebRequest(WebDecision.Allow, ownEnded = false)
            }
            val decision = rule.decide(
                page.scheme,
                page.host,
                WebFrame.Main,
                isLink = current.source == Source.Link,
            )
            if (decision != WebDecision.Allow) {
                pending = null
                return WebRequest(decision, ownEnded = false)
            }
            pending = current.copy(page = page, started = false, repeats = repeats)
            return WebRequest(decision, ownEnded = false)
        }
        // The app's loadUrl never reaches shouldOverrideUrlLoading, so a non-redirect main request
        // is a navigation someone else started. It supersedes the address load, even to its URL.
        val ownEnded = current?.own == true
        val source = if (hasGesture) Source.Link else Source.Page
        val decision = rule.decide(page.scheme, page.host, WebFrame.Main, isLink = hasGesture)
        pending = if (decision == WebDecision.Allow) Pending(page, source, repeats) else null
        retryTarget = null
        return WebRequest(decision, ownEnded)
    }

    /** `onPageStarted`: the WebView starts a main-frame navigation. */
    fun started(page: WebPage): WebStart {
        val current = pending
        if (current != null && current.redirects && current.page.same(page)) {
            if (current.started) {
                // The WebView cannot tell a second navigation to the same page (a form POST, say)
                // from the first one starting again: neither the address nor a link vouches for it.
                val decision = rule.decide(page.scheme, page.host, WebFrame.Main, isLink = false)
                pending = if (decision == WebDecision.Allow) {
                    Pending(page, Source.Page, repeats = false, started = true)
                } else {
                    null
                }
                retryTarget = null
                return WebStart(decision, own = false, ownEnded = current.own)
            }
            pending = current.copy(started = true)
            return WebStart(WebDecision.Allow, current.own, ownEnded = false)
        }
        // A start without a matching override is a form POST, a history step or a reload (or an old
        // page's late callback): none is a link, none is known to be a GET, and none keeps another
        // navigation's trust.
        val ownEnded = current?.own == true
        val decision = rule.decide(page.scheme, page.host, WebFrame.Main, isLink = false)
        pending = if (decision == WebDecision.Allow) {
            Pending(page, Source.Page, repeats = false, started = true)
        } else {
            null
        }
        retryTarget = null
        return WebStart(decision, own = false, ownEnded)
    }

    /**
     * `onPageCommitVisible`: no server redirect can follow a commit, so redirect trust ends here and
     * an own navigation's readable host joins. An unreadable commit abandons the navigation without
     * joining; a mismatched commit is stale and ends nothing.
     */
    fun commit(page: WebPage?) {
        val current = pending ?: return
        if (!current.redirects) return
        if (page == null) {
            pending = null
            return
        }
        if (!current.page.same(page)) return
        if (current.own) rule.join(current.page)
        pending = current.copy(redirects = false)
    }

    /** `onPageFinished`: ends the pending navigation; a finish nobody asked for ends nothing. */
    fun finished(page: WebPage?): WebFinish {
        val current = pending ?: return WebFinish(ended = false, own = false)
        if (page != null && !current.page.same(page)) return WebFinish(ended = false, own = false)
        pending = null
        if (page == null) return WebFinish(ended = true, own = current.own)
        if (current.own) rule.join(current.page)
        shown = current.page
        retryTarget = null
        return WebFinish(ended = true, own = current.own)
    }

    /**
     * A main-frame load error. A stale error is ignored; a failure before a commit joins nothing,
     * while a committed own page already joined its host. What retry asks for is remembered.
     */
    fun failed(loading: Boolean, page: WebPage?): WebError? {
        val current = pending
        if (loading && current != null && page != null && !current.page.same(page)) return null
        if (!loading && page != null &&
            rule.decide(page.scheme, page.host, WebFrame.Main, isLink = false) != WebDecision.Allow
        ) return null
        val own = loading && current?.own == true && (page == null || current.page.same(page))
        retryTarget = when {
            current != null -> current.again() ?: shownHeld()
            page != null && rule.decide(page.scheme, page.host, WebFrame.Main, isLink = false) == WebDecision.Allow ->
                Held(page, Source.Page)
            else -> shownHeld()
        }
        pending = null
        return WebError(own)
    }

    /** Whether an SSL failure is for the page that is loading or shown. */
    fun sslBelongsTo(failed: WebPage, current: WebPage?, view: WebPage?): Boolean =
        (current != null && failed.same(current)) || (view != null && failed.same(view))

    /** Left the screen: stop loading and keep what may be asked again for the return. */
    fun pause(): WebEffect {
        if (paused) return WebEffect.None
        paused = true
        val current = pending ?: return WebEffect.None
        held = current.again() ?: shownHeld()
        pending = null
        return WebEffect.Stop
    }

    /** Came back on screen: the held load, if any, is issued again. */
    fun resume(): WebEffect {
        paused = false
        val next = held ?: return WebEffect.None
        return issue(next)
    }

    /** The view is gone (rotation, replacement, release): no navigation survives in it. */
    fun detach() {
        rule.forgetJoined()
        val current = pending ?: return
        held = current.again() ?: shownHeld()
        pending = null
    }

    /** A restored WebView failed to restore: show the last shown page again, unless a load waits. */
    fun restoreShown(): WebEffect {
        if (pending != null || held != null) return WebEffect.None
        val page = shown ?: return WebEffect.None
        return issue(Held(page, Source.Page))
    }

    /** Try again what failed: the same navigation when safe, otherwise the page before it. */
    fun retry(): WebEffect {
        val next = retryTarget ?: return WebEffect.None
        return issue(next)
    }

    private fun shownHeld(): Held? = shown?.let { Held(it, Source.Page) }

    companion object {
        fun isWebAddress(scheme: String?, host: String?): Boolean = WebNavigationRule.isWebAddress(scheme, host)
    }
}
