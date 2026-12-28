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

private fun newProfile() = "$PROFILE_PREFIX${UUID.randomUUID()}"

/** What the page is doing. Every change goes through [WebContent.move]. */
private sealed interface PageState {
    data object Nothing : PageState
    data class Loading(val url: String, val own: Boolean) : PageState
    data class Shown(val url: String) : PageState
    data class Failed(val message: String, val retry: Loading?) : PageState
}

/** The props that decide what the WebView loads and which store it uses. */
private data class Asked(val address: String?, val hosts: List<String>, val persistent: Boolean)

/**
 * `Web`: a WebView with the spec's navigation rules, without a JavaScript interface, file or
 * content access, mixed content or third-party cookies. A non-persistent node gets its own
 * WebView profile where profiles exist and deletes it when the node goes; elsewhere its data
 * shares the default store and is never cleared, so persistent pages keep theirs.
 */
internal class WebContent(private val node: Node, private val renderer: Renderer) : ViewContent {
    private val rule = WebNavigationRule(null, emptyList())
    private var view: WebView? = null
    private var saved: Bundle? = null
    private var asked = Asked(null, emptyList(), node.props.persistent)
    private var reported: String? = null
    private var mainLink = false
    private var allowedMain = false
    private var allowedOwn = false
    private var paused = true
    private var released = false

    private var generation by mutableIntStateOf(0)
    private var state by mutableStateOf<PageState>(PageState.Nothing)
    private var canGoBack by mutableStateOf(false)

    /** Never used twice, in this process or the next: node ids start again, and data must not come back with them. */
    private var profile = newProfile()

    @Composable
    override fun Content(modifier: Modifier, padding: PaddingValues) {
        val context = LocalContext.current
        val props = node.props
        val version = generation
        LaunchedEffect(context, version, props.address, props.hosts, props.persistent) {
            sync(context, Asked(props.address, props.hosts, props.persistent))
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
    private fun sync(context: Context, next: Asked) {
        if (released) return
        val previous = asked
        if (previous == next) {
            if (state == PageState.Nothing) requestAddress(context)
            return
        }
        asked = next
        if (previous.hosts != next.hosts) rule.setHosts(next.hosts)
        if (previous.persistent != next.persistent) {
            saved = null
            reported = null
            mainLink = false
            allowedMain = false
            allowedOwn = false
            destroyWebView(deleteProfile = !previous.persistent)
            generation++
            rule.abandon()
            rule.setAddress(hostOf(next.address))
            requestAddress(context)
            return
        }
        if (previous.address != next.address) {
            reported = null
            mainLink = false
            allowedMain = false
            allowedOwn = false
            rule.abandon()
            rule.setAddress(hostOf(next.address))
        }
        if (previous.address != next.address || state == PageState.Nothing) requestAddress(context)
    }

    private fun requestAddress(context: Context) {
        val target = asked.address
        if (target == null) move(PageState.Failed(context.getString(R.string.ferrux_bad_address), null))
        else load(context, target, own = true)
    }

    private fun load(context: Context, url: String, own: Boolean) {
        val uri = Uri.parse(url)
        if (!WebNavigationRule.isWebAddress(uri.scheme, uri.host)) {
            return move(PageState.Failed(context.getString(R.string.ferrux_bad_address), PageState.Loading(url, own)))
        }
        mainLink = false
        allowedMain = false
        allowedOwn = false
        move(PageState.Loading(url, own))
        if (!paused) view?.loadUrl(url)
    }

    private fun retry(context: Context) {
        val target = (state as? PageState.Failed)?.retry
        if (target == null) requestAddress(context) else load(context, target.url, target.own)
    }

    private fun move(next: PageState) {
        state = next
        when (next) {
            PageState.Nothing -> {}
            is PageState.Loading -> when {
                !next.own -> if (rule.isLoadingAddress) rule.abandon()
                rule.isLoadingAddress -> {}
                else -> rule.loadAddress()
            }
            is PageState.Shown, is PageState.Failed -> rule.settle()
        }
        view?.visibility = if (next is PageState.Failed) View.INVISIBLE else View.VISIBLE
        canGoBack = view?.canGoBack() == true
    }

    private fun obtain(context: Context): WebView {
        val existing = view
        if (existing != null && existing.context === context) {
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
        if (!asked.persistent && supportsProfiles) WebViewCompat.setProfile(created, profile)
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
        val restored = saved?.let(created::restoreState)
        saved = null
        // What could not be restored is loaded again, now or when it is resumed.
        val shown = (state as? PageState.Shown)?.takeIf { restored == null }
        move(if (shown == null) state else PageState.Loading(shown.url, own = false))
        if (paused) created.onPause() else (state as? PageState.Loading)?.let { created.loadUrl(it.url) }
        return created
    }

    private fun releaseView(view: WebView) {
        if (view === this.view) (view.parent as? ViewGroup)?.removeView(view)
    }

    override fun pause() {
        if (paused) return
        paused = true
        val current = view ?: return
        current.onPause()
        if (state is PageState.Loading) current.stopLoading()
    }

    override fun resume() {
        if (released || !paused) return
        paused = false
        val current = view ?: return
        current.onResume()
        (state as? PageState.Loading)?.let { load(current.context, it.url, it.own) }
    }

    override fun detach() {
        val current = view ?: return
        saved = if (state is PageState.Shown) Bundle().also { current.saveState(it) } else null
        destroyWebView(deleteProfile = false)
        paused = true
        mainLink = false
    }

    override fun release() {
        if (released) return
        released = true
        paused = true
        saved = null
        destroyWebView(deleteProfile = !asked.persistent)
    }

    private fun destroyWebView(deleteProfile: Boolean) {
        val current = view
        view = null
        canGoBack = false
        allowedMain = false
        allowedOwn = false
        if (current != null) {
            current.stopLoading()
            (current.parent as? ViewGroup)?.removeView(current)
            current.destroy()
        }
        if (deleteProfile) deleteProfile()
    }

    private fun deleteProfile() {
        if (!supportsProfiles) return
        val name = profile
        profile = newProfile()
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

    private fun samePage(first: String?, second: String?): Boolean {
        val a = first?.let(Uri::parse) ?: return false
        val b = second?.let(Uri::parse) ?: return false
        return a.scheme == b.scheme && a.host == b.host && a.port == b.port &&
            a.path.orEmpty().ifEmpty { "/" } == b.path.orEmpty().ifEmpty { "/" } && a.query == b.query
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
            val decision = rule.decide(uri.scheme, uri.host, frame, isLink, request.isRedirect)
            if (main) {
                if (decision == WebDecision.Allow) {
                    val loading = state as? PageState.Loading
                    val own = request.isRedirect && loading?.own == true && rule.isLoadingAddress
                    if (rule.isLoadingAddress && !own) rule.abandon()
                    allowedMain = true
                    allowedOwn = own
                } else {
                    mainLink = false
                    allowedMain = false
                    allowedOwn = false
                }
            }
            return when (decision) {
                WebDecision.Allow -> false
                WebDecision.Cancel -> true
                WebDecision.OpenInBrowser -> {
                    openBrowser(view?.context ?: this@WebContent.view?.context, uri)
                    true
                }
            }
        }

        override fun onPageStarted(view: WebView?, url: String?, favicon: Bitmap?) {
            val target = view?.takeIf { it === this@WebContent.view } ?: return
            val uri = url?.let(Uri::parse) ?: return
            val own: Boolean
            if (allowedMain) {
                own = allowedOwn
                allowedMain = false
                allowedOwn = false
            } else {
                val loading = state as? PageState.Loading
                // A form POST never reaches shouldOverrideUrlLoading: judge its main frame here too,
                // without a gesture, so only inside hosts may proceed.
                if (rule.decide(uri.scheme, uri.host, WebFrame.Main, isLink = false, redirect = false) != WebDecision.Allow) {
                    return leave(target)
                }
                own = loading?.own == true && rule.isLoadingAddress && samePage(uri.toString(), loading.url)
                if (rule.isLoadingAddress && !own) rule.abandon()
            }
            move(PageState.Loading(uri.toString(), own))
            refreshBack()
        }

        override fun onPageCommitVisible(view: WebView?, url: String?) {
            if (view == null || view !== this@WebContent.view) return
            if (paused || state is PageState.Failed) return
            if (rule.isLoadingAddress) rule.settle()
        }

        override fun doUpdateVisitedHistory(view: WebView?, url: String?, isReload: Boolean) {
            if (view != null && view === this@WebContent.view) refreshBack()
        }

        override fun onPageFinished(view: WebView?, url: String?) {
            val target = view?.takeIf { it === this@WebContent.view } ?: return
            refreshBack()
            if (state is PageState.Failed || paused) return
            mainLink = false
            allowedMain = false
            allowedOwn = false
            val ended = target.url ?: url ?: return
            if ((state as? PageState.Loading)?.own != true && ended != reported) {
                renderer.send(Event.Navigated(node.id, ended))
            }
            reported = ended
            move(PageState.Shown(ended))
        }

        override fun onReceivedError(view: WebView?, request: WebResourceRequest?, error: WebResourceError?) {
            val target = view?.takeIf { it === this@WebContent.view } ?: return
            if (request?.isForMainFrame != true || paused || state is PageState.Failed) return
            val uri = request.url
            if (uri != null && state !is PageState.Loading &&
                rule.decide(uri.scheme, uri.host, WebFrame.Main, isLink = false) != WebDecision.Allow
            ) return
            val loading = state as? PageState.Loading
            val failed = uri?.toString() ?: loading?.url ?: asked.address
            val message = error?.description?.toString()?.takeIf { it.isNotBlank() }
                ?: target.context.getString(R.string.ferrux_page_failed)
            mainLink = false
            move(PageState.Failed(message, failed?.let { PageState.Loading(it, loading?.own ?: false) }))
        }

        override fun onReceivedSslError(view: WebView?, handler: SslErrorHandler, error: SslError?) {
            handler.cancel()
            if (view != null && view !== this@WebContent.view) return
            val main = when (val current = state) {
                is PageState.Loading -> current.url
                is PageState.Shown -> current.url
                else -> return
            }
            val failedUrl = error?.url ?: return
            if (paused || (!samePage(failedUrl, main) && !samePage(failedUrl, view?.url))) return
            val own = (state as? PageState.Loading)?.own ?: false
            mainLink = false
            val message = view?.context?.getString(R.string.ferrux_page_failed).orEmpty()
            move(PageState.Failed(message, PageState.Loading(failedUrl, own)))
        }

        override fun onRenderProcessGone(view: WebView?, detail: RenderProcessGoneDetail?): Boolean {
            view?.takeIf { it === this@WebContent.view }?.let { gone ->
                val target = when (val current = state) {
                    is PageState.Shown -> PageState.Loading(current.url, own = false)
                    is PageState.Loading -> current
                    else -> null
                }
                mainLink = false
                destroyWebView(deleteProfile = false)
                move(PageState.Failed(gone.context.getString(R.string.ferrux_page_failed), target))
                generation++
            }
            return true
        }
    }
}
