import UIKit
import WebKit
import Ferrux

/// Links WebKit and registers the web cell.
public enum WebViews {
    /// Call once, before the app starts.
    @MainActor public static func register() {
        Views.register(.web) { WebContent() }
    }
}

@MainActor
private final class WebContent: UIView, ViewContent, WKNavigationDelegate {
    var view: UIView { self }

    private var webView: WKWebView
    private var node: Node?
    private var nodeId: NodeId?
    private var send: EventSink?
    private var address: String?
    private var reported: String?
    private var hosts: Set<String> = []
    private var persistent = false
    private var stopped = false

    override init(frame: CGRect) {
        webView = Self.makeWebView(persistent: false)
        super.init(frame: frame)
        install(webView)
        let ratio = heightAnchor.constraint(equalTo: widthAnchor, multiplier: 0.75)
        ratio.priority = .required - 1
        ratio.isActive = true
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError() }

    private static func makeWebView(persistent: Bool) -> WKWebView {
        let configuration = WKWebViewConfiguration()
        // No message handlers and no user scripts: JavaScript never gets a bridge.
        configuration.websiteDataStore = persistent ? .default() : .nonPersistent()
        return WKWebView(frame: .zero, configuration: configuration)
    }

    private func install(_ view: WKWebView) {
        view.navigationDelegate = self
        view.allowsBackForwardNavigationGestures = true
        view.translatesAutoresizingMaskIntoConstraints = false
        addSubview(view)
        NSLayoutConstraint.activate([
            view.leadingAnchor.constraint(equalTo: leadingAnchor),
            view.trailingAnchor.constraint(equalTo: trailingAnchor),
            view.topAnchor.constraint(equalTo: topAnchor),
            view.bottomAnchor.constraint(equalTo: bottomAnchor),
        ])
    }

    private func replaceWebView() {
        webView.navigationDelegate = nil
        webView.stopLoading()
        webView.removeFromSuperview()
        webView = Self.makeWebView(persistent: persistent)
        install(webView)
        stopped = false
    }

    func show(_ props: Props, _ node: Node, send: @escaping EventSink) {
        self.send = send
        self.node = node
        if nodeId != node.id {
            nodeId = node.id
            address = nil
            reported = nil
        }
        if props.persistent != persistent {
            persistent = props.persistent
            replaceWebView()
            address = nil
        }
        hosts = Set(props.hosts.map { $0.lowercased() })
        if let wanted = props.address, wanted != address {
            address = wanted
            reported = wanted
            if let url = URL(string: wanted) { webView.load(URLRequest(url: url)) }
        }
    }

    func pause() {
        webView.isHidden = true
        if webView.isLoading {
            webView.stopLoading()
            stopped = true
        }
    }

    func resume() {
        webView.isHidden = false
        guard stopped else { return }
        stopped = false
        if webView.url != nil {
            webView.reload()
        } else if let address, let url = URL(string: address) {
            webView.load(URLRequest(url: url))
        }
    }

    private func allows(_ url: URL) -> Bool {
        let scheme = url.scheme?.lowercased()
        guard scheme == "http" || scheme == "https", let host = url.host?.lowercased()
        else { return false }
        return hosts.contains(host) || url.absoluteString == address
    }

    func webView(
        _ webView: WKWebView,
        decidePolicyFor navigationAction: WKNavigationAction,
        decisionHandler: @escaping @MainActor (WKNavigationActionPolicy) -> Void
    ) {
        guard let url = navigationAction.request.url else {
            decisionHandler(.cancel)
            return
        }
        let allowed = allows(url)
        if navigationAction.targetFrame == nil {
            if allowed { webView.load(navigationAction.request) } else { UIApplication.shared.open(url) }
            decisionHandler(.cancel)
            return
        }
        if allowed {
            decisionHandler(.allow)
        } else {
            UIApplication.shared.open(url)
            decisionHandler(.cancel)
        }
    }

    func webView(_ webView: WKWebView, didFinish _: WKNavigation!) {
        guard let url = webView.url?.absoluteString, url != reported else { return }
        reported = url
        address = url
        guard let node, node.id == nodeId else { return }
        node.props.address = url
        send?(.navigated(node.id, url))
    }
}
