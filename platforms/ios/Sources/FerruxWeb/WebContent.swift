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
    private var target: URL?
    private var reported: URL?
    private var hosts: [String] = []
    private var pendingAddressLoad = false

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
        webView.stopLoading()
        webView.removeFromSuperview()
        webView = Self.makeWebView(persistent: persistent)
        installWebView()
        hideFailure()
    }

    private func updateRule() {
        rule = WebNavigationRule(address: target, hosts: hosts)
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
            updateRule()
        }
        if props.address != address {
            address = props.address
            target = address.flatMap(URL.init(string:))
            updateRule()
            hideFailure()
            loadTarget()
        } else if replaced {
            if target != nil {
                loadTarget()
            } else {
                showFailure(URLError(.badURL).localizedDescription)
            }
        }
    }

    private var badAddress: String { URLError(.badURL).localizedDescription }

    private func loadTarget() {
        guard let target else {
            showFailure(badAddress)
            return
        }
        hideFailure()
        reported = target
        pendingAddressLoad = true
        rule.loadAddress()
        webView.load(URLRequest(url: target))
    }

    private func retry() {
        if target != nil {
            loadTarget()
        } else if let url = webView.url {
            hideFailure()
            pendingAddressLoad = true
            webView.load(URLRequest(url: url))
        } else {
            showFailure(badAddress)
        }
    }

    private func showFailure(_ message: String) {
        webView.isHidden = true
        unavailable?.removeFromSuperview()
        var configuration = UIContentUnavailableConfiguration.empty()
        configuration.image = UIImage(systemName: "exclamationmark.triangle")
        configuration.text = message
        configuration.button = .borderless()
        configuration.button.title = Words.refresh
        configuration.buttonProperties.primaryAction = UIAction { [weak self] _ in self?.retry() }
        let view = UIContentUnavailableView(configuration: configuration)
        pin(view)
        unavailable = view
    }

    private func hideFailure() {
        unavailable?.removeFromSuperview()
        unavailable = nil
        webView.isHidden = false
    }

    private func failed(_ error: Error) {
        let error = error as NSError
        if error.domain == NSURLErrorDomain, error.code == NSURLErrorCancelled { return }
        // WebKit's frame load interrupted by a policy decision, e.g. our cancel.
        if error.domain == "WebKitErrorDomain", error.code == 102 { return }
        if pendingAddressLoad {
            pendingAddressLoad = false
            rule.settle()
        }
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
        let decision = rule.decide(
            url: navigationAction.request.url,
            frame: frame,
            isLink: navigationAction.navigationType == .linkActivated
        )
        switch decision {
        case .allow:
            decisionHandler(.allow)
        case .cancel:
            decisionHandler(.cancel)
        case .openInBrowser:
            decisionHandler(.cancel)
            if let url = navigationAction.request.url { UIApplication.shared.open(url) }
        case .loadInMainFrame:
            decisionHandler(.cancel)
            webView.load(navigationAction.request)
        }
    }

    func webView(_: WKWebView, didStartProvisionalNavigation _: WKNavigation!) {
        hideFailure()
    }

    func webView(_: WKWebView, didFinish _: WKNavigation!) {
        hideFailure()
        guard let url = webView.url else { return }
        if pendingAddressLoad {
            pendingAddressLoad = false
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
        didFailProvisionalNavigation _: WKNavigation!,
        withError error: any Error
    ) {
        failed(error)
    }

    func webView(_: WKWebView, didFail _: WKNavigation!, withError error: any Error) {
        failed(error)
    }

    func webViewWebContentProcessDidTerminate(_ webView: WKWebView) {
        hideFailure()
        webView.reload()
    }

    isolated deinit {
        webView.stopLoading()
        webView.navigationDelegate = nil
    }
}
