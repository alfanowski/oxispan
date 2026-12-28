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
    private var navigation = WebNavigation<ObjectIdentifier, URLRequest>(addressHost: nil, hosts: [])
    private var address: String?
    private var reported: URL?
    private var hosts: [String] = []
    private var mediaSuspended = false

    init(node: Node) {
        self.node = node
        let persistent = node.props.persistent
        self.persistent = persistent
        webView = Self.makeWebView(persistent: persistent)
        super.init(frame: .zero)
        _ = navigation.pause()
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

    private func issue(_ request: URLRequest) {
        let loaded = webView.load(request)
        if case .fail = navigation.loaded(id: loaded.map(ObjectIdentifier.init)) {
            showFailure(badAddress)
        }
    }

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
            hideFailure()
            loadTarget()
        } else if replaced {
            loadTarget()
        }
    }

    private var badAddress: String { URLError(.badURL).localizedDescription }

    private func loadTarget() {
        let target = address.flatMap(URL.init(string:))
        let page = target.map(WebPage.init)
        guard let target, let page, page.webHost != nil else {
            navigation.setAddress(request: nil, page: nil)
            webView.stopLoading()
            showFailure(badAddress)
            return
        }
        hideFailure()
        reported = target
        let request = URLRequest(url: target)
        navigation.setAddress(request: request, page: page)
        if case .load(let request) = navigation.start(request, page: page, own: true) { issue(request) }
    }

    func pause() {
        setMediaSuspended(true)
        if case .stop = navigation.pause() { webView.stopLoading() }
    }

    func resume() {
        setMediaSuspended(false)
        if case .load(let request) = navigation.resume() { issue(request) }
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

    private func failed(_ nav: WKNavigation?, _ error: any Error) {
        guard let nav, case .error = navigation.failed(id: ObjectIdentifier(nav)) else { return }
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
        let effect = navigation.request(
            navigationAction.request, url: navigationAction.request.url, frame: frame, kind: kind
        )
        switch effect {
        case .allow:
            decisionHandler(.allow)
        case .cancel:
            decisionHandler(.cancel)
        case .fail:
            decisionHandler(.cancel)
            showFailure(badAddress)
        case .open(let request):
            decisionHandler(.cancel)
            if let url = request.url { UIApplication.shared.open(url) }
        case .load(let request):
            decisionHandler(.cancel)
            issue(request)
        default:
            break
        }
    }

    func webView(_: WKWebView, didStartProvisionalNavigation nav: WKNavigation!) {
        guard let nav, unavailable == nil else { return }
        let url = webView.url
        guard let url else { return }
        if case .stop = navigation.started(
            id: ObjectIdentifier(nav), WebPage(url), request: URLRequest(url: url)
        ) { webView.stopLoading() }
    }

    func webView(_: WKWebView, didCommit nav: WKNavigation!) {
        guard let nav else { return }
        let url = webView.url
        if case .own = navigation.commit(id: ObjectIdentifier(nav), url.map(WebPage.init)), let url {
            reported = url
        }
    }

    func webView(_: WKWebView, didReceiveServerRedirectForProvisionalNavigation nav: WKNavigation!) {
        guard let nav else { return }
        navigation.redirected(id: ObjectIdentifier(nav))
    }

    func webView(_: WKWebView, didFinish nav: WKNavigation!) {
        guard let nav else { return }
        let url = webView.url
        switch navigation.finished(id: ObjectIdentifier(nav), url.map(WebPage.init)) {
        case .own:
            hideFailure()
            if let url { reported = url }
        case .page:
            hideFailure()
            guard let url, url != reported, let node else { return }
            reported = url
            node.send(.navigated(node.id, url.absoluteString))
        case .ended:
            hideFailure()
        default:
            break
        }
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

    func webViewWebContentProcessDidTerminate(_: WKWebView) {
        switch navigation.terminated() {
        case .load(let request):
            hideFailure()
            issue(request)
        case .held:
            hideFailure()
        case .unavailable:
            showFailure(URLError(.cannotLoadFromNetwork).localizedDescription)
        default:
            break
        }
    }

    isolated deinit {
        webView.stopLoading()
        webView.navigationDelegate = nil
    }
}
