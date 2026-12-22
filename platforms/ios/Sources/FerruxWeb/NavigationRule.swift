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
    /// The additional hosts the app named.
    private var hosts: Set<String>
    /// The host of the address the app gave last, if it has one.
    private var addressHost: String?
    /// The hosts the address load reached through redirects.
    private var joined: Set<String> = []
    private var loadingAddress = false

    package init(address: URL?, hosts: [String]) {
        self.hosts = Set(hosts.map { $0.lowercased() })
        addressHost = address?.host?.lowercased()
    }

    /// Whether the app's own address is loading now.
    package var isLoadingAddress: Bool { loadingAddress }

    /// Replaces the additional hosts, keeping an address load in progress and
    /// the hosts it already reached.
    package mutating func setHosts(_ hosts: [String]) {
        self.hosts = Set(hosts.map { $0.lowercased() })
    }

    /// Changes the app's address. What the old one reached no longer belongs
    /// to the new one.
    package mutating func setAddress(_ address: URL?) {
        addressHost = address?.host?.lowercased()
        joined.removeAll()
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

    private func contains(_ host: String) -> Bool {
        hosts.contains(host) || joined.contains(host) || addressHost == host
    }

    package mutating func decide(url: URL?, frame: WebFrame, isLink: Bool) -> WebDecision {
        guard let url else { return .cancel }
        if frame == .subframe { return .allow }
        guard let scheme = url.scheme?.lowercased(), scheme == "http" || scheme == "https" else {
            return .cancel
        }
        guard let host = url.host?.lowercased() else { return .cancel }
        if loadingAddress, frame == .main, !isLink {
            joined.insert(host)
            return .allow
        }
        if contains(host) { return frame == .newWindow ? .loadInMainFrame : .allow }
        guard isLink else { return .cancel }
        return .openInBrowser
    }
}
