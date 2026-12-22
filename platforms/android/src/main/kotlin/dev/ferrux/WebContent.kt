package dev.ferrux

import android.app.Activity
import android.content.ActivityNotFoundException
import android.content.Context
import android.content.Intent
import android.graphics.Bitmap
import android.net.Uri
import android.net.http.SslError
import android.os.Bundle
import android.util.Log
import android.view.View
import android.view.ViewGroup
import android.webkit.CookieManager
import android.webkit.RenderProcessGoneDetail
import android.webkit.SslErrorHandler
import android.webkit.WebResourceError
import android.webkit.WebResourceRequest
import android.webkit.WebSettings
import android.webkit.WebView
import android.webkit.WebViewClient
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Button
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.viewinterop.AndroidView
import androidx.webkit.ProfileStore
import androidx.webkit.WebViewCompat
import androidx.webkit.WebViewFeature
import java.util.UUID

private const val PROFILE_PREFIX = "ferrux-web-"

/** WebView profiles keep one page's cookies and data apart from the default store, where supported. */
private val supportsProfiles: Boolean by lazy {
    val supported = WebViewFeature.isFeatureSupported(WebViewFeature.MULTI_PROFILE)
    if (supported) {
        val store = ProfileStore.getInstance()
        // A process killed before its nodes went leaves its ephemeral profiles behind; no page of
        // this process has used one yet, so every one with our prefix is stale.
        for (name in store.getAllProfileNames()) {
            if (!name.startsWith(PROFILE_PREFIX)) continue
            try {
                store.deleteProfile(name)
            } catch (_: IllegalStateException) {
                Log.w("Ferrux", "a stale web profile was still in memory and could not be deleted")
            } catch (_: UnsupportedOperationException) {
                Log.w("Ferrux", "web profiles went away while a stale profile was being deleted")
            }
        }
    }
    supported
}

/** What the page is doing. Every change goes through [WebContent.move]. */
private sealed interface PageState {
    /** Nothing asked yet. */
    data object Nothing : PageState

    /** The main frame is loading [url]; [own] when it is the app's own address. */
    data class Loading(val url: String, val own: Boolean) : PageState

    /** A page is shown at [url], the address the core last heard. */
    data class Shown(val url: String) : PageState

    /** The main frame failed with [message]; [retry] is the target to ask for again. */
    data class Failed(val message: String, val retry: Loading?) : PageState
}

/**
 * `Web`: a WebView with the spec's navigation rules, without a JavaScript interface, file or
 * content access, mixed content or third-party cookies. A non-persistent node gets a WebView
 * profile of its own where profiles exist and deletes it when the node goes; where they do not,
 * its data shares the app's default WebView store and is never cleared, so persistent pages keep
 * theirs.
 */
internal class WebContent(private val node: Node, private val renderer: Renderer) : ViewContent {
    private val rule = WebNavigationRule(null, emptyList())
    private var view: WebView? = null
    private var host: Context? = null
    private var saved: Bundle? = null
    private var profile: String? = null
    private var persistent = node.props.persistent
    private var address: String? = null
    private var hosts: List<String> = emptyList()
    private var reported: String? = null
    private var mainLink = false
    private var loadingStopped = false
    private var paused = false
    private var released = false

    private var generation by mutableIntStateOf(0)
    private var state by mutableStateOf<PageState>(PageState.Nothing)
    private var canGoBack by mutableStateOf(false)

    @Composable
    override fun Content(modifier: Modifier, padding: PaddingValues) {
        val context = LocalContext.current
        val props = node.props
        val version = generation
        LaunchedEffect(context, version, props.address, props.hosts, props.persistent) {
            sync(context, props.address, props.hosts, props.persistent)
        }
        val failure = (state as? PageState.Failed)?.message
        BackHandler(enabled = canGoBack) { view?.goBack() }
        Box(modifier.fillMaxSize().padding(padding)) {
            key(version) {
                AndroidView(
                    factory = { obtain(it) },
                    modifier = Modifier.fillMaxSize(),
                    onRelease = ::releaseView,
                )
            }
            if (failure != null) {
                Box(Modifier.matchParentSize().background(MaterialTheme.colorScheme.surface)) {
                    Unavailable(failure, modifier = Modifier.fillMaxSize()) {
                        Button(onClick = { retry(context) }) { Text(stringResource(R.string.ferrux_refresh)) }
                    }
                }
            }
        }
    }

    /** Applies the node's props, without loading while paused; resume asks for the loading target again. */
    private fun sync(context: Context, nextAddress: String?, nextHosts: List<String>, nextPersistent: Boolean) {
        if (released) return
        if (hosts != nextHosts) {
            hosts = nextHosts
            rule.setHosts(nextHosts)
        }
        if (persistent != nextPersistent) {
            persistent = nextPersistent
            saved = null
            reported = null
            mainLink = false
            loadingStopped = false
            destroyWebView(deleteProfile = true)
            generation++
            address = nextAddress
            rule.settle()
            rule.setAddress(hostOf(nextAddress))
            requestAddress(context)
            return
        }
        if (address != nextAddress) {
            address = nextAddress
            reported = null
            mainLink = false
            loadingStopped = false
            rule.settle()
            rule.setAddress(hostOf(nextAddress))
            requestAddress(context)
        } else if (state == PageState.Nothing) {
            requestAddress(context)
        }
    }

    private fun requestAddress(context: Context) {
        val target = address
        if (target == null) {
            move(PageState.Failed(context.getString(R.string.ferrux_bad_address), null))
        } else {
            load(context, target, own = true)
        }
    }

    private fun load(context: Context, url: String, own: Boolean) {
        val uri = Uri.parse(url)
        if (!WebNavigationRule.isWebAddress(uri.scheme, uri.host)) {
            move(PageState.Failed(context.getString(R.string.ferrux_bad_address), PageState.Loading(url, own)))
            return
        }
        mainLink = false
        move(PageState.Loading(url, own))
        loadingStopped = paused
        if (!paused) view?.loadUrl(url)
    }

    private fun retry(context: Context) {
        val failed = state as? PageState.Failed ?: return
        val target = failed.retry
        if (target == null) requestAddress(context) else load(context, target.url, target.own)
    }

    private fun move(next: PageState) {
        state = next
        when (next) {
            PageState.Nothing -> {}
            is PageState.Loading -> if (next.own) rule.loadAddress() else rule.settle()
            is PageState.Shown -> rule.settle()
            is PageState.Failed -> rule.settle()
        }
        if (next is PageState.Shown || next is PageState.Failed) loadingStopped = false
        view?.visibility = if (next is PageState.Failed) View.INVISIBLE else View.VISIBLE
        canGoBack = view?.canGoBack() == true
    }

    private fun obtain(context: Context): WebView {
        val existing = view
        if (existing != null && host === context) {
            (existing.parent as? ViewGroup)?.removeView(existing)
            return existing
        }
        if (existing != null) {
            saved = if (state is PageState.Shown) Bundle().also { existing.saveState(it) } else null
            destroyWebView(deleteProfile = false)
        }
        return createWebView(context)
    }

    private fun createWebView(context: Context): WebView {
        val created = WebView(context)
        if (!persistent && supportsProfiles) {
            val name = profile ?: "$PROFILE_PREFIX${UUID.randomUUID()}".also { profile = it }
            WebViewCompat.setProfile(created, name)
        }
        created.settings.apply {
            javaScriptEnabled = true
            allowFileAccess = false
            allowContentAccess = false
            mixedContentMode = WebSettings.MIXED_CONTENT_NEVER_ALLOW
            safeBrowsingEnabled = true
            // New windows arrive as main-frame navigations, so the rule judges them as such.
            setSupportMultipleWindows(false)
        }
        // Before any other CookieManager call: they have no effect afterwards.
        CookieManager.getInstance().setAcceptThirdPartyCookies(created, false)
        created.webViewClient = Client()
        view = created
        host = context
        canGoBack = false
        val restore = saved
        saved = null
        val restored = restore?.let(created::restoreState)
        canGoBack = created.canGoBack()
        if (restored == null && !paused) {
            when (val current = state) {
                is PageState.Loading -> {
                    loadingStopped = false
                    created.loadUrl(current.url)
                }
                is PageState.Shown -> created.loadUrl(current.url)
                else -> {}
            }
        }
        if (paused) created.onPause()
        created.visibility = if (state is PageState.Failed) View.INVISIBLE else View.VISIBLE
        return created
    }

    private fun releaseView(view: WebView) {
        if (view === this.view) (view.parent as? ViewGroup)?.removeView(view)
    }

    override fun pause() {
        if (paused) return
        paused = true
        val current = view
        current?.onPause()
        if (state is PageState.Loading) {
            loadingStopped = true
            current?.stopLoading()
        }
    }

    override fun resume() {
        if (released || !paused) return
        paused = false
        val current = view ?: return
        current.onResume()
        if (!loadingStopped) return
        loadingStopped = false
        (state as? PageState.Loading)?.let { load(current.context, it.url, it.own) }
    }

    override fun detach() {
        val current = view ?: return
        saved = if (state is PageState.Shown) Bundle().also { current.saveState(it) } else null
        destroyWebView(deleteProfile = false)
        loadingStopped = false
        paused = false
        mainLink = false
    }

    override fun release() {
        if (released) return
        released = true
        paused = false
        saved = null
        destroyWebView(deleteProfile = true)
    }

    private fun destroyWebView(deleteProfile: Boolean) {
        val current = view
        view = null
        host = null
        canGoBack = false
        if (current != null) {
            current.stopLoading()
            (current.parent as? ViewGroup)?.removeView(current)
            current.destroy()
        }
        if (deleteProfile) deleteProfile()
    }

    private fun deleteProfile() {
        val name = profile ?: return
        profile = null
        if (!supportsProfiles) return
        try {
            ProfileStore.getInstance().deleteProfile(name)
        } catch (_: IllegalStateException) {
            Log.w("Ferrux", "a web profile was still in memory and could not be deleted")
        } catch (_: UnsupportedOperationException) {
            Log.w("Ferrux", "web profiles went away while a profile was being deleted")
        }
    }

    private fun openBrowser(context: Context?, uri: Uri) {
        if (context == null) {
            Log.w("Ferrux", "a web link had no context to open in")
            return
        }
        val intent = Intent(Intent.ACTION_VIEW, uri)
        if (context !is Activity) intent.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        try {
            context.startActivity(intent)
        } catch (_: ActivityNotFoundException) {
            Log.w("Ferrux", "no app opens a web link")
        }
    }

    private fun hostOf(value: String?): String? = value?.let { Uri.parse(it).host }

    private fun pathOf(uri: Uri): String = uri.path?.takeIf { it.isNotEmpty() } ?: "/"

    private fun samePage(first: String?, second: String?): Boolean {
        if (first == null || second == null) return false
        val a = Uri.parse(first)
        val b = Uri.parse(second)
        return a.scheme == b.scheme && a.host == b.host && a.port == b.port &&
            pathOf(a) == pathOf(b) && a.query == b.query
    }

    private fun refreshBack() {
        canGoBack = view?.canGoBack() == true
    }

    /** Stops a navigation the rule refused and puts the page the user was on back in view. */
    private fun leave(target: WebView) {
        mainLink = false
        target.stopLoading()
        val previous = (state as? PageState.Shown)?.url
        if (target.canGoBack() && (previous == null || target.url != previous)) target.goBack()
    }

    private inner class Client : WebViewClient() {
        override fun shouldOverrideUrlLoading(view: WebView?, request: WebResourceRequest?): Boolean {
            if (view != null && view !== this@WebContent.view) return true
            if (request == null) return true
            val uri = request.url ?: return true
            val main = request.isForMainFrame
            val frame = if (main) WebFrame.Main else WebFrame.Subframe
            val isLink = if (request.isRedirect && main) mainLink else request.hasGesture()
            if (main && !request.isRedirect) mainLink = isLink
            val decision = rule.decide(uri.scheme, uri.host, frame, isLink)
            if (main && decision != WebDecision.Allow) mainLink = false
            return when (decision) {
                WebDecision.Allow -> false
                WebDecision.Cancel -> true
                WebDecision.OpenInBrowser -> {
                    openBrowser(view?.context ?: host, uri)
                    true
                }
            }
        }

        override fun onPageStarted(view: WebView?, url: String?, favicon: Bitmap?) {
            val target = view ?: return
            if (target !== this@WebContent.view) return
            val uri = url?.let(Uri::parse) ?: return
            // A form POST never reaches shouldOverrideUrlLoading: judge its main frame here too,
            // without a gesture, so only inside hosts and an address load may proceed.
            if (rule.decide(uri.scheme, uri.host, WebFrame.Main, isLink = false) != WebDecision.Allow) {
                leave(target)
                return
            }
            val own = (state as? PageState.Loading)?.own == true
            move(PageState.Loading(uri.toString(), own))
            refreshBack()
        }

        override fun doUpdateVisitedHistory(view: WebView?, url: String?, isReload: Boolean) {
            if (view != null && view === this@WebContent.view) refreshBack()
        }

        override fun onPageFinished(view: WebView?, url: String?) {
            val target = view ?: return
            if (target !== this@WebContent.view) return
            refreshBack()
            if (state is PageState.Failed || loadingStopped) return
            mainLink = false
            val ended = target.url ?: url ?: return
            if ((state as? PageState.Loading)?.own == true) {
                reported = ended
                move(PageState.Shown(ended))
                return
            }
            if (ended != reported) {
                reported = ended
                renderer.send(Event.Navigated(node.id, ended))
            }
            move(PageState.Shown(ended))
        }

        override fun onReceivedError(view: WebView?, request: WebResourceRequest?, error: WebResourceError?) {
            val target = view ?: return
            if (target !== this@WebContent.view) return
            if (request?.isForMainFrame != true || loadingStopped || paused) return
            if (state is PageState.Failed) return
            val uri = request.url
            if (uri != null && state !is PageState.Loading &&
                rule.decide(uri.scheme, uri.host, WebFrame.Main, isLink = false) != WebDecision.Allow
            ) return
            val loading = state as? PageState.Loading
            val failed = uri?.toString() ?: loading?.url ?: address
            val message = error?.description?.toString()?.takeIf { it.isNotBlank() }
                ?: target.context.getString(R.string.ferrux_page_failed)
            mainLink = false
            move(PageState.Failed(message, failed?.let { PageState.Loading(it, loading?.own ?: false) }))
        }

        override fun onReceivedSslError(view: WebView?, handler: SslErrorHandler, error: SslError?) {
            if (view != null && view !== this@WebContent.view) {
                handler.cancel()
                return
            }
            val failedUrl = error?.url
            val main = when (val current = state) {
                is PageState.Loading -> current.url
                is PageState.Shown -> current.url
                else -> view?.url
            }
            handler.cancel()
            if (failedUrl == null || (!samePage(failedUrl, main) && !samePage(failedUrl, view?.url))) return
            if (loadingStopped || paused) return
            val loading = state as? PageState.Loading
            mainLink = false
            val retry = PageState.Loading(failedUrl, loading?.own ?: false)
            val message = view?.context?.getString(R.string.ferrux_page_failed).orEmpty()
            move(PageState.Failed(message, retry))
        }

        override fun onRenderProcessGone(view: WebView?, detail: RenderProcessGoneDetail?): Boolean {
            if (view != null && view === this@WebContent.view) {
                val target = when (val current = state) {
                    is PageState.Shown -> PageState.Loading(current.url, own = false)
                    is PageState.Loading -> current
                    else -> null
                }
                val message = view.context.getString(R.string.ferrux_page_failed)
                mainLink = false
                loadingStopped = false
                destroyWebView(deleteProfile = false)
                move(PageState.Failed(message, target))
                generation++
            }
            return true
        }
    }
}
