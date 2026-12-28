import UIKit
import WebKit
import Ferrux

/// Links the framework and registers the web view.
@MainActor
public enum WebViews: Module {
    public static func register(in registry: Registry) {
        registry.register(.web) { WebContent(node: $0) }
    }
}

@MainActor
private final class WebContent: UIView, ViewContent, WKNavigationDelegate {
    var view: UIView { self }
    var ratio: CGFloat? { 0.75 }

    private weak var node: Node?
    private var webView: WKWebView
    private var persistent: Bool
    private var unavailable: UIContentUnavailableView?
    private var navigation = WebNavigation<ObjectIdentifier>(addressHost: nil, hosts: [])
    private var address: String?
    private var reported: URL?
    private var hosts: [String] = []
    /// The latest allowed main-frame request while it is still in flight.
    private var inFlight: URLRequest?
    /// Whether the view is off screen and its page must stay quiet.
    private var paused = true
    private var mediaSuspended = false
    /// The main-frame request to resume after a pause stopped it, or the one deferred during it.
    private var stopped: URLRequest?
    private var stoppedOwn = false

    init(node: Node) {
        self.node = node
        let persistent = node.props.persistent
        self.persistent = persistent
        webView = Self.makeWebView(persistent: persistent)
        super.init(frame: .zero)
        installWebView()
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError() }

    private static func makeWebView(persistent: Bool) -> WKWebView {
        let configuration = WKWebViewConfiguration()
        // No message handlers and no user scripts: JavaScript never gets a bridge.
        configuration.websiteDataStore = persistent ? .default() : .nonPersistent()
        return WKWebView(frame: .zero, configuration: configuration)
    }

    private func installWebView() {
        webView.navigationDelegate = self
        webView.allowsBackForwardNavigationGestures = true
        pin(webView)
        if let unavailable { bringSubviewToFront(unavailable) }
    }

    private func replaceWebView() {
        webView.navigationDelegate = nil
        navigation.detach()
        inFlight = nil
        stopped = nil
        stoppedOwn = false
        webView.stopLoading()
        webView.removeFromSuperview()
        webView = Self.makeWebView(persistent: persistent)
        mediaSuspended = false
        installWebView()
        hideFailure()
    }

    private func setMediaSuspended(_ suspended: Bool) {
        guard mediaSuspended != suspended else { return }
        mediaSuspended = suspended
        webView.setAllMediaPlaybackSuspended(suspended, completionHandler: nil)
    }

    /// Starts a main-frame load now, or holds it until the view is on screen again.
    private func start(_ request: URLRequest, own: Bool = false) {
        if paused {
            stopped = request
            stoppedOwn = own
            inFlight = nil
            return
        }
        guard let url = request.url else { return }
        navigation.start(WebPage(url), own: own)
        stopped = nil
        stoppedOwn = false
        inFlight = request
        webView.load(request)
    }

    private var target: URL? { address.flatMap(URL.init(string:)) }

    func show() {
        guard let node else { return }
        let props = node.props
        let replaced = props.persistent != persistent
        if replaced {
            persistent = props.persistent
            replaceWebView()
        }
        if props.hosts != hosts {
            hosts = props.hosts
            navigation.setHosts(hosts)
        }
        if props.address != address {
            address = props.address
            navigation.setAddress(target?.host)
            hideFailure()
            loadTarget()
        } else if replaced {
            loadTarget()
        }
    }

    private var badAddress: String { URLError(.badURL).localizedDescription }

    private func loadTarget() {
        guard let target, WebNavigationRule.isWebAddress(target) else {
            navigation.detach()
            inFlight = nil
            stopped = nil
            stoppedOwn = false
            webView.stopLoading()
            showFailure(badAddress)
            return
        }
        hideFailure()
        reported = target
        start(URLRequest(url: target), own: true)
    }

    func pause() {
        guard !paused else { return }
        paused = true
        setMediaSuspended(true)
        guard let request = inFlight else { return }
        stopped = request
        stoppedOwn = navigation.isLoadingAddress
        inFlight = nil
        navigation.detach()
        webView.stopLoading()
    }

    func resume() {
        guard paused else { return }
        paused = false
        setMediaSuspended(false)
        guard let request = stopped else { return }
        let own = stoppedOwn
        stopped = nil
        stoppedOwn = false
        start(request, own: own)
    }

    private func showFailure(_ message: String) {
        webView.isHidden = true
        unavailable?.removeFromSuperview()
        var configuration = UIContentUnavailableConfiguration.empty()
        configuration.image = UIImage(systemName: "exclamationmark.triangle")
        configuration.text = message
        configuration.button = .borderless()
        configuration.button.title = Words.refresh
        configuration.buttonProperties.primaryAction = UIAction { [weak self] _ in self?.loadTarget() }
        let view = UIContentUnavailableView(configuration: configuration)
        pin(view)
        unavailable = view
    }

    private func hideFailure() {
        unavailable?.removeFromSuperview()
        unavailable = nil
        webView.isHidden = false
    }

    private func failed(_ nav: WKNavigation?, _ error: Error) {
        guard let nav, navigation.failed(id: ObjectIdentifier(nav)) != nil else { return }
        inFlight = nil
        let error = error as NSError
        let cancelled = (error.domain == NSURLErrorDomain && error.code == NSURLErrorCancelled)
            // WebKit's frame load interrupted by a policy decision, e.g. our cancel.
            || (error.domain == "WebKitErrorDomain" && error.code == 102)
        if cancelled { return }
        showFailure(error.localizedDescription)
    }

    func webView(
        _: WKWebView,
        decidePolicyFor navigationAction: WKNavigationAction,
        decisionHandler: @escaping @MainActor (WKNavigationActionPolicy) -> Void
    ) {
        let frame: WebFrame = switch navigationAction.targetFrame {
        case let target? where target.isMainFrame: .main
        case _?: .subframe
        case nil: .newWindow
        }
        let kind: WebNavigationKind = switch navigationAction.navigationType {
        case .linkActivated: .link
        case .formSubmitted: .form
        case .formResubmitted: .formResubmitted
        case .backForward: .backForward
        case .reload: .reload
        case .other: .other
        @unknown default: .other
        }
        guard let url = navigationAction.request.url else {
            decisionHandler(.cancel)
            return
        }
        let result = navigation.request(WebPage(url), frame: frame, kind: kind)
        let main = frame != .subframe
        switch result.decision {
        case .allow:
            if main { inFlight = navigationAction.request }
            decisionHandler(.allow)
        case .cancel:
            if main { inFlight = nil }
            decisionHandler(.cancel)
            if result.ownEnded { showFailure(badAddress) }
        case .openInBrowser:
            if main { inFlight = nil }
            decisionHandler(.cancel)
            if let url = navigationAction.request.url { UIApplication.shared.open(url) }
        case .loadInMainFrame:
            decisionHandler(.cancel)
            start(navigationAction.request)
        }
    }

    func webView(_: WKWebView, didStartProvisionalNavigation nav: WKNavigation!) {
        guard let nav, !paused, unavailable == nil else { return }
        guard let url = webView.url else { return }
        let result = navigation.started(id: ObjectIdentifier(nav), WebPage(url))
        if result.decision != .allow {
            webView.stopLoading()
        }
    }

    func webView(_: WKWebView, didCommit nav: WKNavigation!) {
        guard let nav else { return }
        if navigation.commit(id: ObjectIdentifier(nav), webView.url.map(WebPage.init)),
           let url = webView.url {
            reported = url
        }
    }

    func webView(_: WKWebView, didReceiveServerRedirectForProvisionalNavigation _: WKNavigation!) {
        // The redirect's policy decision arrives first and already updated the pending navigation.
    }

    func webView(_: WKWebView, didFinish nav: WKNavigation!) {
        guard let nav else { return }
        let result = navigation.finished(
            id: ObjectIdentifier(nav),
            webView.url.map(WebPage.init)
        )
        guard result.ended else { return }
        inFlight = nil
        hideFailure()
        guard let url = webView.url else { return }
        if result.own {
            reported = url
            return
        }
        guard url != reported, let node else { return }
        reported = url
        node.send(.navigated(node.id, url.absoluteString))
    }

    func webView(
        _: WKWebView,
        didFailProvisionalNavigation nav: WKNavigation!,
        withError error: any Error
    ) {
        failed(nav, error)
    }

    func webView(_: WKWebView, didFail nav: WKNavigation!, withError error: any Error) {
        failed(nav, error)
    }

    func webViewWebContentProcessDidTerminate(_ webView: WKWebView) {
        let pending: URLRequest?
        let pendingOwn: Bool
        if paused, let stopped {
            (pending, pendingOwn) = (stopped, stoppedOwn)
        } else if let inFlight {
            (pending, pendingOwn) = (inFlight, navigation.isLoadingAddress)
        } else {
            (pending, pendingOwn) = (nil, false)
        }
        let desired = target.flatMap { WebNavigationRule.isWebAddress($0) ? URLRequest(url: $0) : nil }
        let request = pending ?? webView.url.map { URLRequest(url: $0) } ?? desired
        navigation.detach()
        inFlight = nil
        if let request {
            hideFailure()
            if paused {
                stopped = request
                stoppedOwn = pendingOwn
                return
            }
            stopped = nil
            stoppedOwn = false
            start(request, own: pendingOwn)
        } else {
            stopped = nil
            stoppedOwn = false
            showFailure(URLError(.cannotLoadFromNetwork).localizedDescription)
        }
    }

    isolated deinit {
        webView.stopLoading()
        webView.navigationDelegate = nil
    }
}
