import Foundation

/// Where a navigation action is going.
package enum WebFrame: Equatable {
    case main
    case subframe
    case newWindow
}

/// What the renderer does with a navigation action.
package enum WebDecision: Equatable {
    case allow
    case cancel
    case openInBrowser
    case loadInMainFrame
}

/// The navigation rule of a web view: the host of its address and its
/// additional hosts stay inside; an outside http(s) link the user followed
/// opens in the browser; everything else is cancelled.
package struct WebNavigationRule: Equatable {
    private var hosts: Set<String>
    private var loadingAddress = false

    package init(address: URL?, hosts: [String]) {
        var hosts = Set(hosts.map { $0.lowercased() })
        if let host = address?.host?.lowercased() { hosts.insert(host) }
        self.hosts = hosts
    }

    /// The app's own address starts loading: its main frame may follow any
    /// http(s) redirect, and the host it reaches joins the inside ones.
    package mutating func loadAddress() {
        loadingAddress = true
    }

    /// The address load has finished or failed.
    package mutating func settle() {
        loadingAddress = false
    }

    package mutating func decide(url: URL?, frame: WebFrame, isLink: Bool) -> WebDecision {
        guard let url else { return .cancel }
        if frame == .subframe { return .allow }
        guard let scheme = url.scheme?.lowercased(), scheme == "http" || scheme == "https" else {
            return .cancel
        }
        guard let host = url.host?.lowercased() else { return .cancel }
        if loadingAddress, frame == .main, !isLink {
            hosts.insert(host)
            return .allow
        }
        let inside = hosts.contains(host)
        if inside { return frame == .newWindow ? .loadInMainFrame : .allow }
        guard isLink else { return .cancel }
        return .openInBrowser
    }
}
