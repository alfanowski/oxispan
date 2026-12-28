import Foundation

/// Which frame asked to navigate.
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

/// The kind of navigation WebKit reports, kept without WebKit types.
package enum WebNavigationKind: Equatable {
    case other
    case link
    case form
    case backForward
    case reload
    case formResubmitted
}

/// The parts of an address a navigation is matched on, already parsed by the system. It compares
/// the same page across callbacks that spell the URL slightly differently (a missing trailing
/// slash, a host's case) without parsing anything.
package struct WebPage: Equatable {
    package let scheme: String?
    package let host: String?
    package let port: Int?
    package let path: String
    package let query: String?

    package init(
        scheme: String?,
        host: String?,
        port: Int?,
        path: String,
        query: String?
    ) {
        self.scheme = scheme
        self.host = host
        self.port = port
        self.path = path
        self.query = query
    }

    package init(_ url: URL) {
        self.init(
            scheme: url.scheme,
            host: url.host,
            port: url.port,
            path: url.path,
            query: url.query
        )
    }

    package func same(_ other: WebPage) -> Bool {
        Self.sameText(scheme, other.scheme)
            && Self.sameText(host, other.host)
            && port == other.port
            && (path.isEmpty ? "/" : path) == (other.path.isEmpty ? "/" : other.path)
            && query == other.query
    }

    private static func sameText(_ first: String?, _ second: String?) -> Bool {
        if first == nil || second == nil { return first == second }
        return first?.lowercased() == second?.lowercased()
    }
}

/// The host rule of a `Web`: the host of its address and its additional hosts stay inside; an
/// outside http(s) link the user followed opens in the browser; everything else is cancelled.
///
/// It holds plain strings already parsed by the system, so it parses nothing and is tested without
/// a WebView. `WebNavigation` owns which navigation is in flight and calls this rule's ordinary
/// decision or its address-redirect trust, never both.
package struct WebNavigationRule: Equatable {
    private var hosts: Set<String>
    private var addressHost: String?
    private var joined: Set<String> = []
    private var reached: String?
    private var loadingAddress = false

    package init(addressHost: String?, hosts: [String]) {
        self.hosts = Set(hosts.compactMap(Self.normalize))
        self.addressHost = Self.normalize(addressHost)
    }

    /// Whether an app address navigation is between `loadAddress` and `settle` or `abandon`.
    package var isLoadingAddress: Bool { loadingAddress }

    /// Replaces the additional hosts, keeping an address load and the hosts it reached.
    package mutating func setHosts(_ hosts: [String]) {
        self.hosts = Set(hosts.compactMap(Self.normalize))
    }

    /// Changes the app's address. What the old one reached no longer belongs to the new one.
    package mutating func setAddress(_ host: String?) {
        addressHost = Self.normalize(host)
        joined.removeAll()
        reached = nil
    }

    /// The app's own address starts loading from `host`: its main frame may follow any http(s)
    /// redirect. After a resume it starts from where the last redirect led.
    package mutating func loadAddress(_ host: String?) {
        loadingAddress = true
        reached = Self.normalize(host)
    }

    /// The address load has committed: the host it ended on joins the inside ones.
    package mutating func settle() {
        guard loadingAddress else { return }
        loadingAddress = false
        if let reached { joined.insert(reached) }
        reached = nil
    }

    /// The address load was superseded or left before it ended: what it reached does not join.
    package mutating func abandon() {
        guard loadingAddress else { return }
        loadingAddress = false
        reached = nil
    }

    /// Trusts a redirect of the app's own address navigation and remembers where it reached.
    package mutating func ownRedirect(scheme: String?, host: String?) -> WebDecision {
        guard Self.isWebAddress(scheme: scheme, host: host) else { return .cancel }
        reached = Self.normalize(host)
        return .allow
    }

    package func decide(_ page: WebPage, frame: WebFrame, isLink: Bool) -> WebDecision {
        if frame == .subframe { return .allow }
        guard Self.isWebAddress(scheme: page.scheme, host: page.host),
              let host = Self.normalize(page.host)
        else { return .cancel }
        if contains(host) { return frame == .newWindow ? .loadInMainFrame : .allow }
        return isLink ? .openInBrowser : .cancel
    }

    private func contains(_ host: String) -> Bool {
        hosts.contains(host) || joined.contains(host) || addressHost == host
    }

    package static func isWebAddress(_ url: URL?) -> Bool {
        guard let url else { return false }
        return isWebAddress(scheme: url.scheme, host: url.host)
    }

    package static func isWebAddress(scheme: String?, host: String?) -> Bool {
        let lower = scheme?.lowercased()
        return (lower == "http" || lower == "https") && normalize(host) != nil
    }

    private static func normalize(_ host: String?) -> String? {
        guard let host else { return nil }
        let lower = host.lowercased()
        return lower.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty ? nil : lower
    }
}

/// The outcome of a navigation override: what to do, and whether it ended the address load.
package struct WebRequest: Equatable {
    package let decision: WebDecision
    package let ownEnded: Bool

    package init(decision: WebDecision, ownEnded: Bool) {
        self.decision = decision
        self.ownEnded = ownEnded
    }
}

/// The outcome of a page start: allow or cancel, whether it is the address load, and if a load ended.
package struct WebStart: Equatable {
    package let decision: WebDecision
    package let own: Bool
    package let ownEnded: Bool

    package init(decision: WebDecision, own: Bool, ownEnded: Bool) {
        self.decision = decision
        self.own = own
        self.ownEnded = ownEnded
    }
}

/// The outcome of a main-frame load error: whether it was the address load.
package struct WebError: Equatable {
    package let own: Bool

    package init(own: Bool) {
        self.own = own
    }
}

/// The outcome of a page finish: whether it ended the pending navigation and whether that was the address load.
package struct WebFinish: Equatable {
    package let ended: Bool
    package let own: Bool

    package init(ended: Bool, own: Bool) {
        self.ended = ended
        self.own = own
    }
}

/// The navigation state of one `Web`: one pending main-frame navigation and whether it is the app's
/// own address load. Trust belongs to that one navigation across its redirects, never to a period of
/// time; a redirect from someone else's navigation is judged as that navigation would be. It uses no
/// WebKit types so the view's callback sequences can be replayed without a WebView.
package final class WebNavigation<ID: Hashable> {
    private struct Pending {
        var page: WebPage
        let own: Bool
        let link: Bool
        var kind: WebNavigationKind
        var redirects: Bool = true
        var token: ID?
        var awaitingPolicy: Bool = false
    }

    private var rule: WebNavigationRule
    private var pending: Pending?

    package init(addressHost: String?, hosts: [String]) {
        rule = WebNavigationRule(addressHost: addressHost, hosts: hosts)
    }

    package var isLoadingAddress: Bool { rule.isLoadingAddress }

    package func setHosts(_ hosts: [String]) {
        rule.setHosts(hosts)
    }

    /// Drops the old navigation entirely: nothing it reached belongs to a new address.
    package func setAddress(_ host: String?) {
        pending = nil
        rule.abandon()
        rule.setAddress(host)
    }

    /// The app asked the WebView to load `page`. An address load starts one pending own navigation;
    /// a reload of another page is judged when it starts, like any navigation without an override.
    package func start(_ page: WebPage, own: Bool) {
        if own {
            rule.loadAddress(page.host)
            pending = Pending(page: page, own: true, link: false, kind: .other)
            return
        }
        if let current = pending, current.awaitingPolicy, current.page.same(page) {
            // The main-frame load replacing an inside new-window request keeps its link nature.
            return
        }
        pending = nil
        rule.abandon()
    }

    /// A main-frame navigation request, with its decision. WebKit has no redirect flag, so a redirect
    /// is recognised by the still-pending provisional navigation whose policy decision arrives before
    /// the server redirect callback; a new navigation cancels that provisional first.
    package func request(
        _ page: WebPage,
        frame: WebFrame,
        kind: WebNavigationKind
    ) -> WebRequest {
        let isLink = kind == .link
        if frame == .subframe {
            return WebRequest(
                decision: rule.decide(page, frame: .subframe, isLink: isLink),
                ownEnded: false
            )
        }
        if var current = pending {
            if current.awaitingPolicy, frame == .main, current.page.same(page) {
                current.awaitingPolicy = false
                current.kind = kind
                pending = current
                return WebRequest(decision: .allow, ownEnded: false)
            }
            if current.own, current.token == nil, !current.awaitingPolicy,
               frame == .main, kind == .other, current.page.same(page) {
                return WebRequest(decision: .allow, ownEnded: false)
            }
            if current.redirects, current.token != nil, frame == .main, kind == current.kind {
                if current.own {
                    let decision = rule.ownRedirect(scheme: page.scheme, host: page.host)
                    if decision == .allow {
                        current.page = page
                        pending = current
                        return WebRequest(decision: .allow, ownEnded: false)
                    }
                    pending = nil
                    rule.abandon()
                    return WebRequest(decision: decision, ownEnded: true)
                }
                let decision = rule.decide(page, frame: .main, isLink: current.link)
                if decision == .allow {
                    current.page = page
                    pending = current
                } else {
                    pending = nil
                }
                return WebRequest(decision: decision, ownEnded: false)
            }
        }
        // A main request that does not continue the pending navigation is someone else's navigation.
        // It supersedes the address load.
        let ownEnded = pending?.own == true && rule.isLoadingAddress
        if ownEnded { rule.abandon() }
        if frame == .newWindow {
            let decision = rule.decide(page, frame: .newWindow, isLink: isLink)
            if decision == .loadInMainFrame {
                pending = Pending(
                    page: page,
                    own: false,
                    link: isLink,
                    kind: .other,
                    awaitingPolicy: true
                )
            } else if ownEnded {
                pending = nil
            }
            return WebRequest(decision: decision, ownEnded: ownEnded)
        }
        let decision = rule.decide(page, frame: .main, isLink: isLink)
        if decision == .allow {
            pending = Pending(page: page, own: false, link: isLink, kind: kind)
        } else if ownEnded {
            pending = nil
        }
        return WebRequest(decision: decision, ownEnded: ownEnded)
    }

    /// A provisional main-frame navigation starts. A start without a matching override is a form
    /// POST, a history step or a reload (or an old page's late callback): none is a link, and none
    /// keeps another navigation's trust.
    package func started(id: ID, _ page: WebPage) -> WebStart {
        if var current = pending,
           current.token == nil, !current.awaitingPolicy,
           current.page.same(page) {
            current.token = id
            pending = current
            return WebStart(decision: .allow, own: current.own, ownEnded: false)
        }
        let ownEnded = pending?.own == true && rule.isLoadingAddress
        if ownEnded { rule.abandon() }
        let decision = rule.decide(page, frame: .main, isLink: false)
        if decision == .allow {
            pending = Pending(
                page: page,
                own: false,
                link: false,
                kind: .other,
                token: id
            )
        } else {
            pending = nil
        }
        return WebStart(decision: decision, own: false, ownEnded: ownEnded)
    }

    /// A main-frame navigation commits: no server redirect can follow it, and an own navigation's
    /// reached host joins the inside ones only here. Returns whether it was the address load.
    @discardableResult
    package func commit(id: ID, _ page: WebPage?) -> Bool {
        guard var current = pending, current.token == id else { return false }
        if let page, !current.page.same(page) { return false }
        guard current.redirects else { return false }
        if current.own { rule.settle() }
        current.redirects = false
        pending = current
        return current.own
    }

    /// A main-frame navigation finishes: ends the pending navigation; a stale finish is ignored.
    package func finished(id: ID, _ page: WebPage?) -> WebFinish {
        guard let current = pending, current.token == id else {
            return WebFinish(ended: false, own: false)
        }
        if let page, !current.page.same(page) {
            return WebFinish(ended: false, own: false)
        }
        pending = nil
        if current.own, current.redirects { rule.settle() }
        return WebFinish(ended: true, own: current.own)
    }

    /// A main-frame load error. A stale error is ignored; a pre-commit failure of the address load
    /// abandons it so no host it reached joins, while a committed one keeps what already committed.
    package func failed(id: ID) -> WebError? {
        guard let current = pending, current.token == id else { return nil }
        pending = nil
        if current.own { rule.abandon() }
        return WebError(own: current.own)
    }

    /// The WebView is gone (replacement, release): no navigation survives in it.
    package func detach() {
        pending = nil
        rule.abandon()
    }
}
