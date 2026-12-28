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
    /// The host the address load reached most recently, joined when it settles.
    private var reached: String?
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
        reached = nil
    }

    /// The app's own address starts loading: its main frame may follow any
    /// http(s) redirect, and the host where it ends joins the inside ones.
    package mutating func loadAddress() {
        loadingAddress = true
        reached = nil
    }

    /// The address load has committed or failed; only the host where it ended joins.
    package mutating func settle() {
        loadingAddress = false
        if let reached { joined.insert(reached) }
        reached = nil
    }

    /// The address load was left before it committed: what it reached does not join.
    package mutating func abandon() {
        loadingAddress = false
        reached = nil
    }

    /// Whether `url` is an http(s) address with a host.
    package static func isWebAddress(_ url: URL?) -> Bool { webHost(url) != nil }

    private static func webHost(_ url: URL?) -> String? {
        guard let url,
              let scheme = url.scheme?.lowercased(), scheme == "http" || scheme == "https",
              let host = url.host?.lowercased(), !host.isEmpty
        else { return nil }
        return host
    }

    private func contains(_ host: String) -> Bool {
        hosts.contains(host) || joined.contains(host) || addressHost == host
    }

    package mutating func decide(url: URL?, frame: WebFrame, isLink: Bool) -> WebDecision {
        guard let url else { return .cancel }
        if frame == .subframe { return .allow }
        guard let host = Self.webHost(url) else { return .cancel }
        if loadingAddress, frame == .main, !isLink {
            reached = host
            return .allow
        }
        if contains(host) { return frame == .newWindow ? .loadInMainFrame : .allow }
        guard isLink else { return .cancel }
        return .openInBrowser
    }
}
