package dev.oxispan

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
 * a host's case) without parsing anything. [path] and [query] keep their escapes: decoded, `/a%2Fb`
 * and `/a/b` would be one page. [address] is the exact string the WebView is asked to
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
            return (lower == "http" || lower == "https") && !host.isNullOrBlank()
        }
    }
}

/** A navigation that ended on the screen. [navigated] is the address the app has to hear about, if any. */
internal data class WebFinish(val navigated: String?)

/**
 * The navigation state of one `Web`: one pending main-frame navigation, whose navigation it is and
 * whether asking again is safe, the address on the screen, the last page that may safely be
 * loaded again, the app's address, and the load held while the view is away.
 * Trust belongs to that one navigation across its redirects, never to a period of time; a redirect
 * from someone else's navigation is judged as that navigation would be. It uses no Android types
 * so the WebView's callback sequences can be replayed without a WebView.
 */
internal class WebNavigation(addressHost: String?, hosts: List<String>) {
    /** Whose navigation it is: its redirects and its trust follow it until it commits. */
    private enum class Source { Own, Link, Page }

    /** A load the machine may ask for again: only a known GET ever becomes one. */
    private data class Load(val page: WebPage, val source: Source)

    private class Pending(
        var page: WebPage,
        var source: Source,
        var repeats: Boolean,
        var redirects: Boolean = true,
        var started: Boolean = false,
    ) {
        val own get() = source == Source.Own

        /** What takes its place if it is cut short: once committed it is a page like any other. */
        fun again(): Load? =
            if (!repeats) null
            else if (redirects) Load(page, source)
            else Load(page, Source.Page)
    }

    private val rule = WebNavigationRule(addressHost, hosts)
    private var pending: Pending? = null
    private var held: Load? = null
    private var shown: WebPage? = null
    private var safe: WebPage? = null
    private var address: WebPage? = null
    private var retryTarget: Load? = null

    /** The last address the app gave or heard about. */
    private var reported: String? = null
    private var paused = false
    private var detached = false

    /** The stand-in is on the screen: the page under it may be alive, but it goes nowhere. */
    private var stopped = false

    /** The user asked to go back from under the stand-in: the next start may take it away. */
    private var leaving = false

    val isLoadingAddress: Boolean get() = pending?.let { it.own && it.redirects } ?: false

    /** The last readable page that finished showing. */
    val shownPage: WebPage? get() = shown

    fun setHosts(hosts: List<String>) = rule.setHosts(hosts)

    /** Drops the old navigation entirely and keeps [page] as the app's address. */
    fun setAddress(page: WebPage?) {
        pending = null
        held = null
        shown = null
        safe = null
        retryTarget = null
        reported = null
        stopped = false
        leaving = false
        val valid = page?.takeIf { WebNavigation.isWebAddress(it.scheme, it.host) }
        address = valid
        rule.setAddress(valid?.host)
    }

    /** Loads the app's address, the one navigation that is its own; none without a web address. */
    fun start(): WebEffect {
        val own = address
        if (own == null) {
            stopped = true
            return WebEffect.None
        }
        return issue(Load(own, Source.Own))
    }

    /** The user goes back in the page's history: the stand-in goes only for a page the rule lets in. */
    fun back() {
        leaving = stopped
    }

    /**
     * The one way a load leaves this machine. A load that is not the app's own is judged with the
     * hosts of this moment; one that is no longer inside becomes [fallback]. No browser opens here:
     * a resumed or retried load was not followed by the user now.
     */
    private fun issue(next: Load): WebEffect {
        detached = false
        pending = null
        retryTarget = null
        val chosen = if (next.source == Source.Own ||
            rule.decide(next.page.scheme, next.page.host, WebFrame.Main, isLink = false) == WebDecision.Allow
        ) {
            next
        } else {
            fallback()
        }
        if (chosen == null) {
            held = null
            return WebEffect.None
        }
        stopped = false
        leaving = false
        if (paused) {
            held = chosen
            return WebEffect.Held
        }
        held = null
        pending = Pending(chosen.page, chosen.source, repeats = true)
        return WebEffect.Load(chosen.page.address)
    }

    /** The page before, if the rule still lets it in, else the app's own address. */
    private fun fallback(): Load? {
        val previous = safe
        if (previous != null &&
            rule.decide(previous.scheme, previous.host, WebFrame.Main, isLink = false) == WebDecision.Allow
        ) {
            return Load(previous, Source.Page)
        }
        return address?.let { Load(it, Source.Own) }
    }

    /** `shouldOverrideUrlLoading`: a page-initiated main-frame navigation, or a redirect on one. */
    fun request(
        page: WebPage,
        frame: WebFrame,
        hasGesture: Boolean,
        isRedirect: Boolean,
        repeats: Boolean = true,
    ): WebDecision {
        if (frame == WebFrame.Subframe) return rule.decide(page.scheme, page.host, frame, hasGesture)
        if (paused || detached || stopped) return WebDecision.Cancel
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
                return decision
            }
            if (current.own) {
                if (!isWebAddress(page.scheme, page.host)) {
                    pending = null
                    return WebDecision.Cancel
                }
                current.page = page
                current.started = false
                current.repeats = repeats
                return WebDecision.Allow
            }
            val decision = rule.decide(
                page.scheme,
                page.host,
                WebFrame.Main,
                isLink = current.source == Source.Link,
            )
            if (decision != WebDecision.Allow) {
                pending = null
                return decision
            }
            current.page = page
            current.started = false
            current.repeats = repeats
            return WebDecision.Allow
        }
        // The app's loadUrl never reaches shouldOverrideUrlLoading, so a non-redirect main request
        // is a navigation someone else started. It supersedes the address load, even to its URL.
        val source = if (hasGesture) Source.Link else Source.Page
        val decision = rule.decide(page.scheme, page.host, WebFrame.Main, isLink = hasGesture)
        pending = if (decision == WebDecision.Allow) Pending(page, source, repeats) else null
        retryTarget = null
        return decision
    }

    /** `onPageStarted`: the WebView starts a main-frame navigation. */
    fun started(page: WebPage): WebDecision {
        if (paused || detached) return WebDecision.Allow
        if (stopped) {
            val back = leaving && rule.decide(page.scheme, page.host, WebFrame.Main, isLink = false) == WebDecision.Allow
            leaving = false
            if (!back) return WebDecision.Cancel
            stopped = false
        }
        val current = pending
        if (current != null && current.redirects && !current.started && current.page.same(page)) {
            current.started = true
            return WebDecision.Allow
        }
        // A start without a matching override is a form POST, a history step or a reload (or a
        // second start of the same navigation): none is a link, none is known to be a GET, and
        // none keeps another navigation's trust.
        val decision = rule.decide(page.scheme, page.host, WebFrame.Main, isLink = false)
        pending = if (decision == WebDecision.Allow) {
            Pending(page, Source.Page, repeats = false, started = true)
        } else {
            null
        }
        retryTarget = null
        return decision
    }

    /**
     * `onPageCommitVisible`: no server redirect can follow a commit, so redirect trust ends here and
     * an own navigation's readable host joins. An unreadable commit only takes the trust away: the
     * navigation stays pending as an ordinary page so its finish settles the view.
     */
    fun commit(page: WebPage?) {
        if (paused || detached) return
        val current = pending ?: return
        if (!current.redirects) return
        if (page == null) {
            current.redirects = false
            current.source = Source.Page
            return
        }
        if (!current.page.same(page)) return
        current.redirects = false
        if (current.own) rule.join(current.page)
        shown = current.page
    }

    /**
     * `onPageFinished`: ends the pending navigation for its page, or answers null when it was not
     * the one that ended. An unreadable finish joins nothing and reports nothing; a readable finish
     * shows the page and, when it was a known GET, becomes the page a later fallback may load again.
     */
    fun finished(page: WebPage?): WebFinish? {
        if (paused || detached) return null
        val current = pending ?: return null
        if (page != null && !current.page.same(page)) return null
        pending = null
        if (page == null) return WebFinish(null)
        if (current.own && current.redirects) rule.join(current.page)
        shown = current.page
        if (current.repeats) safe = current.page
        retryTarget = null
        val news = page.address.takeIf { !current.own && it != reported }
        reported = page.address
        return WebFinish(news)
    }

    /**
     * A load error, matched against the pending navigation: any other page is stale and changes
     * nothing. With nothing pending, an error inside is shown and proves nothing about the method,
     * so retry uses [fallback]. Returns whether it was accepted.
     *
     * A certificate error does not say which frame it is about ([frameKnown] is false): with nothing
     * pending it counts only for the page on the screen, never for one of its images.
     */
    fun failed(page: WebPage, frameKnown: Boolean = true): Boolean {
        if (paused || detached || stopped) return false
        val current = pending
        val expected = current?.page ?: if (frameKnown) null else shown ?: return false
        val accepted = expected?.same(page)
            ?: (rule.decide(page.scheme, page.host, WebFrame.Main, isLink = false) == WebDecision.Allow)
        if (!accepted) return false
        pending = null
        retryTarget = current?.again() ?: fallback()
        stopped = true
        return true
    }

    /**
     * The process that drew the page ended, on the screen or away from it. Nothing loads by itself
     * any more: what was loading or held waits for [retry].
     */
    fun lost() {
        retryTarget = pending?.again() ?: held ?: retryTarget ?: fallback()
        pending = null
        held = null
        stopped = true
    }

    /** Left the screen: stop loading and keep what may be asked again for the return. */
    fun pause(): WebEffect {
        if (paused) return WebEffect.None
        paused = true
        val current = pending ?: return WebEffect.None
        held = current.again() ?: fallback()
        pending = null
        return WebEffect.Stop
    }

    /** Came back on screen: the held load, if any, is issued again. */
    fun resume(): WebEffect {
        if (!paused && !detached) return WebEffect.None
        paused = false
        detached = false
        val next = held ?: return WebEffect.None
        return issue(next)
    }

    /** The view is gone (rotation, replacement, release): no navigation survives in it. */
    fun detach() {
        rule.forgetJoined()
        val current = pending
        if (!paused && held == null && current != null) held = current.again() ?: fallback()
        pending = null
        detached = true
    }

    /** A restored WebView failed to restore: load what may be asked again, or fall back. */
    fun restoreShown(): WebEffect {
        if (pending != null) return WebEffect.None
        val next = held ?: fallback() ?: return WebEffect.None
        return issue(next)
    }

    /** Try again what failed: the same navigation when safe, otherwise the fallback page. */
    fun retry(): WebEffect {
        val next = retryTarget ?: fallback() ?: return WebEffect.None
        return issue(next)
    }

    companion object {
        fun isWebAddress(scheme: String?, host: String?): Boolean = WebNavigationRule.isWebAddress(scheme, host)
    }
}
