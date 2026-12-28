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

    package init(scheme: String?, host: String?, port: Int?, path: String, query: String?) {
        self.scheme = normalizedScheme(scheme)
        self.host = normalizedHost(host)
        self.port = port
        self.path = path
        self.query = query
    }

    package init(_ url: URL) {
        self.init(
            scheme: url.scheme, host: url.host, port: url.port, path: url.path, query: url.query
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
        setHosts(hosts)
    }

    /// Replaces the additional hosts, keeping the hosts the address load joined.
    package mutating func setHosts(_ hosts: [String]) {
        var next = Set<String>()
        for host in hosts {
            if let normalized = normalizedHost(host) { next.insert(normalized) }
        }
        self.hosts = next
    }

    /// Changes the app's address from its already normalised host. What the old one reached is gone.
    package mutating func setAddress(_ host: String?) {
        addressHost = host
        joined.removeAll()
    }

    /// The view went away: what its address load reached no longer belongs to anyone.
    package mutating func forgetJoined() { joined.removeAll() }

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
        url.map { WebPage($0).webHost != nil } ?? false
    }

    package static func isWebAddress(scheme: String?, host: String?) -> Bool {
        WebPage(scheme: scheme, host: host, port: nil, path: "", query: nil).webHost != nil
    }
}

/// What becomes of a navigation that WebKit asks about. The view answers each of them.
package enum WebPolicy: Equatable {
    case allow, cancel
    /// Cancelled, and with it the app's own load.
    case fail
    /// Cancelled here, and followed in the browser.
    case open
    /// Cancelled as a window, and asked again in the main frame.
    case load
}

/// What the view has to do after a reported event.
package enum WebEffect: Equatable {
    case none, fail, stop, own, page, ended, error, held, unavailable
    case load(URL)
}

/// The navigation state of one `Web`: one pending main-frame navigation and whether it is the app's
/// own address load, one held load while paused, and nothing duplicated in the view. Trust belongs to
/// that one navigation across its redirects, never to a period of time. It uses no WebKit types so
/// the view's callback sequences can be replayed without a WebView.
package final class WebNavigation<ID: Hashable> {
    private enum Trace {
        case pendingLoad
        case loaded(ID, started: Bool)
        case waitingStart
        case started(ID)
    }

    /// Whose navigation it is, which says what its redirects may do.
    private enum Source {
        /// The app's own load of its address.
        case own
        /// A link the user followed.
        case link
        /// Anything else.
        case page
    }

    /// Where a navigation goes. Only the address is kept: what is asked again is only ever read.
    private struct Load {
        let url: URL
        let page: WebPage
        /// Whether asking twice changes nothing. A form that was sent is not sent again.
        var repeats = true
    }

    private struct Pending {
        var load: Load
        let source: Source
        var trace: Trace
        var kind: WebNavigationKind = .other
        var awaitingPolicy: Bool = false
        var redirects = true
        var candidate: Load?

        var own: Bool { source == .own }

        /// What takes its place if it is cut short: once it has committed it is a page like any other.
        var again: Held? {
            guard redirects else { return Held(load: Load(url: load.url, page: load.page), source: .page) }
            return load.repeats ? Held(load: load, source: source) : nil
        }
    }

    private struct Held {
        let load: Load
        let source: Source
    }

    private var rule: WebNavigationRule
    private var pending: Pending?
    private var held: Held?
    private var shown: Load?
    private var address: Load?
    private var paused = false

    package init(addressHost: String?, hosts: [String]) {
        rule = WebNavigationRule(addressHost: addressHost, hosts: hosts)
    }

    package var isLoadingAddress: Bool {
        pending.map { $0.own && $0.redirects } ?? false
    }

    /// A redirect destination asked at policy but not yet confirmed by its server redirect callback.
    package var hasUnconfirmedRedirect: Bool {
        pending?.candidate != nil
    }

    package func setHosts(_ hosts: [String]) {
        rule.setHosts(hosts)
    }

    /// Drops the old navigation: nothing it reached belongs to a new address. `page` is already parsed.
    package func setAddress(_ url: URL?, page: WebPage?) {
        pending = nil
        held = nil
        shown = nil
        address = nil
        if let url, let page, page.webHost != nil {
            address = Load(url: url, page: page)
        }
        rule.setAddress(page?.webHost)
    }

    /// The app loads `url`, whose page is `page`; while paused the load is held back.
    package func start(_ url: URL, page: WebPage, own: Bool) -> WebEffect {
        issue(Held(load: Load(url: url, page: page), source: own ? .own : .page))
    }

    /// The one way a load leaves this machine.
    private func issue(_ next: Held) -> WebEffect {
        pending = nil
        guard !paused else {
            held = next
            return .held
        }
        held = nil
        pending = Pending(load: next.load, source: next.source, trace: .pendingLoad, awaitingPolicy: true)
        return .load(next.load.url)
    }

    /// Binds the identity `load` returned. Only that identity may be the app's own load.
    package func loaded(id: ID?) -> WebEffect {
        guard let current = pending, case .pendingLoad = current.trace else { return .none }
        guard let id else {
            pending = nil
            return current.own ? .fail : .none
        }
        pending?.trace = .loaded(id, started: false)
        return .none
    }

    /// A server redirect of the pending navigation arrived: confirm its candidate destination.
    @discardableResult
    package func redirected(id: ID) -> Bool {
        guard var current = pending,
              current.redirects,
              startedIdentity(of: current) == id,
              let candidate = current.candidate
        else { return false }
        current.load = candidate
        current.candidate = nil
        pending = current
        return true
    }

    /// A main-frame navigation request, with its effect. WebKit has no redirect flag, so a redirect
    /// is recognised by the still-pending provisional navigation whose policy decision arrives before
    /// the server redirect callback; a new navigation cancels that provisional first.
    ///
    /// `repeats` says that asking twice changes nothing: a `GET`.
    package func request(_ url: URL?, frame: WebFrame, kind: WebNavigationKind, repeats: Bool) -> WebPolicy {
        if frame == .subframe { return .allow }
        guard !paused, let url else { return .cancel }
        let load = Load(url: url, page: WebPage(url), repeats: repeats)
        let source: Source = kind == .link ? .link : .page
        if frame == .newWindow {
            let policy = judge(load, frame: frame, source)
            if policy == .load {
                pending = Pending(load: load, source: source, trace: .pendingLoad, awaitingPolicy: true)
            }
            return policy
        }
        if var current = pending {
            if current.awaitingPolicy, kind == .other, current.load.page.same(load.page),
               case .loaded = current.trace {
                let policy = current.own ? .allow : judge(load, frame: frame, current.source)
                current.awaitingPolicy = false
                pending = policy == .allow ? current : nil
                return policy
            }
            if current.redirects, current.candidate == nil,
               startedIdentity(of: current) != nil, kind == current.kind {
                let policy: WebPolicy = if current.own {
                    load.page.webHost == nil ? .fail : .allow
                } else {
                    judge(load, frame: frame, current.source)
                }
                current.candidate = load
                pending = policy == .allow ? current : nil
                return policy
            }
        }
        // A main request that does not continue the pending navigation is someone else's navigation.
        let ownEnded = isLoadingAddress
        let policy = judge(load, frame: frame, source)
        if policy == .allow {
            pending = Pending(load: load, source: source, trace: .waitingStart, kind: kind)
        } else if !keepsCommittedOwn() {
            pending = nil
        }
        return policy == .cancel && ownEnded ? .fail : policy
    }

    private func judge(_ load: Load, frame: WebFrame, _ source: Source) -> WebPolicy {
        switch rule.decide(load.page, frame: frame, isLink: source == .link) {
        case .allow: .allow
        case .cancel: .cancel
        case .openInBrowser: .open
        case .loadInMainFrame: .load
        }
    }

    /// A provisional main-frame navigation starts. A start without a matching override is a form
    /// POST, a history step or a reload (or an old page's late callback): none is a link, and none
    /// keeps another navigation's trust. Another identity on the same page is ignored only before
    /// the own load starts; after that it is someone else's navigation.
    package func started(id: ID, _ url: URL) -> WebEffect {
        if paused { return .none }
        let page = WebPage(url)
        if var current = pending {
            switch current.trace {
            case .pendingLoad:
                if current.load.page.same(page) { return .none }
            case .loaded(let loadedID, let started):
                if id == loadedID {
                    if !started {
                        current.trace = .loaded(loadedID, started: true)
                        pending = current
                    }
                    return .none
                }
                if !started, current.load.page.same(page) { return .none }
            case .waitingStart:
                if current.load.page.same(page) {
                    current.trace = .started(id)
                    pending = current
                    return .none
                }
            case .started(let existingID):
                if existingID == id, current.load.page.same(page) { return .none }
            }
        }
        let decision = rule.decide(page, frame: .main, isLink: false)
        if decision == .allow {
            // Nobody said how it was asked, so it is not asked again.
            pending = Pending(load: Load(url: url, page: page, repeats: false), source: .page, trace: .started(id))
        } else if !keepsCommittedOwn() {
            pending = nil
        }
        return decision == .allow ? .none : .stop
    }

    /// A main-frame navigation commits: no server redirect can follow it, and an own navigation's
    /// confirmed host joins the inside ones only here. An unreadable or mismatched destination
    /// abandons the navigation without joining or reporting.
    @discardableResult
    package func commit(id: ID, _ page: WebPage?) -> WebEffect {
        guard var current = pending, activeIdentity(of: current) == id else { return .none }
        current.redirects = false
        let matched = page.map { current.candidate == nil && current.load.page.same($0) } ?? false
        guard matched else {
            pending = nil
            return .none
        }
        if current.own { rule.join(current.load.page) }
        pending = current
        shown = Load(url: current.load.url, page: current.load.page)
        return current.own ? .own : .none
    }

    /// A main-frame navigation finishes: always ends the pending navigation for its identity. Only
    /// a readable destination that matches the confirmed page joins, reports, or ends an own load.
    package func finished(id: ID, _ page: WebPage?) -> WebEffect {
        guard let current = pending, activeIdentity(of: current) == id else { return .none }
        pending = nil
        let matched = page.map { current.candidate == nil && current.load.page.same($0) } ?? false
        guard matched else { return .ended }
        if current.own, current.redirects { rule.join(current.load.page) }
        shown = Load(url: current.load.url, page: current.load.page)
        return current.own ? .own : .page
    }

    /// A main-frame load error. A stale error is ignored; a pre-commit failure of the address load
    /// leaves nothing joined, while a committed one keeps what already committed.
    package func failed(id: ID) -> WebEffect {
        guard let current = pending, activeIdentity(of: current) == id else { return .none }
        pending = nil
        return .error
    }

    /// Holds the navigation in flight while off screen and tells the view to stop loading. A form in
    /// flight is let go: the page it was sent from is still there.
    package func pause() -> WebEffect {
        guard !paused else { return .none }
        paused = true
        guard let current = pending else { return .none }
        held = current.again
        pending = nil
        return .stop
    }

    /// Comes back on screen and returns the held load to issue, if any.
    package func resume() -> WebEffect {
        guard paused else { return .none }
        paused = false
        return held.map(issue) ?? .none
    }

    /// The web process ended: what was in flight is loaded again, or what was held, or the page that
    /// was shown, or the address.
    package func terminated() -> WebEffect {
        let page = (shown ?? address).map { Held(load: $0, source: .page) }
        return (pending?.again ?? held ?? page).map(issue) ?? .unavailable
    }

    /// The WebView is gone (replacement, release): no navigation survives in it.
    package func detach() {
        pending = nil
        held = nil
        shown = nil
        rule.forgetJoined()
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
