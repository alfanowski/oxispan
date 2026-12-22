package dev.ferrux

import android.app.Activity
import android.content.ActivityNotFoundException
import android.content.Context
import android.content.Intent
import android.graphics.Bitmap
import android.net.Uri
import android.net.http.SslError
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

/**
 * `Web`: a WebView with the spec's navigation rules, without a JavaScript bridge, file or content
 * access, mixed content or third-party cookies. A non-persistent node gets a WebView profile of
 * its own where profiles exist and deletes it when the node goes; where they do not, its data
 * shares the app's default WebView store and is never cleared, so persistent pages keep theirs.
 */
internal class WebContent(private val node: Node, private val renderer: Renderer) : ViewContent {
    private val rule = WebNavigationRule(null, emptyList())
    private var webView: WebView? = null
    private var host: Context? = null
    private var persistent: Boolean = node.props.persistent
    private var address: String? = null
    private var hosts: List<String> = emptyList()
    private var profile: String? = null
    private var reported: String? = null
    private var current: String? = null
    private var pageReady = false
    private var loading = false
    private var pausedLoading = false
    private var mainLink = false
    private var needsTargetLoad = true
    private var restoreUrl: String? = null
    private var released = false

    private var generation by mutableIntStateOf(0)
    private var active by mutableStateOf(true)
    private var failure by mutableStateOf<String?>(null)
    private var canGoBack by mutableStateOf(false)

    @Composable
    override fun Content(modifier: Modifier, padding: PaddingValues) {
        val props = node.props
        val live = active
        val message = failure
        val context = LocalContext.current
        val version = generation
        LaunchedEffect(context, version, live, message, props.address, props.hosts, props.persistent) {
            if (live) show(context, props.address, props.hosts, props.persistent)
        }
        LaunchedEffect(message) {
            webView?.visibility = if (message == null) View.VISIBLE else View.INVISIBLE
        }
        if (!live || released) return
        BackHandler(enabled = canGoBack) { webView?.goBack() }
        Box(modifier.fillMaxSize().padding(padding)) {
            if (message == null || webView != null) {
                key(version) {
                    AndroidView(
                        factory = { obtain(it) },
                        modifier = Modifier.fillMaxSize(),
                        onRelease = ::releaseView,
                    )
                }
            }
            if (message != null) {
                Box(Modifier.matchParentSize().background(MaterialTheme.colorScheme.surface)) {
                    Unavailable(message, modifier = Modifier.fillMaxSize()) {
                        Button(onClick = ::retry) { Text(stringResource(R.string.ferrux_refresh)) }
                    }
                }
            }
        }
    }

    private fun show(context: Context, nextAddress: String?, nextHosts: List<String>, nextPersistent: Boolean) {
        if (released) return
        if (hosts != nextHosts) {
            hosts = nextHosts
            rule.setHosts(nextHosts)
        }
        if (persistent != nextPersistent) {
            persistent = nextPersistent
            destroyWebView(deleteProfile = true)
            failure = null
            needsTargetLoad = true
            restoreUrl = null
            generation++
            return
        }
        if (address != nextAddress) {
            address = nextAddress
            rule.settle()
            rule.setAddress(nextAddress)
            failure = null
            reported = null
            current = null
            pageReady = false
            loading = false
            pausedLoading = false
            needsTargetLoad = true
            restoreUrl = null
        }
        if (failure != null) return
        val view = webView
        if (view == null || host !== context) return
        if (needsTargetLoad) {
            needsTargetLoad = false
            loadTarget(view)
        } else if (restoreUrl != null) {
            val url = restoreUrl ?: return
            restoreUrl = null
            loadDirect(view, url)
        } else if (pausedLoading) {
            pausedLoading = false
            if (pageReady) view.reload() else {
                needsTargetLoad = true
                loadTarget(view)
            }
        }
    }

    private fun retry() {
        needsTargetLoad = true
        failure = null
    }

    private fun obtain(context: Context): WebView {
        val existing = webView
        if (existing != null && host === context) {
            (existing.parent as? ViewGroup)?.removeView(existing)
            return existing
        }
        if (existing != null) {
            saveRestore()
            destroyWebView(deleteProfile = false)
            rule.settle()
            if (!pageReady) {
                rule.setAddress(address)
                needsTargetLoad = true
            }
            pageReady = false
            loading = false
            pausedLoading = false
            canGoBack = false
        }
        return createWebView(context)
    }

    private fun createWebView(context: Context): WebView {
        val view = WebView(context)
        if (!persistent && supportsProfiles) {
            val name = profile ?: "$PROFILE_PREFIX${UUID.randomUUID()}".also { profile = it }
            WebViewCompat.setProfile(view, name)
        }
        view.settings.apply {
            javaScriptEnabled = true
            allowFileAccess = false
            allowContentAccess = false
            mixedContentMode = WebSettings.MIXED_CONTENT_NEVER_ALLOW
            safeBrowsingEnabled = true
            // New windows arrive as main-frame navigations: the rule keeps an inside one in the
            // main frame, opens a followed outside one in the browser and cancels a scripted one.
            setSupportMultipleWindows(false)
        }
        // Before any other CookieManager call: they have no effect afterwards.
        CookieManager.getInstance().setAcceptThirdPartyCookies(view, false)
        view.webViewClient = Client()
        webView = view
        host = context
        canGoBack = false
        if (failure != null) view.visibility = View.INVISIBLE
        return view
    }

    private fun releaseView(view: WebView) {
        if (view === webView) (view.parent as? ViewGroup)?.removeView(view)
    }

    private fun loadTarget(view: WebView) {
        val target = address
        if (target == null || !WebNavigationRule.isWebAddress(target)) {
            rule.settle()
            failure = view.context.getString(R.string.ferrux_bad_address)
            return
        }
        failure = null
        reported = target
        current = target
        pageReady = false
        loading = true
        pausedLoading = false
        mainLink = false
        rule.loadAddress()
        view.loadUrl(target)
    }

    private fun loadDirect(view: WebView, url: String) {
        failure = null
        current = url
        pageReady = false
        loading = true
        pausedLoading = false
        mainLink = false
        rule.settle()
        view.loadUrl(url)
    }

    private fun saveRestore() {
        restoreUrl = if (failure == null && pageReady && current != null) current else null
    }

    override fun pause() {
        if (!active) return
        active = false
        val view = webView ?: return
        view.onPause()
        if (loading) {
            loading = false
            pausedLoading = true
            view.stopLoading()
        }
    }

    override fun resume() {
        if (released || active) return
        active = true
        webView?.onResume()
    }

    override fun detach() {
        if (webView == null) return
        saveRestore()
        destroyWebView(deleteProfile = false)
        rule.settle()
        if (!pageReady) {
            rule.setAddress(address)
            needsTargetLoad = true
        }
        pageReady = false
        loading = false
        pausedLoading = false
        canGoBack = false
    }

    override fun release() {
        if (released) return
        released = true
        active = false
        destroyWebView(deleteProfile = true)
    }

    private fun destroyWebView(deleteProfile: Boolean) {
        val view = webView
        webView = null
        host = null
        canGoBack = false
        if (view != null) {
            view.stopLoading()
            (view.parent as? ViewGroup)?.removeView(view)
            view.destroy()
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

    private inner class Client : WebViewClient() {
        override fun shouldOverrideUrlLoading(view: WebView?, request: WebResourceRequest?): Boolean {
            if (request == null) return true
            val url = request.url?.toString() ?: return true
            val frame = if (request.isForMainFrame) WebFrame.Main else WebFrame.Subframe
            val isLink = if (request.isRedirect && request.isForMainFrame) mainLink else request.hasGesture()
            if (request.isForMainFrame && !request.isRedirect) mainLink = isLink
            return when (rule.decide(url, frame, isLink)) {
                WebDecision.Allow -> false
                WebDecision.Cancel -> true
                WebDecision.OpenInBrowser -> {
                    openBrowser(view?.context ?: host, request.url)
                    true
                }
                WebDecision.LoadInMainFrame -> {
                    view?.loadUrl(url)
                    true
                }
            }
        }

        override fun onPageStarted(view: WebView?, url: String?, favicon: Bitmap?) {
            canGoBack = view?.canGoBack() == true
        }

        override fun doUpdateVisitedHistory(view: WebView?, url: String?, isReload: Boolean) {
            canGoBack = view?.canGoBack() == true
        }

        override fun onPageFinished(view: WebView?, url: String?) {
            val target = view ?: return
            canGoBack = target.canGoBack()
            loading = false
            pausedLoading = false
            val ended = target.url ?: url ?: return
            if (failure != null) return
            current = ended
            pageReady = true
            if (rule.isLoadingAddress) {
                rule.settle()
                reported = ended
                return
            }
            if (ended != reported) {
                reported = ended
                renderer.send(Event.Navigated(node.id, ended))
            }
        }

        override fun onReceivedError(view: WebView?, request: WebResourceRequest?, error: WebResourceError?) {
            if (request?.isForMainFrame != true || !active) return
            val message = error?.description?.toString()?.takeIf { it.isNotBlank() }
                ?: view?.context?.getString(R.string.ferrux_page_failed).orEmpty()
            rule.settle()
            loading = false
            pausedLoading = false
            pageReady = false
            needsTargetLoad = true
            failure = message
        }

        override fun onReceivedSslError(view: WebView?, handler: SslErrorHandler, error: SslError?) {
            handler.cancel()
            failure = view?.context?.getString(R.string.ferrux_page_failed).orEmpty()
            rule.settle()
            loading = false
            pageReady = false
        }

        override fun onRenderProcessGone(view: WebView?, detail: RenderProcessGoneDetail?): Boolean {
            if (view != null && view === webView) {
                val message = view.context.getString(R.string.ferrux_page_failed)
                destroyWebView(deleteProfile = false)
                rule.settle()
                loading = false
                pausedLoading = false
                pageReady = false
                needsTargetLoad = true
                failure = message
                generation++
            }
            return true
        }
    }
}
