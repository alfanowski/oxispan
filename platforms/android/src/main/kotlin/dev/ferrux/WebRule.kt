package dev.ferrux

import java.net.URI
import java.net.URISyntaxException
import java.util.Locale

/** Which frame asked to navigate. */
internal enum class WebFrame { Main, Subframe, NewWindow }

/** What the renderer does with a navigation. */
internal enum class WebDecision { Allow, Cancel, OpenInBrowser, LoadInMainFrame }

/**
 * The navigation rule of a `Web`: the host of its address and its additional hosts stay inside;
 * an outside http(s) link the user followed opens in the browser; everything else is cancelled.
 *
 * It holds plain values only and parses with the JVM's URL parser, so it is tested without a
 * WebView. The WebView glue passes the frame, whether the user followed a link, and the
 * navigation type a redirect came from.
 */
internal class WebNavigationRule(address: String?, hosts: List<String>) {
    private var hosts: Set<String> = hosts.map { it.lowercase(Locale.ROOT) }.toSet()
    private var addressHost: String? = hostOf(address)
    private val joined = mutableSetOf<String>()

    /** Whether the app's own address is loading now. */
    var isLoadingAddress: Boolean = false
        private set

    /** Replaces the additional hosts, keeping an address load and the hosts it reached. */
    fun setHosts(hosts: List<String>) {
        this.hosts = hosts.map { it.lowercase(Locale.ROOT) }.toSet()
    }

    /** Changes the app's address. What the old one reached no longer belongs to the new one. */
    fun setAddress(address: String?) {
        addressHost = hostOf(address)
        joined.clear()
    }

    /** The app's own address starts loading: its main frame may follow any http(s) redirect. */
    fun loadAddress() {
        isLoadingAddress = true
    }

    /** The address load has finished or failed. */
    fun settle() {
        isLoadingAddress = false
    }

    private fun contains(host: String): Boolean = host in hosts || host in joined || addressHost == host

    fun decide(url: String?, frame: WebFrame, isLink: Boolean): WebDecision {
        val uri = parse(url) ?: return WebDecision.Cancel
        if (frame == WebFrame.Subframe) return WebDecision.Allow
        val scheme = uri.scheme?.lowercase(Locale.ROOT)
        if (scheme != "http" && scheme != "https") return WebDecision.Cancel
        val host = uri.host?.lowercase(Locale.ROOT) ?: return WebDecision.Cancel
        if (isLoadingAddress && frame == WebFrame.Main && !isLink) {
            joined += host
            return WebDecision.Allow
        }
        if (contains(host)) return if (frame == WebFrame.NewWindow) WebDecision.LoadInMainFrame else WebDecision.Allow
        if (!isLink) return WebDecision.Cancel
        return WebDecision.OpenInBrowser
    }

    private fun parse(value: String?): URI? = if (value == null) {
        null
    } else {
        try {
            URI(value)
        } catch (_: URISyntaxException) {
            null
        }
    }

    private fun hostOf(value: String?): String? = parse(value)?.host?.lowercase(Locale.ROOT)

    companion object {
        /** Whether [address] is an http(s) address with a host. */
        fun isWebAddress(address: String?): Boolean {
            val uri = try {
                address?.let(::URI)
            } catch (_: URISyntaxException) {
                null
            } ?: return false
            val scheme = uri.scheme?.lowercase(Locale.ROOT)
            return (scheme == "http" || scheme == "https") && !uri.host.isNullOrBlank()
        }
    }
}
