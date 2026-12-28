package dev.ferrux

import java.util.Locale

/** Which frame asked to navigate. New windows arrive as main-frame navigations: the view keeps multiple windows off. */
internal enum class WebFrame { Main, Subframe }

/** What the renderer does with a navigation. */
internal enum class WebDecision { Allow, Cancel, OpenInBrowser }

/**
 * The navigation rule of a `Web`: the host of its address and its additional hosts stay inside;
 * an outside http(s) link the user followed opens in the browser; everything else is cancelled.
 *
 * It holds plain strings already parsed by the system, so it parses nothing and is tested without
 * a WebView. The WebView glue passes the scheme and host of the request's Uri, the frame, whether
 * the user followed a link, and whether the system says the request is a redirect.
 */
internal class WebNavigationRule(addressHost: String?, hosts: List<String>) {
    private var hosts: Set<String> = hosts.map(::normalize).filterNotNull().toSet()
    private var addressHost: String? = normalize(addressHost)
    private val joined = mutableSetOf<String>()
    private var reached: String? = null

    /** Whether the app's own address is loading now. */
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

    /** The app's own address starts loading: its main frame may follow any http(s) redirect. */
    fun loadAddress() {
        if (isLoadingAddress) return
        isLoadingAddress = true
        reached = null
    }

    /** The address load has committed, finished or failed: the host it ended on joins the inside ones. */
    fun settle() {
        if (!isLoadingAddress) return
        isLoadingAddress = false
        reached?.let { joined += it }
        reached = null
    }

    private fun contains(host: String): Boolean = host in hosts || host in joined || addressHost == host

    fun decide(
        scheme: String?,
        host: String?,
        frame: WebFrame,
        isLink: Boolean,
        isRedirect: Boolean = false,
    ): WebDecision {
        if (frame == WebFrame.Subframe) return WebDecision.Allow
        val lowerScheme = scheme?.lowercase(Locale.ROOT)
        if (lowerScheme != "http" && lowerScheme != "https") return WebDecision.Cancel
        val lowerHost = normalize(host) ?: return WebDecision.Cancel
        if (isLoadingAddress && isRedirect && !isLink) {
            reached = lowerHost
            return WebDecision.Allow
        }
        if (contains(lowerHost)) {
            // A new main-frame navigation replaces the address load whose redirects were trusted.
            if (isLoadingAddress && frame == WebFrame.Main && !isRedirect) settle()
            return WebDecision.Allow
        }
        if (!isLink) return WebDecision.Cancel
        return WebDecision.OpenInBrowser
    }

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
