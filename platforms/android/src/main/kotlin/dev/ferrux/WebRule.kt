package dev.ferrux

import java.util.Locale

/** Which frame asked to navigate. New windows arrive as main-frame navigations: the view keeps multiple windows off. */
internal enum class WebFrame { Main, Subframe }

/** What the renderer does with a navigation. */
internal enum class WebDecision { Allow, Cancel, OpenInBrowser }

/**
 * The parts of an address a navigation is matched on, already parsed by the system. It compares
 * the same page across callbacks that spell the URL slightly differently (a missing trailing slash,
 * a host's case) without parsing anything.
 */
internal data class WebPage(
    val scheme: String?,
    val host: String?,
    val port: Int,
    val path: String,
    val query: String?,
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
 * a WebView. `WebNavigation` owns which navigation is in flight and calls this rule's ordinary
 * decision or its address-redirect trust, never both.
 */
internal class WebNavigationRule(addressHost: String?, hosts: List<String>) {
    private var hosts: Set<String> = hosts.map(::normalize).filterNotNull().toSet()
    private var addressHost: String? = normalize(addressHost)
    private val joined = mutableSetOf<String>()
    private var reached: String? = null

    /** Whether an app address navigation is between [loadAddress] and [settle] or [abandon]. */
    var isLoadingAddress: Boolean = false
        private set

    /** Replaces the additional hosts, keeping an address load and the hosts it reached. */
    fun setHosts(hosts: List<String>) {
        this.hosts = hosts.map(::normalize).filterNotNull().toSet()
    }

    /** Changes the app's address. What the old one reached no longer belongs to the new one. */
    fun setAddress(host: String?) {
        addressHost = normalize(host)
        joined.clear()
        reached = null
    }

    /**
     * The app's own address starts loading from [host]: its main frame may follow any http(s) redirect.
     * After a rotation it starts from where the last redirect led, and not from the address.
     */
    fun loadAddress(host: String?) {
        isLoadingAddress = true
        reached = normalize(host)
    }

    /** The address load has committed, finished or failed: the host it ended on joins the inside ones. */
    fun settle() {
        if (!isLoadingAddress) return
        isLoadingAddress = false
        reached?.let { joined += it }
        reached = null
    }

    /** The address load was superseded or left before it ended: what it reached does not join. */
    fun abandon() {
        if (!isLoadingAddress) return
        isLoadingAddress = false
        reached = null
    }

    /** Trusts a redirect of the app's own address navigation and remembers where it reached. */
    fun ownRedirect(scheme: String?, host: String?): WebDecision {
        if (!isWebAddress(scheme, host)) return WebDecision.Cancel
        reached = normalize(host)
        return WebDecision.Allow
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
 * The navigation state of one `Web`: one pending main-frame navigation and whether it is the app's
 * own address load. Trust belongs to that one navigation across its redirects, never to a period of
 * time; a redirect from someone else's navigation is judged as that navigation would be. It uses no
 * Android types so the WebView's callback sequences can be replayed without a WebView.
 */
internal class WebNavigation(addressHost: String?, hosts: List<String>) {
    private val rule = WebNavigationRule(addressHost, hosts)

    private data class Pending(
        val page: WebPage,
        val own: Boolean,
        val link: Boolean,
        val redirects: Boolean = true,
        val started: Boolean = false,
    )

    private var pending: Pending? = null

    val isLoadingAddress: Boolean get() = rule.isLoadingAddress

    fun setHosts(hosts: List<String>) = rule.setHosts(hosts)

    /** Drops the old navigation entirely: nothing it reached belongs to a new address. */
    fun setAddress(host: String?) {
        pending = null
        rule.abandon()
        rule.setAddress(host)
    }

    /**
     * The app asked the WebView to load [page]. An address load starts one pending own navigation;
     * a reload of another page is judged when it starts, like any navigation without an override.
     */
    fun start(page: WebPage, own: Boolean) {
        if (own) {
            rule.loadAddress(page.host)
            pending = Pending(page, own = true, link = false)
        } else {
            pending = null
            rule.abandon()
        }
    }

    /** `shouldOverrideUrlLoading`: a page-initiated main-frame navigation, or a redirect on one. */
    fun request(page: WebPage, frame: WebFrame, hasGesture: Boolean, isRedirect: Boolean): WebRequest {
        if (frame == WebFrame.Subframe) {
            return WebRequest(rule.decide(page.scheme, page.host, frame, hasGesture), ownEnded = false)
        }
        val current = pending
        if (isRedirect) {
            if (current == null || !current.redirects) {
                // The WebView cannot say which navigation this redirect continues or whether a link
                // started it: refuse both trusts and judge it as an ordinary non-link navigation.
                val decision = rule.decide(page.scheme, page.host, WebFrame.Main, isLink = false)
                if (decision == WebDecision.Allow) pending = Pending(page, own = false, link = false)
                return WebRequest(decision, ownEnded = false)
            }
            if (current.own) {
                val decision = rule.ownRedirect(page.scheme, page.host)
                if (decision != WebDecision.Allow) {
                    pending = null
                    rule.abandon()
                    return WebRequest(decision, ownEnded = true)
                }
                pending = current.copy(page = page, started = false)
                return WebRequest(decision, ownEnded = false)
            }
            val decision = rule.decide(page.scheme, page.host, WebFrame.Main, isLink = current.link)
            if (decision != WebDecision.Allow) {
                pending = null
                return WebRequest(decision, ownEnded = false)
            }
            pending = current.copy(page = page, started = false)
            return WebRequest(decision, ownEnded = false)
        }
        // The app's loadUrl never reaches shouldOverrideUrlLoading, so a non-redirect main request
        // is a navigation someone else started. It supersedes the address load, even to its URL.
        val ownEnded = current?.own == true
        if (ownEnded) rule.abandon()
        val decision = rule.decide(page.scheme, page.host, WebFrame.Main, isLink = hasGesture)
        pending = if (decision == WebDecision.Allow) {
            Pending(page, own = false, link = hasGesture)
        } else {
            null
        }
        return WebRequest(decision, ownEnded)
    }

    /** `onPageStarted`: the WebView starts a main-frame navigation. */
    fun started(page: WebPage): WebStart {
        val current = pending
        if (current != null && current.redirects && current.page.same(page)) {
            if (current.started) {
                // The WebView cannot tell a second navigation to the same page (a form POST, say)
                // from the first one starting again: neither the address nor a link vouches for it.
                rule.abandon()
                val decision = rule.decide(page.scheme, page.host, WebFrame.Main, isLink = false)
                pending = if (decision == WebDecision.Allow) {
                    Pending(page, own = false, link = false, started = true)
                } else {
                    null
                }
                return WebStart(decision, own = false, ownEnded = current.own)
            }
            pending = current.copy(started = true)
            return WebStart(WebDecision.Allow, current.own, ownEnded = false)
        }
        // A start without a matching override is a form POST, a history step or a reload (or an old
        // page's late callback): none is a link, and none keeps another navigation's trust.
        val ownEnded = current?.own == true
        if (ownEnded) rule.abandon()
        val decision = rule.decide(page.scheme, page.host, WebFrame.Main, isLink = false)
        pending = if (decision == WebDecision.Allow) {
            Pending(page, own = false, link = false, started = true)
        } else {
            null
        }
        return WebStart(decision, own = false, ownEnded)
    }

    /** `onPageCommitVisible`: no server redirect can follow a commit, so redirect trust ends here. */
    fun commit(page: WebPage?) {
        val current = pending ?: return
        if (!current.redirects) return
        if (page != null && !current.page.same(page)) return
        if (current.own) rule.settle()
        pending = current.copy(redirects = false)
    }

    /** `onPageFinished`: ends the pending navigation; a finish for another page is stale and ignored. */
    fun finished(page: WebPage?): WebFinish {
        val current = pending
        if (current != null && page != null && !current.page.same(page)) {
            return WebFinish(ended = false, own = false)
        }
        pending = null
        if (current?.own == true) rule.settle()
        return WebFinish(ended = true, own = current?.own == true)
    }

    /**
     * A main-frame load error. A stale error is ignored; an error on the address load settles the
     * host it reached, while any other way the load is left abandons it.
     */
    fun failed(loading: Boolean, page: WebPage?): WebError? {
        val current = pending
        if (loading && current != null && page != null && !current.page.same(page)) return null
        if (!loading && page != null &&
            rule.decide(page.scheme, page.host, WebFrame.Main, isLink = false) != WebDecision.Allow
        ) return null
        val own = loading && current?.own == true && (page == null || current.page.same(page))
        pending = null
        if (own) rule.settle()
        return WebError(own)
    }

    /** Whether an SSL failure is for the page that is loading or shown. */
    fun sslBelongsTo(failed: WebPage, current: WebPage?, view: WebPage?): Boolean =
        (current != null && failed.same(current)) || (view != null && failed.same(view))

    /** The WebView is gone (rotation, replacement, release): no navigation survives in it. */
    fun detach() {
        pending = null
        rule.abandon()
    }

    companion object {
        fun isWebAddress(scheme: String?, host: String?): Boolean = WebNavigationRule.isWebAddress(scheme, host)
    }
}
