import UIKit
import WebKit
import Ferrux

/// Links WebKit and registers the web cell.
public enum WebViews {
    /// Call once, before the app starts.
    @MainActor public static func register() {
        Views.register(.web) { WebContent(node: $0) }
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
    private var needsLoad = false
    private var stopped = false
    private var active = false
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
        webView.translatesAutoresizingMaskIntoConstraints = false
        addSubview(webView)
        NSLayoutConstraint.activate([
            webView.leadingAnchor.constraint(equalTo: leadingAnchor),
            webView.trailingAnchor.constraint(equalTo: trailingAnchor),
            webView.topAnchor.constraint(equalTo: topAnchor),
            webView.bottomAnchor.constraint(equalTo: bottomAnchor),
        ])
        if let unavailable { bringSubviewToFront(unavailable) }
    }

    private func replaceWebView() {
        webView.navigationDelegate = nil
        webView.stopLoading()
        webView.removeFromSuperview()
        webView = Self.makeWebView(persistent: persistent)
        installWebView()
        needsLoad = address != nil
        stopped = false
        hideFailure()
    }

    private func updateRule() {
        rule = WebNavigationRule(address: target, hosts: hosts)
    }

    func show() {
        guard let node else { return }
        let props = node.props
        if props.persistent != persistent {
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
            needsLoad = address != nil
            stopped = false
            hideFailure()
        }
        if active, needsLoad { loadTarget() }
    }

    func pause() {
        active = false
        if webView.isLoading {
            webView.stopLoading()
            stopped = true
        }
    }

    func resume() {
        active = true
        if needsLoad {
            loadTarget()
            return
        }
        guard stopped else { return }
        stopped = false
        if webView.url != nil {
            webView.reload()
        } else if let target {
            webView.load(URLRequest(url: target))
        }
    }

    private func loadTarget() {
        needsLoad = false
        stopped = false
        guard let target else {
            showFailure()
            return
        }
        hideFailure()
        reported = target
        pendingAddressLoad = true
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
            showFailure()
        }
    }

    private func showFailure() {
        webView.isHidden = true
        unavailable?.removeFromSuperview()
        var configuration = UIContentUnavailableConfiguration.empty()
        configuration.image = UIImage(systemName: "exclamationmark.triangle")
        configuration.text = Words.pageUnavailable
        configuration.button = .borderless()
        configuration.button.title = Words.tryAgain
        configuration.buttonProperties.primaryAction = UIAction { [weak self] _ in self?.retry() }
        let view = UIContentUnavailableView(configuration: configuration)
        view.translatesAutoresizingMaskIntoConstraints = false
        addSubview(view)
        NSLayoutConstraint.activate([
            view.leadingAnchor.constraint(equalTo: leadingAnchor),
            view.trailingAnchor.constraint(equalTo: trailingAnchor),
            view.topAnchor.constraint(equalTo: topAnchor),
            view.bottomAnchor.constraint(equalTo: bottomAnchor),
        ])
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
        guard active else { return }
        showFailure()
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
        guard active else {
            if webView.url != nil {
                stopped = true
            } else {
                needsLoad = true
            }
            return
        }
        hideFailure()
        if webView.url != nil {
            webView.reload()
        } else {
            loadTarget()
        }
    }

    isolated deinit {
        webView.stopLoading()
        webView.navigationDelegate = nil
    }
}
