import XCTest
import FerruxWeb

final class WebTrustTests: XCTestCase {
    private typealias Navigation = WebNavigation<Int, String>

    private func page(_ url: String) -> WebPage {
        WebPage(URL(string: url)!)
    }

    private func url(_ string: String) -> URL {
        URL(string: string)!
    }

    private func request(
        _ nav: Navigation,
        _ address: String,
        frame: WebFrame = .main,
        kind: WebNavigationKind = .link
    ) -> WebEffect<String> {
        nav.request(address, url: url(address), frame: frame, kind: kind)
    }

    private func started(
        _ nav: Navigation,
        id: Int,
        _ address: String,
        request: String? = nil
    ) -> WebEffect<String> {
        nav.started(id: id, page(address), request: request ?? address)
    }

    private func beginOwn(
        _ nav: Navigation,
        _ address: String,
        id: Int = 1
    ) -> WebEffect<String> {
        let load = nav.start(address, page: page(address), own: true)
        _ = nav.loaded(id: id)
        _ = request(nav, address, kind: .other)
        _ = started(nav, id: id, address)
        return load
    }

    private func follow(
        _ nav: Navigation,
        _ address: String,
        kind: WebNavigationKind = .link
    ) -> WebEffect<String> {
        request(nav, address, kind: kind)
    }

    private func shown(_ nav: Navigation, _ address: String, id: Int = 1) {
        XCTAssertEqual(beginOwn(nav, address, id: id), .load(address))
        XCTAssertEqual(
            nav.commit(id: id, page(address)),
            .own
        )
        XCTAssertEqual(
            nav.finished(id: id, page(address)),
            .own
        )
    }

    // MARK: Finding 1

    func testTheLoadReturnedNavigationIsTheOnlyOwnIdentity() {
        let nav = Navigation(addressHost: "example.com", hosts: [])
        XCTAssertEqual(
            nav.start("https://example.com/", page: page("https://example.com/"), own: true),
            .load("https://example.com/")
        )
        XCTAssertEqual(nav.loaded(id: 2), .none)
        // A late start of another navigation on the same URL does not take ownership of #2.
        XCTAssertEqual(
            started(nav, id: 1, "https://example.com/"),
            .none
        )
        XCTAssertTrue(nav.isLoadingAddress)
        // A policy for an outside page is not an own redirect before #2 has started.
        XCTAssertEqual(
            request(nav, "https://outside.example/", kind: .other),
            .fail
        )
        XCTAssertFalse(nav.isLoadingAddress)
        XCTAssertEqual(
            nav.commit(id: 1, page("https://outside.example/")),
            .none
        )
        XCTAssertEqual(
            follow(nav, "https://outside.example/"),
            .open("https://outside.example/")
        )
    }

    func testTheLoadReturnedIdentityOwnsItsOwnSameURLNavigation() {
        let nav = Navigation(addressHost: "example.com", hosts: [])
        XCTAssertEqual(
            nav.start("https://example.com/", page: page("https://example.com/"), own: true),
            .load("https://example.com/")
        )
        XCTAssertEqual(nav.loaded(id: 2), .none)
        XCTAssertEqual(
            started(nav, id: 1, "https://example.com/"),
            .none
        )
        XCTAssertEqual(
            request(nav, "https://example.com/", kind: .other),
            .allow
        )
        XCTAssertEqual(
            started(nav, id: 2, "https://example.com/"),
            .none
        )
        XCTAssertEqual(
            nav.commit(id: 1, page("https://example.com/")),
            .none
        )
        XCTAssertTrue(nav.isLoadingAddress)
        XCTAssertEqual(
            nav.commit(id: 2, page("https://example.com/")),
            .own
        )
        XCTAssertFalse(nav.isLoadingAddress)
    }

    func testLoadReturningNilEndsTheOwnNavigation() {
        let nav = Navigation(addressHost: "example.com", hosts: [])
        XCTAssertEqual(
            nav.start("https://example.com/", page: page("https://example.com/"), own: true),
            .load("https://example.com/")
        )
        XCTAssertEqual(nav.loaded(id: nil), .fail)
        XCTAssertFalse(nav.isLoadingAddress)
        XCTAssertEqual(
            request(nav, "https://example.com/", kind: .other),
            .allow
        )
        XCTAssertEqual(
            started(nav, id: 2, "https://example.com/"),
            .none
        )
        XCTAssertEqual(
            nav.commit(id: 2, page("https://example.com/")),
            .none
        )
    }

    func testUnconfirmedRedirectCandidatesGrantNothing() {
        let unconfirmed = Navigation(addressHost: "example.com", hosts: [])
        XCTAssertEqual(beginOwn(unconfirmed, "https://example.com/", id: 1), .load("https://example.com/"))
        XCTAssertEqual(
            request(unconfirmed, "https://hop.example/", kind: .other),
            .allow
        )
        XCTAssertTrue(unconfirmed.hasUnconfirmedRedirect)
        // A redirect of another identity is not confirmation.
        XCTAssertFalse(unconfirmed.redirected(id: 2))
        XCTAssertTrue(unconfirmed.hasUnconfirmedRedirect)
        XCTAssertEqual(
            unconfirmed.commit(id: 1, page("https://hop.example/")),
            .none
        )
        XCTAssertFalse(unconfirmed.hasUnconfirmedRedirect)
        XCTAssertFalse(unconfirmed.isLoadingAddress)
        XCTAssertEqual(
            follow(unconfirmed, "https://hop.example/"),
            .open("https://hop.example/")
        )

        let finishedUnconfirmed = Navigation(addressHost: "example.com", hosts: [])
        XCTAssertEqual(beginOwn(finishedUnconfirmed, "https://example.com/", id: 1), .load("https://example.com/"))
        XCTAssertEqual(
            request(finishedUnconfirmed, "https://hop.example/", kind: .other),
            .allow
        )
        XCTAssertEqual(
            finishedUnconfirmed.finished(id: 1, page("https://hop.example/")),
            .ended
        )
        XCTAssertFalse(finishedUnconfirmed.hasUnconfirmedRedirect)
        XCTAssertEqual(
            follow(finishedUnconfirmed, "https://hop.example/"),
            .open("https://hop.example/")
        )

        let confirmed = Navigation(addressHost: "example.com", hosts: [])
        XCTAssertEqual(beginOwn(confirmed, "https://example.com/", id: 1), .load("https://example.com/"))
        XCTAssertEqual(
            request(confirmed, "https://hop.example/", kind: .other),
            .allow
        )
        XCTAssertTrue(confirmed.hasUnconfirmedRedirect)
        XCTAssertTrue(confirmed.redirected(id: 1))
        XCTAssertFalse(confirmed.hasUnconfirmedRedirect)
        XCTAssertEqual(
            confirmed.commit(id: 1, page("https://hop.example/")),
            .own
        )
        XCTAssertEqual(follow(confirmed, "https://hop.example/"), .allow)
    }

    func testAnUnconfirmedRedirectDoesNotAllowAnother() {
        let nav = Navigation(addressHost: "example.com", hosts: [])
        XCTAssertEqual(beginOwn(nav, "https://example.com/", id: 1), .load("https://example.com/"))
        XCTAssertEqual(request(nav, "https://hop.example/", kind: .other), .allow)
        XCTAssertTrue(nav.hasUnconfirmedRedirect)
        XCTAssertEqual(request(nav, "https://evil.example/", kind: .other), .fail)
        XCTAssertFalse(nav.hasUnconfirmedRedirect)
        XCTAssertFalse(nav.isLoadingAddress)
    }

    // MARK: Finding 2

    func testFinishEndsTheNavigationWhateverTheURLSays() {
        let mismatch = Navigation(addressHost: "example.com", hosts: [])
        XCTAssertEqual(beginOwn(mismatch, "https://example.com/", id: 1), .load("https://example.com/"))
        XCTAssertEqual(
            mismatch.finished(id: 1, page("https://old.example/")),
            .ended
        )
        XCTAssertFalse(mismatch.isLoadingAddress)
        XCTAssertEqual(
            request(mismatch, "https://outside.example/", kind: .other),
            .cancel
        )

        let unreadable = Navigation(addressHost: "example.com", hosts: [])
        XCTAssertEqual(beginOwn(unreadable, "https://example.com/", id: 1), .load("https://example.com/"))
        XCTAssertEqual(
            request(unreadable, "https://hop.example/", kind: .other),
            .allow
        )
        XCTAssertTrue(unreadable.redirected(id: 1))
        XCTAssertEqual(
            unreadable.finished(id: 1, nil),
            .ended
        )
        XCTAssertFalse(unreadable.isLoadingAddress)
        XCTAssertEqual(
            follow(unreadable, "https://hop.example/"),
            .open("https://hop.example/")
        )
    }

    func testNilCommitDoesNotJoinACandidate() {
        let nav = Navigation(addressHost: "example.com", hosts: [])
        XCTAssertEqual(beginOwn(nav, "https://example.com/", id: 1), .load("https://example.com/"))
        XCTAssertEqual(
            request(nav, "https://hop.example/", kind: .other),
            .allow
        )
        XCTAssertTrue(nav.redirected(id: 1))
        XCTAssertEqual(
            nav.commit(id: 1, nil),
            .none
        )
        XCTAssertFalse(nav.isLoadingAddress)
        XCTAssertEqual(
            follow(nav, "https://hop.example/"),
            .open("https://hop.example/")
        )
    }

    // MARK: Finding 3

    func testExternalNewWindowLeavesTheProvisionalMainLoad() {
        for kind in [WebNavigationKind.link, .other] {
            let nav = Navigation(addressHost: "example.com", hosts: [])
            XCTAssertEqual(beginOwn(nav, "https://example.com/", id: 1), .load("https://example.com/"))
            XCTAssertEqual(
                request(nav, "https://hop.example/", kind: .other),
                .allow
            )
            XCTAssertTrue(nav.redirected(id: 1))
            let window = request(nav, "https://outside.example/", frame: .newWindow, kind: kind)
            XCTAssertEqual(
                window,
                kind == .link
                    ? .open("https://outside.example/")
                    : .cancel
            )
            XCTAssertTrue(nav.isLoadingAddress)
            XCTAssertEqual(
                nav.commit(id: 1, page("https://hop.example/")),
                .own
            )
            XCTAssertEqual(follow(nav, "https://hop.example/"), .allow)
        }
    }

    func testWindowWithoutURLDuringLoadLeavesMainAlone() {
        let nav = Navigation(addressHost: "example.com", hosts: [])
        XCTAssertEqual(beginOwn(nav, "https://example.com/", id: 1), .load("https://example.com/"))
        XCTAssertEqual(
            nav.request("no-url", url: nil, frame: .newWindow, kind: .link),
            .cancel
        )
        XCTAssertTrue(nav.isLoadingAddress)
        XCTAssertEqual(nav.pause(), .stop)
        XCTAssertFalse(nav.isLoadingAddress)
        XCTAssertEqual(nav.resume(), .load("https://example.com/"))
        XCTAssertTrue(nav.isLoadingAddress)
    }

    // MARK: Finding 4

    func testAReissuedWindowIsRejudgedWithCurrentHosts() {
        let nav = Navigation(addressHost: "example.com", hosts: ["docs.example.com"])
        shown(nav, "https://example.com/", id: 1)
        XCTAssertEqual(
            request(nav, "https://docs.example.com/next", frame: .newWindow, kind: .link),
            .load("https://docs.example.com/next")
        )
        XCTAssertEqual(nav.loaded(id: 2), .none)
        nav.setHosts([])
        XCTAssertEqual(
            request(nav, "https://docs.example.com/next", kind: .other),
            .open("https://docs.example.com/next")
        )
        XCTAssertEqual(
            nav.finished(id: 2, page("https://docs.example.com/next")),
            .none
        )
    }

    func testAReissuedWindowKeepsItsLinkOnlyForThatLoad() {
        let link = Navigation(addressHost: "example.com", hosts: ["docs.example.com"])
        shown(link, "https://example.com/", id: 1)
        XCTAssertEqual(
            request(link, "https://docs.example.com/next", frame: .newWindow, kind: .link),
            .load("https://docs.example.com/next")
        )
        XCTAssertEqual(link.loaded(id: 2), .none)
        XCTAssertEqual(
            request(link, "https://docs.example.com/next", kind: .other),
            .allow
        )
        XCTAssertEqual(started(link, id: 2, "https://docs.example.com/next"), .none)
        XCTAssertEqual(
            request(link, "https://outside.example/", kind: .other),
            .open("https://outside.example/")
        )

        let form = Navigation(addressHost: "example.com", hosts: ["docs.example.com"])
        shown(form, "https://example.com/", id: 1)
        XCTAssertEqual(
            request(form, "https://docs.example.com/next", frame: .newWindow, kind: .link),
            .load("https://docs.example.com/next")
        )
        XCTAssertEqual(form.loaded(id: 2), .none)
        XCTAssertEqual(
            request(form, "https://docs.example.com/next", kind: .form),
            .allow
        )
        XCTAssertEqual(started(form, id: 2, "https://docs.example.com/next"), .none)
        XCTAssertEqual(
            request(form, "https://outside.example/", kind: .form),
            .cancel
        )

        let unissued = Navigation(addressHost: "example.com", hosts: ["docs.example.com"])
        shown(unissued, "https://example.com/", id: 1)
        XCTAssertEqual(
            request(unissued, "https://docs.example.com/next", frame: .newWindow, kind: .link),
            .load("https://docs.example.com/next")
        )
        XCTAssertEqual(unissued.loaded(id: nil), .none)
        XCTAssertEqual(
            request(unissued, "https://docs.example.com/next", kind: .other),
            .allow
        )
        XCTAssertEqual(started(unissued, id: 2, "https://docs.example.com/next"), .none)
        XCTAssertEqual(
            request(unissued, "https://outside.example/", kind: .other),
            .cancel
        )
    }

    // MARK: Finding 5

    func testPausedViewRefusesNewNavigationsAndKeepsTheAddressWaiting() {
        let nav = Navigation(addressHost: "example.com", hosts: ["docs.example.com"])
        shown(nav, "https://example.com/", id: 1)
        XCTAssertEqual(nav.pause(), .none)
        XCTAssertEqual(
            request(nav, "https://docs.example.com/next", frame: .newWindow, kind: .link),
            .cancel
        )
        XCTAssertEqual(
            request(nav, "https://example.com/next", kind: .link),
            .cancel
        )
        XCTAssertEqual(
            request(nav, "https://ads.example/", frame: .subframe, kind: .link),
            .allow
        )
        XCTAssertEqual(
            started(nav, id: 9, "https://example.com/next"),
            .none
        )
        XCTAssertEqual(
            nav.finished(id: 9, page("https://example.com/next")),
            .none
        )
        nav.setAddress(
            request: "https://new.example/",
            page: page("https://new.example/")
        )
        XCTAssertEqual(
            nav.start("https://new.example/", page: page("https://new.example/"), own: true),
            .none
        )
        XCTAssertFalse(nav.isLoadingAddress)
        XCTAssertEqual(nav.resume(), .load("https://new.example/"))
        XCTAssertTrue(nav.isLoadingAddress)
        XCTAssertEqual(nav.loaded(id: 2), .none)
        XCTAssertEqual(request(nav, "https://new.example/", kind: .other), .allow)
        XCTAssertEqual(started(nav, id: 2, "https://new.example/"), .none)
        XCTAssertEqual(
            nav.commit(id: 2, page("https://new.example/")),
            .own
        )
        XCTAssertEqual(
            nav.finished(id: 2, page("https://new.example/")),
            .own
        )
        XCTAssertEqual(
            follow(nav, "https://example.com/next"),
            .open("https://example.com/next")
        )
        XCTAssertEqual(follow(nav, "https://new.example/next"), .allow)
    }

    func testPauseThenNewAddressThenLatePolicyResumesTheNewOwnLoad() {
        let nav = Navigation(addressHost: "example.com", hosts: ["docs.example.com"])
        XCTAssertEqual(beginOwn(nav, "https://example.com/", id: 1), .load("https://example.com/"))
        XCTAssertEqual(nav.pause(), .stop)
        XCTAssertFalse(nav.isLoadingAddress)
        nav.setAddress(
            request: "https://new.example/",
            page: page("https://new.example/")
        )
        XCTAssertEqual(
            nav.start("https://new.example/", page: page("https://new.example/"), own: true),
            .none
        )
        XCTAssertEqual(request(nav, "https://outside.example/", kind: .other), .cancel)
        XCTAssertFalse(nav.isLoadingAddress)
        XCTAssertEqual(nav.resume(), .load("https://new.example/"))
        XCTAssertTrue(nav.isLoadingAddress)
        XCTAssertEqual(nav.loaded(id: 2), .none)
        XCTAssertEqual(request(nav, "https://new.example/", kind: .other), .allow)
        XCTAssertEqual(started(nav, id: 2, "https://new.example/"), .none)
        XCTAssertEqual(nav.commit(id: 2, page("https://new.example/")), .own)
        XCTAssertFalse(nav.isLoadingAddress)
    }

    func testPauseBeforeAndAfterRedirectConfirmation() {
        let before = Navigation(addressHost: "example.com", hosts: [])
        XCTAssertEqual(beginOwn(before, "https://example.com/", id: 1), .load("https://example.com/"))
        XCTAssertEqual(request(before, "https://hop.example/", kind: .other), .allow)
        XCTAssertTrue(before.hasUnconfirmedRedirect)
        XCTAssertEqual(before.pause(), .stop)
        XCTAssertFalse(before.isLoadingAddress)
        XCTAssertEqual(before.resume(), .load("https://example.com/"))
        XCTAssertTrue(before.isLoadingAddress)

        let after = Navigation(addressHost: "example.com", hosts: [])
        XCTAssertEqual(beginOwn(after, "https://example.com/", id: 1), .load("https://example.com/"))
        XCTAssertEqual(request(after, "https://hop.example/", kind: .other), .allow)
        XCTAssertTrue(after.redirected(id: 1))
        XCTAssertEqual(after.pause(), .stop)
        XCTAssertFalse(after.isLoadingAddress)
        XCTAssertEqual(after.resume(), .load("https://hop.example/"))
        XCTAssertTrue(after.isLoadingAddress)
    }

    // MARK: Process termination

    func testProcessEndingWhileShowingReloadsTheShownPage() {
        let nav = Navigation(addressHost: "example.com", hosts: [])
        shown(nav, "https://example.com/", id: 1)
        XCTAssertEqual(nav.terminated(), .load("https://example.com/"))
        XCTAssertFalse(nav.isLoadingAddress)
        XCTAssertEqual(nav.loaded(id: 2), .none)
        XCTAssertEqual(request(nav, "https://example.com/", kind: .other), .allow)
        XCTAssertEqual(started(nav, id: 2, "https://example.com/"), .none)
    }

    func testProcessEndingWhileLoadingReloadsThePendingLoad() {
        let nav = Navigation(addressHost: "example.com", hosts: [])
        XCTAssertEqual(beginOwn(nav, "https://example.com/", id: 1), .load("https://example.com/"))
        XCTAssertEqual(nav.terminated(), .load("https://example.com/"))
        XCTAssertTrue(nav.isLoadingAddress)
        XCTAssertEqual(nav.loaded(id: 2), .none)
        XCTAssertEqual(request(nav, "https://example.com/", kind: .other), .allow)
        XCTAssertEqual(started(nav, id: 2, "https://example.com/"), .none)
        XCTAssertEqual(nav.commit(id: 2, page("https://example.com/")), .own)
    }

    func testProcessEndingWhileANewNavigationIsInFlightReloadsIt() {
        let nav = Navigation(addressHost: "example.com", hosts: [])
        shown(nav, "https://example.com/", id: 1)
        XCTAssertEqual(follow(nav, "https://example.com/next"), .allow)
        XCTAssertEqual(started(nav, id: 2, "https://example.com/next"), .none)
        XCTAssertEqual(nav.terminated(), .load("https://example.com/next"))
        XCTAssertFalse(nav.isLoadingAddress)
    }

    func testProcessEndingAfterAPostCommitErrorReloadsTheCommittedPage() {
        let nav = Navigation(addressHost: "example.com", hosts: [])
        XCTAssertEqual(beginOwn(nav, "https://example.com/", id: 1), .load("https://example.com/"))
        XCTAssertEqual(request(nav, "https://hop.example/", kind: .other), .allow)
        XCTAssertTrue(nav.redirected(id: 1))
        XCTAssertEqual(nav.commit(id: 1, page("https://hop.example/")), .own)
        XCTAssertEqual(nav.failed(id: 1), .error)
        XCTAssertEqual(nav.terminated(), .load("https://hop.example/"))
        XCTAssertFalse(nav.isLoadingAddress)
    }

    func testProcessEndingBeforeAPageShowsReloadsTheAddress() {
        let nav = Navigation(addressHost: "example.com", hosts: [])
        nav.setAddress(
            request: "https://example.com/",
            page: page("https://example.com/")
        )
        XCTAssertEqual(nav.terminated(), .load("https://example.com/"))
        XCTAssertFalse(nav.isLoadingAddress)
    }

    func testProcessEndingWhilePausedReloadsTheShownPageOnResume() {
        let nav = Navigation(addressHost: "example.com", hosts: [])
        shown(nav, "https://example.com/", id: 1)
        XCTAssertEqual(nav.pause(), .none)
        XCTAssertEqual(nav.terminated(), .held)
        XCTAssertFalse(nav.isLoadingAddress)
        XCTAssertEqual(nav.resume(), .load("https://example.com/"))
        XCTAssertFalse(nav.isLoadingAddress)
    }

    func testProcessEndingWithAHeldLoadKeepsIt() {
        let nav = Navigation(addressHost: "example.com", hosts: [])
        XCTAssertEqual(beginOwn(nav, "https://example.com/", id: 1), .load("https://example.com/"))
        XCTAssertEqual(nav.pause(), .stop)
        XCTAssertFalse(nav.isLoadingAddress)
        XCTAssertEqual(nav.terminated(), .held)
        XCTAssertFalse(nav.isLoadingAddress)
        XCTAssertEqual(nav.resume(), .load("https://example.com/"))
        XCTAssertTrue(nav.isLoadingAddress)
    }

    // MARK: Finding 6

    func testASubframeNeedsNoURL() {
        let nav = Navigation(addressHost: "example.com", hosts: [])
        XCTAssertEqual(nav.resume(), .none)
        XCTAssertEqual(
            nav.request("sub", url: nil, frame: .subframe, kind: .link),
            .allow
        )
        XCTAssertEqual(
            nav.request("main", url: nil, frame: .main, kind: .link),
            .cancel
        )
    }

    func testAPageNormalisesSchemeAndHost() {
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
