import XCTest
import FerruxWeb

final class WebTrustTests: XCTestCase {
    private func page(_ url: String) -> WebPage {
        WebPage(URL(string: url)!)
    }

    private func url(_ string: String) -> URL {
        URL(string: string)!
    }

    private func beginOwn(_ nav: WebNavigation<Int>, _ address: String, id: Int = 1) -> WebStart {
        nav.start(page(address), own: true)
        _ = nav.loaded(id: id)
        _ = nav.request(url(address), frame: .main, kind: .other)
        return nav.started(id: id, page(address))
    }

    private func follow(
        _ nav: WebNavigation<Int>,
        _ address: String,
        kind: WebNavigationKind = .link
    ) -> WebDecision {
        nav.request(url(address), frame: .main, kind: kind).decision
    }

    private func shown(_ nav: WebNavigation<Int>, _ address: String, id: Int = 1) {
        XCTAssertEqual(
            beginOwn(nav, address, id: id),
            WebStart(decision: .allow, own: true, ownEnded: false)
        )
        XCTAssertEqual(
            nav.commit(id: id, page(address)),
            WebCommit(own: true, abandoned: false)
        )
        XCTAssertEqual(
            nav.finished(id: id, page(address)),
            WebFinish(ended: true, own: true, matched: true)
        )
    }

    // MARK: Finding 1

    func testTheLoadReturnedNavigationIsTheOnlyOwnIdentity() {
        let nav = WebNavigation<Int>(addressHost: "example.com", hosts: [])
        nav.start(page("https://example.com/"), own: true)
        XCTAssertEqual(nav.loaded(id: 2), WebLoad(ownEnded: false))
        // A late start of another navigation on the same URL does not take ownership of #2.
        XCTAssertEqual(
            nav.started(id: 1, page("https://example.com/")),
            WebStart(decision: .allow, own: false, ownEnded: false)
        )
        XCTAssertTrue(nav.isLoadingAddress)
        // A policy for an outside page is not an own redirect before #2 has started.
        XCTAssertEqual(
            nav.request(url("https://outside.example/"), frame: .main, kind: .other),
            WebRequest(decision: .cancel, ownEnded: true)
        )
        XCTAssertFalse(nav.isLoadingAddress)
        XCTAssertEqual(
            nav.commit(id: 1, page("https://outside.example/")),
            WebCommit(own: false, abandoned: false)
        )
        XCTAssertEqual(follow(nav, "https://outside.example/"), .openInBrowser)
    }

    func testTheLoadReturnedIdentityOwnsItsOwnSameURLNavigation() {
        let nav = WebNavigation<Int>(addressHost: "example.com", hosts: [])
        nav.start(page("https://example.com/"), own: true)
        _ = nav.loaded(id: 2)
        XCTAssertEqual(
            nav.started(id: 1, page("https://example.com/")),
            WebStart(decision: .allow, own: false, ownEnded: false)
        )
        _ = nav.request(url("https://example.com/"), frame: .main, kind: .other)
        XCTAssertEqual(
            nav.started(id: 2, page("https://example.com/")),
            WebStart(decision: .allow, own: true, ownEnded: false)
        )
        XCTAssertEqual(
            nav.commit(id: 1, page("https://example.com/")),
            WebCommit(own: false, abandoned: false)
        )
        XCTAssertTrue(nav.isLoadingAddress)
        XCTAssertEqual(
            nav.commit(id: 2, page("https://example.com/")),
            WebCommit(own: true, abandoned: false)
        )
        XCTAssertFalse(nav.isLoadingAddress)
    }

    func testLoadReturningNilEndsTheOwnNavigation() {
        let nav = WebNavigation<Int>(addressHost: "example.com", hosts: [])
        nav.start(page("https://example.com/"), own: true)
        XCTAssertEqual(nav.loaded(id: nil), WebLoad(ownEnded: true))
        XCTAssertFalse(nav.isLoadingAddress)
        XCTAssertEqual(
            nav.request(url("https://example.com/"), frame: .main, kind: .other),
            WebRequest(decision: .allow, ownEnded: false)
        )
        XCTAssertEqual(
            nav.started(id: 2, page("https://example.com/")),
            WebStart(decision: .allow, own: false, ownEnded: false)
        )
        XCTAssertEqual(
            nav.commit(id: 2, page("https://example.com/")),
            WebCommit(own: false, abandoned: false)
        )
    }

    func testUnconfirmedRedirectCandidatesGrantNothing() {
        let unconfirmed = WebNavigation<Int>(addressHost: "example.com", hosts: [])
        _ = beginOwn(unconfirmed, "https://example.com/", id: 1)
        XCTAssertEqual(
            unconfirmed.request(url("https://hop.example/"), frame: .main, kind: .other),
            WebRequest(decision: .allow, ownEnded: false)
        )
        XCTAssertTrue(unconfirmed.hasUnconfirmedRedirect)
        // A redirect of another identity is not confirmation.
        XCTAssertFalse(unconfirmed.redirected(id: 2))
        XCTAssertTrue(unconfirmed.hasUnconfirmedRedirect)
        XCTAssertEqual(
            unconfirmed.commit(id: 1, page("https://hop.example/")),
            WebCommit(own: false, abandoned: true)
        )
        XCTAssertFalse(unconfirmed.hasUnconfirmedRedirect)
        XCTAssertFalse(unconfirmed.isLoadingAddress)
        XCTAssertEqual(follow(unconfirmed, "https://hop.example/"), .openInBrowser)

        let finishedUnconfirmed = WebNavigation<Int>(addressHost: "example.com", hosts: [])
        _ = beginOwn(finishedUnconfirmed, "https://example.com/", id: 1)
        _ = finishedUnconfirmed.request(
            url("https://hop.example/"),
            frame: .main,
            kind: .other
        )
        XCTAssertEqual(
            finishedUnconfirmed.finished(id: 1, page("https://hop.example/")),
            WebFinish(ended: true, own: true, matched: false)
        )
        XCTAssertFalse(finishedUnconfirmed.hasUnconfirmedRedirect)
        XCTAssertEqual(follow(finishedUnconfirmed, "https://hop.example/"), .openInBrowser)

        let confirmed = WebNavigation<Int>(addressHost: "example.com", hosts: [])
        _ = beginOwn(confirmed, "https://example.com/", id: 1)
        _ = confirmed.request(url("https://hop.example/"), frame: .main, kind: .other)
        XCTAssertTrue(confirmed.hasUnconfirmedRedirect)
        XCTAssertTrue(confirmed.redirected(id: 1))
        XCTAssertFalse(confirmed.hasUnconfirmedRedirect)
        XCTAssertEqual(
            confirmed.commit(id: 1, page("https://hop.example/")),
            WebCommit(own: true, abandoned: false)
        )
        XCTAssertEqual(follow(confirmed, "https://hop.example/"), .allow)
    }

    // MARK: Finding 2

    func testFinishEndsTheNavigationWhateverTheURLSays() {
        let mismatch = WebNavigation<Int>(addressHost: "example.com", hosts: [])
        _ = beginOwn(mismatch, "https://example.com/", id: 1)
        XCTAssertEqual(
            mismatch.finished(id: 1, page("https://old.example/")),
            WebFinish(ended: true, own: true, matched: false)
        )
        XCTAssertFalse(mismatch.isLoadingAddress)
        XCTAssertEqual(
            mismatch.request(url("https://outside.example/"), frame: .main, kind: .other),
            WebRequest(decision: .cancel, ownEnded: false)
        )

        let unreadable = WebNavigation<Int>(addressHost: "example.com", hosts: [])
        _ = beginOwn(unreadable, "https://example.com/", id: 1)
        _ = unreadable.request(url("https://hop.example/"), frame: .main, kind: .other)
        unreadable.redirected(id: 1)
        XCTAssertEqual(
            unreadable.finished(id: 1, nil),
            WebFinish(ended: true, own: true, matched: false)
        )
        XCTAssertFalse(unreadable.isLoadingAddress)
        XCTAssertEqual(follow(unreadable, "https://hop.example/"), .openInBrowser)
    }

    func testNilCommitDoesNotJoinACandidate() {
        let nav = WebNavigation<Int>(addressHost: "example.com", hosts: [])
        _ = beginOwn(nav, "https://example.com/", id: 1)
        _ = nav.request(url("https://hop.example/"), frame: .main, kind: .other)
        nav.redirected(id: 1)
        XCTAssertEqual(
            nav.commit(id: 1, nil),
            WebCommit(own: false, abandoned: true)
        )
        XCTAssertFalse(nav.isLoadingAddress)
        XCTAssertEqual(follow(nav, "https://hop.example/"), .openInBrowser)
    }

    // MARK: Finding 3

    func testExternalNewWindowLeavesTheProvisionalMainLoad() {
        for kind in [WebNavigationKind.link, .other] {
            let nav = WebNavigation<Int>(addressHost: "example.com", hosts: [])
            _ = beginOwn(nav, "https://example.com/", id: 1)
            _ = nav.request(url("https://hop.example/"), frame: .main, kind: .other)
            nav.redirected(id: 1)
            let window = nav.request(
                url("https://outside.example/"),
                frame: .newWindow,
                kind: kind
            )
            XCTAssertEqual(
                window,
                WebRequest(
                    decision: kind == .link ? .openInBrowser : .cancel,
                    ownEnded: false,
                    affectsMain: false
                )
            )
            XCTAssertTrue(nav.isLoadingAddress)
            XCTAssertEqual(
                nav.commit(id: 1, page("https://hop.example/")),
                WebCommit(own: true, abandoned: false)
            )
            XCTAssertEqual(follow(nav, "https://hop.example/"), .allow)
        }
    }

    // MARK: Finding 4

    func testAReissuedWindowIsRejudgedWithCurrentHosts() {
        let nav = WebNavigation<Int>(addressHost: "example.com", hosts: ["docs.example.com"])
        shown(nav, "https://example.com/", id: 1)
        XCTAssertEqual(
            nav.request(url("https://docs.example.com/next"), frame: .newWindow, kind: .link),
            WebRequest(decision: .loadInMainFrame, ownEnded: false, affectsMain: false)
        )
        nav.start(page("https://docs.example.com/next"), own: false)
        _ = nav.loaded(id: 2)
        nav.setHosts([])
        XCTAssertEqual(
            nav.request(url("https://docs.example.com/next"), frame: .main, kind: .other),
            WebRequest(decision: .openInBrowser, ownEnded: false)
        )
        XCTAssertEqual(
            nav.finished(id: 2, page("https://docs.example.com/next")),
            WebFinish(ended: false, own: false, matched: false)
        )
    }

    func testAReissuedWindowKeepsItsLinkOnlyForThatLoad() {
        let link = WebNavigation<Int>(addressHost: "example.com", hosts: ["docs.example.com"])
        shown(link, "https://example.com/", id: 1)
        _ = link.request(url("https://docs.example.com/next"), frame: .newWindow, kind: .link)
        link.start(page("https://docs.example.com/next"), own: false)
        _ = link.loaded(id: 2)
        XCTAssertEqual(
            link.request(url("https://docs.example.com/next"), frame: .main, kind: .other),
            WebRequest(decision: .allow, ownEnded: false)
        )
        _ = link.started(id: 2, page("https://docs.example.com/next"))
        XCTAssertEqual(
            link.request(url("https://outside.example/"), frame: .main, kind: .other),
            WebRequest(decision: .openInBrowser, ownEnded: false)
        )

        let form = WebNavigation<Int>(addressHost: "example.com", hosts: ["docs.example.com"])
        shown(form, "https://example.com/", id: 1)
        _ = form.request(url("https://docs.example.com/next"), frame: .newWindow, kind: .link)
        form.start(page("https://docs.example.com/next"), own: false)
        _ = form.loaded(id: 2)
        XCTAssertEqual(
            form.request(url("https://docs.example.com/next"), frame: .main, kind: .form),
            WebRequest(decision: .allow, ownEnded: false)
        )
        _ = form.started(id: 2, page("https://docs.example.com/next"))
        XCTAssertEqual(
            form.request(url("https://outside.example/"), frame: .main, kind: .form),
            WebRequest(decision: .cancel, ownEnded: false)
        )

        let unissued = WebNavigation<Int>(addressHost: "example.com", hosts: ["docs.example.com"])
        shown(unissued, "https://example.com/", id: 1)
        _ = unissued.request(url("https://docs.example.com/next"), frame: .newWindow, kind: .link)
        unissued.start(page("https://docs.example.com/next"), own: false)
        XCTAssertEqual(unissued.loaded(id: nil), WebLoad(ownEnded: false))
        _ = unissued.request(
            url("https://docs.example.com/next"),
            frame: .main,
            kind: .other
        )
        _ = unissued.started(id: 2, page("https://docs.example.com/next"))
        XCTAssertEqual(
            unissued.request(url("https://outside.example/"), frame: .main, kind: .other),
            WebRequest(decision: .cancel, ownEnded: false)
        )
    }

    // MARK: Finding 5

    func testPausedViewRefusesNewNavigationsAndKeepsTheAddressWaiting() {
        let nav = WebNavigation<Int>(addressHost: "example.com", hosts: ["docs.example.com"])
        shown(nav, "https://example.com/", id: 1)
        nav.setPaused(true)
        XCTAssertEqual(
            nav.request(url("https://docs.example.com/next"), frame: .newWindow, kind: .link),
            WebRequest(decision: .cancel, ownEnded: false, affectsMain: false)
        )
        XCTAssertEqual(
            nav.request(url("https://example.com/next"), frame: .main, kind: .link),
            WebRequest(decision: .cancel, ownEnded: false, affectsMain: false)
        )
        XCTAssertEqual(
            nav.request(url("https://ads.example/"), frame: .subframe, kind: .link),
            WebRequest(decision: .allow, ownEnded: false, affectsMain: false)
        )
        XCTAssertEqual(
            nav.started(id: 9, page("https://example.com/next")),
            WebStart(decision: .allow, own: false, ownEnded: false)
        )
        XCTAssertEqual(
            nav.finished(id: 9, page("https://example.com/next")),
            WebFinish(ended: false, own: false, matched: false)
        )
        nav.setAddress("new.example")
        nav.start(page("https://new.example/"), own: true)
        XCTAssertFalse(nav.isLoadingAddress)
        nav.setPaused(false)
        XCTAssertEqual(
            beginOwn(nav, "https://new.example/", id: 2),
            WebStart(decision: .allow, own: true, ownEnded: false)
        )
        XCTAssertEqual(
            nav.commit(id: 2, page("https://new.example/")),
            WebCommit(own: true, abandoned: false)
        )
        XCTAssertEqual(
            nav.finished(id: 2, page("https://new.example/")),
            WebFinish(ended: true, own: true, matched: true)
        )
        XCTAssertEqual(follow(nav, "https://example.com/next"), .openInBrowser)
        XCTAssertEqual(follow(nav, "https://new.example/next"), .allow)
    }

    // MARK: Finding 6

    func testASubframeNeedsNoURL() {
        let nav = WebNavigation<Int>(addressHost: "example.com", hosts: [])
        XCTAssertEqual(
            nav.request(nil, frame: .subframe, kind: .link),
            WebRequest(decision: .allow, ownEnded: false, affectsMain: false)
        )
        XCTAssertEqual(
            nav.request(nil, frame: .main, kind: .link),
            WebRequest(decision: .cancel, ownEnded: false)
        )
    }

    func testAPageNormalisesItsSchemeAndHostOnce() {
        let page = WebPage(
            scheme: "HTTPS",
            host: " Example.COM ",
            port: nil,
            path: "",
            query: nil
        )
        XCTAssertEqual(page.webHost, "example.com")
        XCTAssertTrue(page.same(WebPage(URL(string: "https://example.com/")!)))
    }
}
