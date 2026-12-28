import Foundation

private func normalizedScheme(_ scheme: String?) -> String? {
    guard let scheme else { return nil }
    let normalized = scheme.trimmingCharacters(in: .whitespacesAndNewlines).lowercased()
    return normalized.isEmpty ? nil : normalized
}

private func normalizedHost(_ host: String?) -> String? {
    guard let host else { return nil }
    let normalized = host.trimmingCharacters(in: .whitespacesAndNewlines).lowercased()
    return normalized.isEmpty ? nil : normalized
}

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

/// The parts of an address a navigation is matched on, normalised once when parsed. It compares the
/// same page across callbacks that spell the URL slightly differently (a missing trailing slash, a
/// host's case) without parsing or lowering anything again.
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
        self.scheme = normalizedScheme(scheme)
        self.host = normalizedHost(host)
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

    /// The validated, normalised host a web decision compares and joins on.
    package var webHost: String? {
        guard scheme == "http" || scheme == "https" else { return nil }
        return host
    }

    package func same(_ other: WebPage) -> Bool {
        scheme == other.scheme
            && host == other.host
            && port == other.port
            && (path.isEmpty ? "/" : path) == (other.path.isEmpty ? "/" : other.path)
            && query == other.query
    }

}

/// The host rule of a `Web`: the host of its address and its additional hosts stay inside; an
/// outside http(s) link the user followed opens in the browser; everything else is cancelled.
///
/// It holds plain strings already parsed by the system, so it parses nothing and is tested without
/// a WebView. `WebNavigation` owns which navigation is in flight and calls this rule's ordinary
/// decision.
package struct WebNavigationRule: Equatable {
    private var hosts: Set<String>
    private var addressHost: String?
    private var joined: Set<String> = []

    package init(addressHost: String?, hosts: [String]) {
        self.addressHost = normalizedHost(addressHost)
        self.hosts = []
        for host in hosts {
            if let normalized = normalizedHost(host) { self.hosts.insert(normalized) }
        }
    }

    /// Replaces the additional hosts, keeping the hosts the address load joined.
    package mutating func setHosts(_ hosts: [String]) {
        var next = Set<String>()
        for host in hosts {
            if let normalized = normalizedHost(host) { next.insert(normalized) }
        }
        self.hosts = next
    }

    /// Changes the app's address. What the old one reached no longer belongs to the new one.
    package mutating func setAddress(_ host: String?) {
        addressHost = normalizedHost(host)
        joined.removeAll()
    }

    /// Joins the validated host of the confirmed page an own navigation reached.
    package mutating func join(_ page: WebPage) {
        guard let host = page.webHost else { return }
        joined.insert(host)
    }

    package func decide(_ page: WebPage, frame: WebFrame, isLink: Bool) -> WebDecision {
        if frame == .subframe { return .allow }
        guard let host = page.webHost else { return .cancel }
        if contains(host) { return frame == .newWindow ? .loadInMainFrame : .allow }
        return isLink ? .openInBrowser : .cancel
    }

    private func contains(_ host: String) -> Bool {
        hosts.contains(host) || joined.contains(host) || addressHost == host
    }

    package static func isWebAddress(_ url: URL?) -> Bool {
        guard let url else { return false }
        return WebPage(url).webHost != nil
    }

    package static func isWebAddress(scheme: String?, host: String?) -> Bool {
        WebPage(
            scheme: scheme,
            host: host,
            port: nil,
            path: "",
            query: nil
        ).webHost != nil
    }
}

/// The outcome of a navigation override: what to do, whether it ended the address load, and whether
/// it changes the main-frame request the view is carrying.
package struct WebRequest: Equatable {
    package let decision: WebDecision
    package let ownEnded: Bool
    package let affectsMain: Bool

    package init(decision: WebDecision, ownEnded: Bool, affectsMain: Bool = true) {
        self.decision = decision
        self.ownEnded = ownEnded
        self.affectsMain = affectsMain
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

/// The outcome of a page finish: whether it ended the pending navigation, whether that was the
/// address load, and whether the destination was readable and matched the confirmed page.
package struct WebFinish: Equatable {
    package let ended: Bool
    package let own: Bool
    package let matched: Bool

    package init(ended: Bool, own: Bool, matched: Bool = true) {
        self.ended = ended
        self.own = own
        self.matched = matched
    }
}

/// The outcome of a commit: whether the verified destination was the address load, and whether an
/// unverifiable destination abandoned the navigation.
package struct WebCommit: Equatable {
    package let own: Bool
    package let abandoned: Bool

    package init(own: Bool, abandoned: Bool) {
        self.own = own
        self.abandoned = abandoned
    }
}

/// The outcome of binding the identity `load` returned: whether an own load ended without one.
package struct WebLoad: Equatable {
    package let ownEnded: Bool

    package init(ownEnded: Bool) {
        self.ownEnded = ownEnded
    }
}

/// The navigation state of one `Web`: one pending main-frame navigation and whether it is the app's
/// own address load. Trust belongs to that one navigation across its redirects, never to a period of
/// time; a redirect from someone else's navigation is judged as that navigation would be. It uses no
/// WebKit types so the view's callback sequences can be replayed without a WebView.
package final class WebNavigation<ID: Hashable> {
    private enum Trace {
        /// An app-issued load before the identity `load` returned.
        case pendingLoad
        /// An app-issued load with the identity `load` returned; a provisional start may be still to come.
        case loaded(ID, started: Bool)
        /// An allowed navigation waiting for its identity at provisional start.
        case waitingStart
        /// A navigation identified by its provisional start.
        case started(ID)
    }

    private struct Pending {
        var page: WebPage
        var candidate: WebPage?
        let own: Bool
        let link: Bool
        var kind: WebNavigationKind
        var redirects: Bool = true
        var trace: Trace
        var awaitingPolicy: Bool
    }

    private var rule: WebNavigationRule
    private var pending: Pending?
    private var paused = false

    package init(addressHost: String?, hosts: [String]) {
        rule = WebNavigationRule(addressHost: addressHost, hosts: hosts)
    }

    package var isLoadingAddress: Bool {
        guard let pending else { return false }
        return pending.own && pending.redirects
    }

    /// A redirect destination asked at policy but not yet confirmed by its server redirect callback.
    package var hasUnconfirmedRedirect: Bool {
        pending?.candidate != nil
    }

    package func setPaused(_ paused: Bool) {
        self.paused = paused
    }

    package func setHosts(_ hosts: [String]) {
        rule.setHosts(hosts)
    }

    /// Drops the old navigation entirely: nothing it reached belongs to a new address.
    package func setAddress(_ host: String?) {
        pending = nil
        rule.setAddress(host)
    }

    /// The app asked the WebView to load `page`. An address load waits for the identity `load`
    /// returns; a new-window link reissued in the main frame keeps its link for that one load.
    package func start(_ page: WebPage, own: Bool) {
        if paused { return }
        if !own, let current = pending, !current.own, current.awaitingPolicy,
           current.page.same(page), case .pendingLoad = current.trace {
            return
        }
        pending = nil
        guard own else { return }
        pending = Pending(
            page: page,
            own: true,
            link: false,
            kind: .other,
            trace: .pendingLoad,
            awaitingPolicy: true
        )
    }

    /// Binds the identity `load` returned. Only that identity may be the app's own load.
    package func loaded(id: ID?) -> WebLoad {
        guard let current = pending, case .pendingLoad = current.trace else {
            return WebLoad(ownEnded: false)
        }
        guard let id else {
            pending = nil
            return WebLoad(ownEnded: current.own)
        }
        var next = current
        next.trace = .loaded(id, started: false)
        pending = next
        return WebLoad(ownEnded: false)
    }

    /// A server redirect of the pending navigation arrived: confirm its candidate destination.
    @discardableResult
    package func redirected(id: ID) -> Bool {
        guard var current = pending,
              current.redirects,
              startedIdentity(of: current) == id,
              let candidate = current.candidate
        else { return false }
        current.page = candidate
        current.candidate = nil
        pending = current
        return true
    }

    /// A main-frame navigation request, with its decision. WebKit has no redirect flag, so a redirect
    /// is recognised by the still-pending provisional navigation whose policy decision arrives before
    /// the server redirect callback; a new navigation cancels that provisional first.
    package func request(
        _ url: URL?,
        frame: WebFrame,
        kind: WebNavigationKind
    ) -> WebRequest {
        if frame == .subframe {
            return WebRequest(decision: .allow, ownEnded: false, affectsMain: false)
        }
        if paused {
            return WebRequest(decision: .cancel, ownEnded: false, affectsMain: false)
        }
        guard let url else {
            return WebRequest(decision: .cancel, ownEnded: false)
        }
        let page = WebPage(url)
        let isLink = kind == .link
        if frame == .newWindow {
            let decision = rule.decide(page, frame: .newWindow, isLink: isLink)
            if decision == .loadInMainFrame {
                let ownEnded = pending.map { $0.own && $0.redirects } ?? false
                pending = Pending(
                    page: page,
                    own: false,
                    link: isLink,
                    kind: .other,
                    trace: .pendingLoad,
                    awaitingPolicy: true
                )
                return WebRequest(
                    decision: decision,
                    ownEnded: ownEnded,
                    affectsMain: false
                )
            }
            return WebRequest(decision: decision, ownEnded: false, affectsMain: false)
        }
        if var current = pending {
            if current.awaitingPolicy, kind == .other, current.page.same(page),
               case .loaded = current.trace {
                if current.own {
                    current.awaitingPolicy = false
                    current.kind = kind
                    pending = current
                    return WebRequest(decision: .allow, ownEnded: false)
                }
                let decision = rule.decide(page, frame: .main, isLink: current.link)
                if decision == .allow {
                    current.awaitingPolicy = false
                    current.kind = kind
                    pending = current
                    return WebRequest(decision: .allow, ownEnded: false)
                }
                pending = nil
                return WebRequest(decision: decision, ownEnded: false)
            }
            if current.redirects, current.candidate == nil,
               startedIdentity(of: current) != nil, kind == current.kind {
                if current.own {
                    guard page.webHost != nil else {
                        pending = nil
                        return WebRequest(decision: .cancel, ownEnded: true)
                    }
                    current.candidate = page
                    pending = current
                    return WebRequest(decision: .allow, ownEnded: false)
                }
                let decision = rule.decide(page, frame: .main, isLink: current.link)
                if decision == .allow {
                    current.candidate = page
                    pending = current
                } else {
                    pending = nil
                }
                return WebRequest(decision: decision, ownEnded: false)
            }
        }
        // A main request that does not continue the pending navigation is someone else's navigation.
        let ownEnded = pending.map { $0.own && $0.redirects } ?? false
        let decision = rule.decide(page, frame: .main, isLink: isLink)
        if decision == .allow {
            pending = Pending(
                page: page,
                own: false,
                link: isLink,
                kind: kind,
                trace: .waitingStart,
                awaitingPolicy: false
            )
        } else if !keepsCommittedOwn() {
            pending = nil
        }
        return WebRequest(decision: decision, ownEnded: ownEnded)
    }

    /// A provisional main-frame navigation starts. A start without a matching override is a form
    /// POST, a history step or a reload (or an old page's late callback): none is a link, and none
    /// keeps another navigation's trust.
    package func started(id: ID, _ page: WebPage) -> WebStart {
        if paused {
            return WebStart(decision: .allow, own: false, ownEnded: false)
        }
        if var current = pending {
            switch current.trace {
            case .pendingLoad:
                return WebStart(decision: .allow, own: false, ownEnded: false)
            case .loaded(let loadedID, let started):
                if id == loadedID {
                    if !started {
                        current.trace = .loaded(loadedID, started: true)
                        pending = current
                    }
                    return WebStart(decision: .allow, own: current.own, ownEnded: false)
                }
                if current.page.same(page) {
                    return WebStart(decision: .allow, own: false, ownEnded: false)
                }
            case .waitingStart:
                if current.page.same(page) {
                    current.trace = .started(id)
                    pending = current
                    return WebStart(decision: .allow, own: false, ownEnded: false)
                }
            case .started(let existingID):
                if existingID == id, current.page.same(page) {
                    return WebStart(decision: .allow, own: false, ownEnded: false)
                }
            }
            let ownEnded = current.own && current.redirects
            let decision = rule.decide(page, frame: .main, isLink: false)
            if decision == .allow {
                pending = Pending(
                    page: page,
                    own: false,
                    link: false,
                    kind: .other,
                    trace: .started(id),
                    awaitingPolicy: false
                )
            } else if !keepsCommittedOwn() {
                pending = nil
            }
            return WebStart(decision: decision, own: false, ownEnded: ownEnded)
        }
        let decision = rule.decide(page, frame: .main, isLink: false)
        if decision == .allow {
            pending = Pending(
                page: page,
                own: false,
                link: false,
                kind: .other,
                trace: .started(id),
                awaitingPolicy: false
            )
        }
        return WebStart(decision: decision, own: false, ownEnded: false)
    }

    /// A main-frame navigation commits: no server redirect can follow it, and an own navigation's
    /// confirmed host joins the inside ones only here. An unreadable or mismatched destination
    /// abandons the navigation without joining or reporting.
    @discardableResult
    package func commit(id: ID, _ page: WebPage?) -> WebCommit {
        guard var current = pending, activeIdentity(of: current) == id else {
            return WebCommit(own: false, abandoned: false)
        }
        current.redirects = false
        let matched = page.map { current.candidate == nil && current.page.same($0) } ?? false
        guard matched else {
            pending = nil
            return WebCommit(own: false, abandoned: true)
        }
        if current.own { rule.join(current.page) }
        pending = current
        return WebCommit(own: current.own, abandoned: false)
    }

    /// A main-frame navigation finishes: always ends the pending navigation for its identity. Only
    /// a readable destination that matches the confirmed page joins, reports, or ends an own load.
    package func finished(id: ID, _ page: WebPage?) -> WebFinish {
        guard let current = pending, activeIdentity(of: current) == id else {
            return WebFinish(ended: false, own: false, matched: false)
        }
        pending = nil
        let matched = page.map { current.candidate == nil && current.page.same($0) } ?? false
        guard matched else {
            return WebFinish(ended: true, own: current.own, matched: false)
        }
        if current.own, current.redirects { rule.join(current.page) }
        return WebFinish(ended: true, own: current.own, matched: true)
    }

    /// A main-frame load error. A stale error is ignored; a pre-commit failure of the address load
    /// leaves nothing joined, while a committed one keeps what already committed.
    package func failed(id: ID) -> WebError? {
        guard let current = pending, activeIdentity(of: current) == id else { return nil }
        pending = nil
        return WebError(own: current.own)
    }

    /// The WebView is gone (replacement, release): no navigation survives in it.
    package func detach() {
        pending = nil
    }

    /// A committed own navigation stays pending until its finish so a cancelled foreign action does not
    /// erase it. Every other pending navigation is replaced or abandoned by a new cancelled one.
    private func keepsCommittedOwn() -> Bool {
        guard let pending else { return false }
        return pending.own && !pending.redirects
    }

    private func activeIdentity(of pending: Pending) -> ID? {
        switch pending.trace {
        case .loaded(let id, _): return id
        case .started(let id): return id
        case .pendingLoad, .waitingStart: return nil
        }
    }

    private func startedIdentity(of pending: Pending) -> ID? {
        switch pending.trace {
        case .loaded(let id, let started): return started ? id : nil
        case .started(let id): return id
        case .pendingLoad, .waitingStart: return nil
        }
    }
}
