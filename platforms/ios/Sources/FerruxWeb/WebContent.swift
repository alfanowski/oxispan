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
    private var rule = WebNavigationRule(address: nil, hosts: [])
    private var address: String?
    private var reported: URL?
    private var hosts: [String] = []
    /// The main-frame navigation whose callbacks belong to the load in progress.
    private var activeNavigation: WKNavigation?
    /// The latest allowed main-frame request while it is still in flight.
    private var inFlight: URLRequest?
    /// Whether the main-frame navigation in flight came from a followed link.
    private var mainLink = false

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
        activeNavigation = nil
        inFlight = nil
        mainLink = false
        webView.stopLoading()
        webView.removeFromSuperview()
        webView = Self.makeWebView(persistent: persistent)
        installWebView()
        hideFailure()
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
            rule.setHosts(hosts)
        }
        if props.address != address {
            address = props.address
            rule.setAddress(target)
            hideFailure()
            loadTarget()
        } else if replaced {
            loadTarget()
        }
    }

    private var badAddress: String { URLError(.badURL).localizedDescription }

    private func loadTarget() {
        guard let target, WebNavigationRule.isWebAddress(target) else {
            activeNavigation = nil
            inFlight = nil
            mainLink = false
            webView.stopLoading()
            rule.settle()
            showFailure(badAddress)
            return
        }
        hideFailure()
        reported = target
        mainLink = false
        rule.loadAddress()
        let request = URLRequest(url: target)
        inFlight = request
        activeNavigation = webView.load(request)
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

    private func failed(_ navigation: WKNavigation?, _ error: Error) {
        guard let navigation, navigation === activeNavigation else { return }
        activeNavigation = nil
        inFlight = nil
        mainLink = false
        let error = error as NSError
        let cancelled = (error.domain == NSURLErrorDomain && error.code == NSURLErrorCancelled)
            // WebKit's frame load interrupted by a policy decision, e.g. our cancel.
            || (error.domain == "WebKitErrorDomain" && error.code == 102)
        if cancelled {
            guard rule.isLoadingAddress else { return }
            rule.settle()
            showFailure(badAddress)
            return
        }
        rule.settle()
        showFailure(error.localizedDescription)
    }

    func webView(
        _ webView: WKWebView,
        decidePolicyFor navigationAction: WKNavigationAction,
        decisionHandler: @escaping @MainActor (WKNavigationActionPolicy) -> Void
    ) {
        let frame: WebFrame = switch navigationAction.targetFrame {
        case let target? where target.isMainFrame: .main
        case _?: .subframe
        case nil: .newWindow
        }
        let isLink = navigationAction.navigationType == .linkActivated
            || (frame == .main && navigationAction.navigationType == .other && inFlight != nil && mainLink)
        let decision = rule.decide(
            url: navigationAction.request.url,
            frame: frame,
            isLink: isLink
        )
        switch decision {
        case .allow:
            if frame != .subframe {
                inFlight = navigationAction.request
                mainLink = isLink
            }
            decisionHandler(.allow)
        case .cancel:
            let loadingAddress = frame == .main && rule.isLoadingAddress && !isLink
            if frame != .subframe {
                activeNavigation = nil
                inFlight = nil
                mainLink = false
            }
            decisionHandler(.cancel)
            if loadingAddress {
                rule.settle()
                showFailure(badAddress)
            }
        case .openInBrowser:
            if frame != .subframe {
                activeNavigation = nil
                inFlight = nil
                mainLink = false
            }
            decisionHandler(.cancel)
            if let url = navigationAction.request.url { UIApplication.shared.open(url) }
        case .loadInMainFrame:
            decisionHandler(.cancel)
            mainLink = isLink
            inFlight = navigationAction.request
            activeNavigation = webView.load(navigationAction.request)
        }
    }

    func webView(_: WKWebView, didStartProvisionalNavigation navigation: WKNavigation!) {
        guard let navigation, unavailable == nil else { return }
        if activeNavigation == nil { activeNavigation = navigation }
    }

    func webView(_: WKWebView, didFinish navigation: WKNavigation!) {
        guard let navigation, navigation === activeNavigation else { return }
        activeNavigation = nil
        inFlight = nil
        mainLink = false
        hideFailure()
        guard let url = webView.url else { return }
        if rule.isLoadingAddress {
            rule.settle()
            reported = url
            return
        }
        guard url != reported, let node else { return }
        reported = url
        node.send(.navigated(node.id, url.absoluteString))
    }

    func webView(
        _: WKWebView,
        didFailProvisionalNavigation navigation: WKNavigation!,
        withError error: any Error
    ) {
        failed(navigation, error)
    }

    func webView(_: WKWebView, didFail navigation: WKNavigation!, withError error: any Error) {
        failed(navigation, error)
    }

    func webViewWebContentProcessDidTerminate(_ webView: WKWebView) {
        hideFailure()
        activeNavigation = webView.reload()
    }

    isolated deinit {
        webView.stopLoading()
        webView.navigationDelegate = nil
    }
}
