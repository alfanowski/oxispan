import XCTest
import FerruxWeb

final class NavigationRuleTests: XCTestCase {
    private typealias Navigation = WebNavigation<Int>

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
        kind: WebNavigationKind = .link,
        repeats: Bool = true
    ) -> WebPolicy {
        nav.request(url(address), frame: frame, kind: kind, repeats: repeats)
    }

    private func started(_ nav: Navigation, id: Int, _ address: String) -> WebEffect {
        nav.started(id: id, url(address))
    }

    private func beginOwn(
        _ nav: Navigation,
        _ address: String,
        id: Int = 1
    ) -> WebEffect {
        let load = nav.start(url(address), page: page(address), own: true)
        _ = nav.loaded(id: id)
        _ = request(nav, address, kind: .other)
        _ = started(nav, id: id, address)
        return load
    }

    private func follow(
        _ nav: Navigation,
        _ address: String,
        kind: WebNavigationKind = .link
    ) -> WebPolicy {
        request(nav, address, kind: kind)
    }

    private func shown(_ nav: Navigation, _ address: String, id: Int = 1) {
        XCTAssertEqual(beginOwn(nav, address, id: id), .load(url(address)))
        XCTAssertEqual(nav.commit(id: id, page(address)), .own)
        XCTAssertEqual(nav.finished(id: id, page(address)), .own)
    }

    func testNavigationRule() {
        let cases: [(
            name: String,
            address: String?,
            hosts: [String],
            page: WebPage,
            frame: WebFrame,
            isLink: Bool,
            expected: WebDecision
        )] = [
            (
                "the first load of the address host stays inside",
                "example.com",
                [],
                page("https://example.com/"),
                .main,
                false,
                .allow
            ),
            (
                "an additional host stays inside",
                "example.com",
                ["docs.example.com"],
                page("https://docs.example.com/a"),
                .main,
                false,
                .allow
            ),
            (
                "a host with an underscore stays inside",
                "my_site.example",
                [],
                page("https://my_site.example/"),
                .main,
                true,
                .allow
            ),
            (
                "a sub-frame of an outside host stays inside",
                "example.com",
                [],
                page("https://ads.example/banner"),
                .subframe,
                true,
                .allow
            ),
            (
                "an outside link in the main frame opens in the browser",
                "example.com",
                [],
                page("https://other.example/a"),
                .main,
                true,
                .openInBrowser
            ),
            (
                "an outside http link too",
                "example.com",
                [],
                page("http://other.example/a"),
                .main,
                true,
                .openInBrowser
            ),
            (
                "a scripted outside navigation is cancelled",
                "example.com",
                [],
                page("https://other.example/a"),
                .main,
                false,
                .cancel
            ),
            (
                "an outside link with another scheme is cancelled",
                "example.com",
                [],
                page("mailto:a@example.com"),
                .main,
                true,
                .cancel
            ),
            (
                "a missing scheme is cancelled",
                "example.com",
                [],
                WebPage(scheme: nil, host: "example.com", port: nil, path: "/", query: nil),
                .main,
                true,
                .cancel
            ),
            (
                "an http address without a host is cancelled",
                "example.com",
                [],
                WebPage(scheme: "http", host: nil, port: nil, path: "/path", query: nil),
                .main,
                true,
                .cancel
            ),
            (
                "a blank host is cancelled",
                "example.com",
                [],
                WebPage(scheme: "https", host: " ", port: nil, path: "/", query: nil),
                .main,
                true,
                .cancel
            ),
            (
                "a sub-frame with another scheme stays inside",
                "example.com",
                [],
                page("about:blank"),
                .subframe,
                false,
                .allow
            ),
            (
                "host names are compared without case",
                "Example.COM",
                [],
                page("https://example.com/"),
                .main,
                false,
                .allow
            ),
            (
                "inside in a new window loads in the main frame",
                "example.com",
                [],
                page("https://example.com/page"),
                .newWindow,
                true,
                .loadInMainFrame
            ),
            (
                "an outside link in a new window opens in the browser",
                "example.com",
                [],
                page("https://other.example/"),
                .newWindow,
                true,
                .openInBrowser
            ),
            (
                "a scripted outside new window is cancelled",
                "example.com",
                [],
                page("https://other.example/"),
                .newWindow,
                false,
                .cancel
            ),
        ]
        for c in cases {
            let rule = WebNavigationRule(addressHost: c.address, hosts: c.hosts)
            XCTAssertEqual(
                rule.decide(c.page, frame: c.frame, isLink: c.isLink),
                c.expected,
                c.name
            )
        }
    }

    func testOnlyHttpAddressesWithAHostCanLoad() {
        XCTAssertTrue(WebNavigationRule.isWebAddress(scheme: "https", host: "example.com"))
        XCTAssertTrue(WebNavigationRule.isWebAddress(scheme: "http", host: "example.com"))
        XCTAssertTrue(WebNavigationRule.isWebAddress(scheme: "HTTP", host: "my_site.example"))
        XCTAssertFalse(WebNavigationRule.isWebAddress(scheme: nil, host: "example.com"))
        XCTAssertFalse(WebNavigationRule.isWebAddress(scheme: "https", host: nil))
        XCTAssertFalse(WebNavigationRule.isWebAddress(scheme: "https", host: ""))
        XCTAssertFalse(WebNavigationRule.isWebAddress(scheme: "https", host: " "))
        XCTAssertFalse(WebNavigationRule.isWebAddress(scheme: "file", host: nil))
        XCTAssertFalse(WebNavigationRule.isWebAddress(scheme: "mailto", host: nil))
        XCTAssertFalse(WebNavigationRule.isWebAddress(URL(string: "https:///")))
        XCTAssertTrue(WebNavigationRule.isWebAddress(URL(string: "https://example.com")))
    }

    func testAddressTrustEndsAtCommit() {
        let nav = Navigation(addressHost: "example.com", hosts: [])
        XCTAssertEqual(beginOwn(nav, "https://example.com/", id: 1), .load(url("https://example.com/")))
        XCTAssertEqual(
            request(nav, "https://redirect.example/next", kind: .other),
            .allow
        )
        // Before the address load commits, a redirect host is not trusted to anyone else.
        let loading = Navigation(addressHost: "example.com", hosts: [])
        XCTAssertEqual(beginOwn(loading, "https://example.com/", id: 1), .load(url("https://example.com/")))
        XCTAssertEqual(
            request(loading, "https://redirect.example/next", kind: .other),
            .allow
        )
        XCTAssertEqual(
            follow(loading, "https://redirect.example/next"),
            .open
        )
        // Nor when the server confirms it.
        let confirmed = Navigation(addressHost: "example.com", hosts: [])
        XCTAssertEqual(beginOwn(confirmed, "https://example.com/", id: 1), .load(url("https://example.com/")))
        XCTAssertEqual(request(confirmed, "https://redirect.example/next", kind: .other), .allow)
        XCTAssertTrue(confirmed.redirected(id: 1))
        XCTAssertEqual(follow(confirmed, "https://redirect.example/next"), .open)
        nav.redirected(id: 1)
        XCTAssertEqual(
            nav.commit(id: 1, page("https://redirect.example/next")),
            .own
        )
        XCTAssertFalse(nav.isLoadingAddress)
        XCTAssertEqual(follow(nav, "https://redirect.example/next"), .allow)
        XCTAssertEqual(follow(nav, "https://other.example/", kind: .other), .cancel)
    }

    func testAddressLoadLeftBeforeCommitDoesNotJoinItsHost() {
        let nav = Navigation(addressHost: "example.com", hosts: [])
        XCTAssertEqual(beginOwn(nav, "https://example.com/", id: 1), .load(url("https://example.com/")))
        XCTAssertEqual(
            request(nav, "https://redirect.example/next", kind: .other),
            .allow
        )
        // Even a confirmed redirect does not join until the address load commits.
        nav.redirected(id: 1)
        nav.detach()
        XCTAssertFalse(nav.isLoadingAddress)
        XCTAssertEqual(
            follow(nav, "https://redirect.example/next"),
            .open
        )
    }

    func testAddressWithTwoRedirects() {
        let nav = Navigation(addressHost: "example.com", hosts: [])
        XCTAssertEqual(
            nav.start(url("https://example.com/"), page: page("https://example.com/"), own: true),
            .load(url("https://example.com/"))
        )
        XCTAssertTrue(nav.isLoadingAddress)
        XCTAssertEqual(nav.loaded(id: 1), .none)
        XCTAssertEqual(request(nav, "https://example.com/", kind: .other), .allow)
        XCTAssertEqual(started(nav, id: 1, "https://example.com/"), .none)
        XCTAssertEqual(request(nav, "https://first.example/", kind: .other), .allow)
        // WebKit reports a server redirect with didReceiveServerRedirect, not didStartProvisional.
        XCTAssertTrue(nav.redirected(id: 1))
        XCTAssertEqual(request(nav, "https://final.example/", kind: .other), .allow)
        XCTAssertTrue(nav.redirected(id: 1))
        XCTAssertTrue(nav.isLoadingAddress)
        XCTAssertEqual(
            nav.commit(id: 1, page("https://final.example/")),
            .own
        )
        XCTAssertFalse(nav.isLoadingAddress)
        XCTAssertEqual(
            nav.finished(id: 1, page("https://final.example/")),
            .own
        )
        XCTAssertEqual(follow(nav, "https://final.example/next"), .allow)
        XCTAssertEqual(
            follow(nav, "https://first.example/"),
            .open
        )
        XCTAssertEqual(follow(nav, "https://final.example/"), .allow)
        XCTAssertEqual(follow(nav, "https://example.com/"), .allow)
    }

    func testOldPageScriptBeforeAddressAnswersAndItsRedirect() {
        let nav = Navigation(addressHost: "example.com", hosts: [])
        XCTAssertEqual(beginOwn(nav, "https://example.com/", id: 1), .load(url("https://example.com/")))
        // WebKit cancels the provisional address load before asking about the script's navigation.
        XCTAssertEqual(nav.failed(id: 1), .error)
        XCTAssertFalse(nav.isLoadingAddress)
        // The address load already ended at the cancellation, unlike Android where the request reports it.
        let script = request(nav, "https://example.com/scripted", kind: .other)
        XCTAssertEqual(script, .allow)
        XCTAssertEqual(started(nav, id: 2, "https://example.com/scripted"), .none)
        let redirect = request(nav, "https://outside.example/", kind: .other)
        XCTAssertEqual(redirect, .cancel)
    }

    func testOldPageScriptToOutsideBeforeAddressAnswersIsCancelled() {
        let nav = Navigation(addressHost: "example.com", hosts: [])
        XCTAssertEqual(beginOwn(nav, "https://example.com/", id: 1), .load(url("https://example.com/")))
        XCTAssertEqual(nav.failed(id: 1), .error)
        let script = request(nav, "https://outside.example/", kind: .other)
        XCTAssertEqual(script, .cancel)
        XCTAssertFalse(nav.isLoadingAddress)
    }

    func testScriptDuringTheLoad() {
        let nav = Navigation(addressHost: "example.com", hosts: [])
        XCTAssertEqual(beginOwn(nav, "https://example.com/", id: 1), .load(url("https://example.com/")))
        XCTAssertEqual(nav.failed(id: 1), .error)
        let script = request(nav, "https://outside.example/", kind: .other)
        XCTAssertEqual(script, .cancel)
        XCTAssertFalse(nav.isLoadingAddress)
        let redirect = request(nav, "https://elsewhere.example/", kind: .other)
        XCTAssertEqual(redirect, .cancel)
    }

    func testScriptInsideDuringTheLoadEndsAddressTrust() {
        let nav = Navigation(addressHost: "example.com", hosts: [])
        XCTAssertEqual(beginOwn(nav, "https://example.com/", id: 1), .load(url("https://example.com/")))
        XCTAssertEqual(nav.failed(id: 1), .error)
        let script = request(nav, "https://example.com/scripted", kind: .other)
        XCTAssertEqual(script, .allow)
        XCTAssertFalse(nav.isLoadingAddress)
        XCTAssertEqual(started(nav, id: 2, "https://example.com/scripted"), .none)
        let redirect = request(nav, "https://outside.example/", kind: .other)
        XCTAssertEqual(redirect, .cancel)
    }

    func testFormPostWithoutAnOverrideIsJudgedAtTheStart() {
        let nav = Navigation(addressHost: "example.com", hosts: [])
        XCTAssertEqual(beginOwn(nav, "https://example.com/", id: 1), .load(url("https://example.com/")))
        let form = started(nav, id: 2, "https://outside.example/form")
        XCTAssertEqual(form, .stop)
        XCTAssertFalse(nav.isLoadingAddress)
    }

    func testFormPostIsJudgedAtItsPolicyAction() {
        let nav = Navigation(addressHost: "example.com", hosts: [])
        XCTAssertEqual(beginOwn(nav, "https://example.com/", id: 1), .load(url("https://example.com/")))
        // WebKit asks the policy delegate for a form POST; its kind is not the pending address load.
        let form = request(nav, "https://outside.example/form", kind: .form)
        XCTAssertEqual(form, .fail)
        XCTAssertFalse(nav.isLoadingAddress)
    }

    func testFormPostInsideItsRedirectIsCancelled() {
        let nav = Navigation(addressHost: "example.com", hosts: [])
        XCTAssertEqual(beginOwn(nav, "https://example.com/", id: 1), .load(url("https://example.com/")))
        let form = started(nav, id: 2, "https://example.com/form")
        XCTAssertEqual(form, .none)
        XCTAssertFalse(nav.isLoadingAddress)
        let redirect = request(nav, "https://outside.example/", kind: .other)
        XCTAssertEqual(redirect, .cancel)
    }

    func testLinkTappedBeforeTheFirstLoadEnded() {
        let nav = Navigation(addressHost: "example.com", hosts: [])
        XCTAssertEqual(beginOwn(nav, "https://example.com/", id: 1), .load(url("https://example.com/")))
        let tapped = request(nav, "https://outside.example/", kind: .link)
        XCTAssertEqual(tapped, .open)
        XCTAssertFalse(nav.isLoadingAddress)
    }

    func testLinkTappedDuringAddressLoadWebKitCancelsTheAddressFirst() {
        let nav = Navigation(addressHost: "example.com", hosts: [])
        XCTAssertEqual(beginOwn(nav, "https://example.com/", id: 1), .load(url("https://example.com/")))
        // WebKit reports the cancelled provisional address load before this policy callback.
        XCTAssertEqual(nav.failed(id: 1), .error)
        let tapped = request(nav, "https://outside.example/", kind: .link)
        XCTAssertEqual(tapped, .open)
        XCTAssertFalse(nav.isLoadingAddress)
    }

    func testInsideLinkTappedBeforeTheFirstLoadEndedKeepsItsLinkNature() {
        let nav = Navigation(addressHost: "example.com", hosts: [])
        XCTAssertEqual(beginOwn(nav, "https://example.com/", id: 1), .load(url("https://example.com/")))
        let tapped = request(nav, "https://example.com/next", kind: .link)
        XCTAssertEqual(tapped, .allow)
        XCTAssertFalse(nav.isLoadingAddress)
        XCTAssertEqual(started(nav, id: 2, "https://example.com/next"), .none)
        // WebKit keeps the navigation type of a redirect.
        let redirect = request(nav, "https://outside.example/", kind: .link)
        XCTAssertEqual(redirect, .open)
    }

    func testLinkRedirectKeepsItsLinkNature() {
        let nav = Navigation(addressHost: "example.com", hosts: [])
        shown(nav, "https://example.com/", id: 1)
        XCTAssertEqual(follow(nav, "https://example.com/redirect"), .allow)
        XCTAssertEqual(started(nav, id: 2, "https://example.com/redirect"), .none)
        let redirect = request(nav, "https://outside.example/", kind: .link)
        XCTAssertEqual(redirect, .open)
    }

    func testFormRedirectToOutsideIsCancelled() {
        let nav = Navigation(addressHost: "example.com", hosts: [])
        shown(nav, "https://example.com/", id: 1)
        XCTAssertEqual(
            request(nav, "https://example.com/form", kind: .form),
            .allow
        )
        XCTAssertEqual(started(nav, id: 2, "https://example.com/form"), .none)
        let redirect = request(nav, "https://outside.example/", kind: .form)
        XCTAssertEqual(redirect, .cancel)
    }

    func testBackIsAnOrdinaryNonLinkNavigation() {
        let nav = Navigation(addressHost: "example.com", hosts: ["docs.example.com"])
        shown(nav, "https://example.com/", id: 1)
        XCTAssertEqual(follow(nav, "https://docs.example.com/"), .allow)
        XCTAssertEqual(started(nav, id: 2, "https://docs.example.com/"), .none)
        XCTAssertEqual(nav.commit(id: 2, page("https://docs.example.com/")), .none)
        XCTAssertEqual(
            nav.finished(id: 2, page("https://docs.example.com/")),
            .page
        )
        let back = request(nav, "https://example.com/", kind: .backForward)
        XCTAssertEqual(back, .allow)
        XCTAssertEqual(started(nav, id: 3, "https://example.com/"), .none)
        let redirect = request(nav, "https://outside.example/", kind: .other)
        XCTAssertEqual(redirect, .cancel)
    }

    func testBackDuringAnAddressLoadLeavesThatLoad() {
        let nav = Navigation(addressHost: "example.com", hosts: [])
        XCTAssertEqual(beginOwn(nav, "https://example.com/", id: 1), .load(url("https://example.com/")))
        let back = started(nav, id: 2, "https://example.com/previous")
        XCTAssertEqual(back, .none)
        XCTAssertFalse(nav.isLoadingAddress)
    }

    func testRotationInTheMiddle() {
        let nav = Navigation(addressHost: "example.com", hosts: [])
        XCTAssertEqual(beginOwn(nav, "https://example.com/", id: 1), .load(url("https://example.com/")))
        XCTAssertEqual(request(nav, "https://hop.example/", kind: .other), .allow)
        nav.detach()
        XCTAssertEqual(
            request(nav, "https://stray.example/", kind: .other),
            .cancel
        )
        XCTAssertEqual(
            nav.start(url("https://example.com/"), page: page("https://example.com/"), own: true),
            .load(url("https://example.com/"))
        )
        XCTAssertEqual(nav.loaded(id: 2), .none)
        XCTAssertEqual(request(nav, "https://example.com/", kind: .other), .allow)
        XCTAssertEqual(started(nav, id: 2, "https://example.com/"), .none)
        XCTAssertEqual(request(nav, "https://hop.example/", kind: .other), .allow)
        XCTAssertTrue(nav.redirected(id: 2))
        XCTAssertEqual(
            nav.commit(id: 2, page("https://hop.example/")),
            .own
        )
        XCTAssertFalse(nav.isLoadingAddress)
        XCTAssertEqual(
            nav.finished(id: 2, page("https://hop.example/")),
            .own
        )
        XCTAssertEqual(follow(nav, "https://hop.example/"), .allow)
    }

    func testCommitThenRedirect() {
        let nav = Navigation(addressHost: "example.com", hosts: [])
        XCTAssertEqual(beginOwn(nav, "https://example.com/", id: 1), .load(url("https://example.com/")))
        XCTAssertEqual(request(nav, "https://hop.example/", kind: .other), .allow)
        XCTAssertTrue(nav.redirected(id: 1))
        XCTAssertEqual(
            nav.commit(id: 1, page("https://hop.example/")),
            .own
        )
        XCTAssertFalse(nav.isLoadingAddress)
        let late = request(nav, "https://outside.example/", kind: .other)
        XCTAssertEqual(late, .cancel)
        XCTAssertEqual(
            nav.finished(id: 1, page("https://hop.example/")),
            .own
        )
    }

    func testRedirectWithoutAPendingNavigationIsJudgedOrdinary() {
        let nav = Navigation(addressHost: "example.com", hosts: [])
        XCTAssertEqual(
            request(nav, "https://outside.example/", kind: .other),
            .cancel
        )
        XCTAssertEqual(
            request(nav, "https://example.com/", kind: .other),
            .allow
        )
    }

    func testARedirectToAnotherSchemeIsCancelled() {
        let nav = Navigation(addressHost: "example.com", hosts: [])
        XCTAssertEqual(beginOwn(nav, "https://example.com/", id: 1), .load(url("https://example.com/")))
        let ftp = request(nav, "ftp://example.com/file", kind: .other)
        XCTAssertEqual(ftp, .fail)
        XCTAssertFalse(nav.isLoadingAddress)
    }

    func testRepeatedStartOfTheAddressRefusesOwnTrust() {
        let nav = Navigation(addressHost: "example.com", hosts: [])
        XCTAssertEqual(beginOwn(nav, "https://example.com/", id: 1), .load(url("https://example.com/")))
        XCTAssertEqual(
            started(nav, id: 2, "https://example.com/"),
            .none
        )
        XCTAssertFalse(nav.isLoadingAddress)
        XCTAssertEqual(
            request(nav, "https://outside.example/", kind: .other),
            .cancel
        )
    }

    func testLateCallbackBeforeTheOwnStartIsIgnored() {
        let nav = Navigation(addressHost: "example.com", hosts: [])
        XCTAssertEqual(
            nav.start(url("https://example.com/"), page: page("https://example.com/"), own: true),
            .load(url("https://example.com/"))
        )
        XCTAssertEqual(nav.loaded(id: 1), .none)
        XCTAssertEqual(started(nav, id: 2, "https://example.com/"), .none)
        XCTAssertTrue(nav.isLoadingAddress)
        XCTAssertEqual(started(nav, id: 1, "https://example.com/"), .none)
        XCTAssertTrue(nav.isLoadingAddress)
        XCTAssertEqual(nav.commit(id: 1, page("https://example.com/")), .own)
        XCTAssertFalse(nav.isLoadingAddress)
    }

    func testAHostReachedBeforeARotationIsForgotten() {
        let nav = Navigation(addressHost: "example.com", hosts: [])
        XCTAssertEqual(beginOwn(nav, "https://example.com/", id: 1), .load(url("https://example.com/")))
        XCTAssertEqual(request(nav, "https://hop.example/", kind: .other), .allow)
        XCTAssertTrue(nav.redirected(id: 1))
        nav.detach()
        XCTAssertFalse(nav.isLoadingAddress)
        XCTAssertEqual(beginOwn(nav, "https://example.com/", id: 2), .load(url("https://example.com/")))
        XCTAssertEqual(nav.commit(id: 2, page("https://example.com/")), .own)
        XCTAssertEqual(
            nav.finished(id: 2, page("https://example.com/")),
            .own
        )
        XCTAssertEqual(follow(nav, "https://hop.example/"), .open)
    }

    func testACommittedHostIsForgottenWhenTheViewGoesAway() {
        let nav = Navigation(addressHost: "example.com", hosts: [])
        XCTAssertEqual(beginOwn(nav, "https://example.com/", id: 1), .load(url("https://example.com/")))
        XCTAssertEqual(request(nav, "https://hop.example/", kind: .other), .allow)
        XCTAssertTrue(nav.redirected(id: 1))
        XCTAssertEqual(nav.commit(id: 1, page("https://hop.example/")), .own)
        XCTAssertEqual(follow(nav, "https://hop.example/"), .allow)
        nav.detach()
        XCTAssertFalse(nav.isLoadingAddress)
        XCTAssertEqual(follow(nav, "https://hop.example/"), .open)
    }

    func testARotationResumesWhereTheRedirectLed() {
        let nav = Navigation(addressHost: "example.com", hosts: [])
        XCTAssertEqual(beginOwn(nav, "https://hop.example/", id: 1), .load(url("https://hop.example/")))
        XCTAssertEqual(nav.commit(id: 1, page("https://hop.example/")), .own)
        XCTAssertEqual(follow(nav, "https://hop.example/"), .allow)
    }

    func testAFormSentToThePageOfALinkDoesNotInheritTheLink() {
        let nav = Navigation(addressHost: "example.com", hosts: [])
        XCTAssertEqual(follow(nav, "https://example.com/next"), .allow)
        XCTAssertEqual(
            started(nav, id: 1, "https://example.com/next"),
            .none
        )
        XCTAssertEqual(
            started(nav, id: 2, "https://example.com/next"),
            .none
        )
        XCTAssertEqual(
            follow(nav, "https://outside.example/", kind: .form),
            .cancel
        )
    }

    func testAnErrorOfThePageBeforeDoesNotFailTheAddress() {
        let nav = Navigation(addressHost: "example.com", hosts: [])
        XCTAssertEqual(beginOwn(nav, "https://example.com/", id: 1), .load(url("https://example.com/")))
        // WebKit identifies the navigation: an error of another navigation is not this address load.
        XCTAssertEqual(nav.failed(id: 2), .none)
        XCTAssertTrue(nav.isLoadingAddress)
        XCTAssertEqual(nav.failed(id: 1), .error)
        XCTAssertFalse(nav.isLoadingAddress)
    }

    func testAnErrorBeforeTheAddressCommitsTrustsNoHost() {
        for confirmed in [false, true] {
            let nav = Navigation(addressHost: "example.com", hosts: [])
            XCTAssertEqual(beginOwn(nav, "https://example.com/", id: 1), .load(url("https://example.com/")))
            XCTAssertEqual(request(nav, "https://hop.example/", kind: .other), .allow)
            if confirmed { XCTAssertTrue(nav.redirected(id: 1)) }
            XCTAssertEqual(nav.failed(id: 1), .error)
            XCTAssertEqual(follow(nav, "https://hop.example/"), .open)
        }
    }

    func testAnErrorFromOutsideDoesNotReplaceAShownPage() {
        let nav = Navigation(addressHost: "example.com", hosts: [])
        shown(nav, "https://example.com/", id: 1)
        // WebKit identifies the navigation: a finished page has no pending error to report.
        XCTAssertEqual(nav.failed(id: 1), .none)
        XCTAssertEqual(nav.failed(id: 2), .none)
    }

    func testALateCommitOfAnotherPageEndsNothing() {
        let nav = Navigation(addressHost: "example.com", hosts: [])
        XCTAssertEqual(beginOwn(nav, "https://example.com/", id: 1), .load(url("https://example.com/")))
        // A foreign identity is ignored.
        XCTAssertEqual(
            nav.commit(id: 2, page("https://example.com/")),
            .none
        )
        XCTAssertTrue(nav.isLoadingAddress)
        // The active identity with a mismatched destination abandons the load.
        XCTAssertEqual(
            nav.commit(id: 1, page("https://old.example/")),
            .none
        )
        XCTAssertFalse(nav.isLoadingAddress)
        XCTAssertEqual(
            nav.finished(id: 1, page("https://old.example/")),
            .none
        )
        XCTAssertEqual(
            request(nav, "https://outside.example/", kind: .other),
            .cancel
        )
    }

    func testAReloadIsNotTheAddress() {
        let nav = Navigation(addressHost: "example.com", hosts: [])
        XCTAssertEqual(beginOwn(nav, "https://example.com/", id: 1), .load(url("https://example.com/")))
        XCTAssertEqual(
            nav.start(
                url("https://example.com/other"),
                page: page("https://example.com/other"),
                own: false
            ),
            .load(url("https://example.com/other"))
        )
        XCTAssertFalse(nav.isLoadingAddress)
        XCTAssertEqual(
            request(nav, "https://example.com/other", kind: .reload),
            .allow
        )
        XCTAssertEqual(
            started(nav, id: 2, "https://example.com/other"),
            .none
        )
    }

    func testHostsChangeWhileLoading() {
        let nav = Navigation(addressHost: "example.com", hosts: [])
        XCTAssertFalse(nav.isLoadingAddress)
        XCTAssertEqual(beginOwn(nav, "https://example.com/", id: 1), .load(url("https://example.com/")))
        XCTAssertTrue(nav.isLoadingAddress)
        nav.setHosts(["docs.example.com"])
        XCTAssertTrue(nav.isLoadingAddress)
        XCTAssertEqual(
            request(nav, "https://redirect.example/", kind: .other),
            .allow
        )
        XCTAssertTrue(nav.redirected(id: 1))
        XCTAssertEqual(nav.commit(id: 1, page("https://redirect.example/")), .own)
        XCTAssertFalse(nav.isLoadingAddress)
        XCTAssertEqual(follow(nav, "https://redirect.example/"), .allow)
        XCTAssertEqual(follow(nav, "https://other.example/", kind: .other), .cancel)
        XCTAssertEqual(follow(nav, "https://docs.example.com/"), .allow)
    }

    func testNewAddressForgetsTheHostTheOldOneReached() {
        let nav = Navigation(addressHost: "example.com", hosts: [])
        XCTAssertEqual(beginOwn(nav, "https://example.com/", id: 1), .load(url("https://example.com/")))
        XCTAssertEqual(
            request(nav, "https://redirect.example/", kind: .other),
            .allow
        )
        XCTAssertTrue(nav.redirected(id: 1))
        XCTAssertEqual(nav.commit(id: 1, page("https://redirect.example/")), .own)
        XCTAssertEqual(
            nav.finished(id: 1, page("https://redirect.example/")),
            .own
        )
        nav.setAddress(
            url("https://example.org/"),
            page: page("https://example.org/")
        )
        XCTAssertEqual(
            follow(nav, "https://redirect.example/"),
            .open
        )
        XCTAssertEqual(
            request(nav, "https://example.org/", kind: .other),
            .allow
        )
        XCTAssertEqual(
            nav.start(url("https://example.org/"), page: page("https://example.org/"), own: true),
            .load(url("https://example.org/"))
        )
        nav.setAddress(
            url("https://example.net/"),
            page: page("https://example.net/")
        )
        XCTAssertFalse(nav.isLoadingAddress)
    }

    func testAStaleNavigationCallbackIsIgnored() {
        let nav = Navigation(addressHost: "example.com", hosts: [])
        XCTAssertEqual(beginOwn(nav, "https://example.com/", id: 1), .load(url("https://example.com/")))
        XCTAssertEqual(nav.commit(id: 2, page("https://example.com/")), .none)
        XCTAssertEqual(
            nav.finished(id: 2, page("https://example.com/")),
            .none
        )
        XCTAssertEqual(nav.failed(id: 2), .none)
        XCTAssertTrue(nav.isLoadingAddress)
        XCTAssertEqual(nav.commit(id: 1, page("https://example.com/")), .own)
        XCTAssertFalse(nav.isLoadingAddress)
        XCTAssertEqual(
            nav.finished(id: 1, page("https://example.com/")),
            .own
        )
    }

    func testAnUntrustedOutsideNavigationNeverFinishesAsInside() {
        let nav = Navigation(addressHost: "example.com", hosts: [])
        XCTAssertEqual(beginOwn(nav, "https://example.com/", id: 1), .load(url("https://example.com/")))
        XCTAssertEqual(nav.failed(id: 1), .error)
        XCTAssertEqual(
            request(nav, "https://evil.example/", kind: .other),
            .cancel
        )
        XCTAssertEqual(nav.commit(id: 2, page("https://evil.example/")), .none)
        XCTAssertEqual(
            nav.finished(id: 2, page("https://evil.example/")),
            .none
        )
        XCTAssertFalse(nav.isLoadingAddress)
    }

    func testAFinishedAddressLoadJoinsTheHostItEndedOn() {
        let nav = Navigation(addressHost: "example.com", hosts: [])
        XCTAssertEqual(beginOwn(nav, "https://example.com/", id: 1), .load(url("https://example.com/")))
        XCTAssertEqual(request(nav, "https://hop.example/", kind: .other), .allow)
        XCTAssertTrue(nav.redirected(id: 1))
        XCTAssertEqual(
            nav.finished(id: 1, page("https://hop.example/")),
            .own
        )
        XCTAssertEqual(follow(nav, "https://hop.example/"), .allow)
    }

    func testAnErrorAfterTheAddressCommittedKeepsTheHost() {
        let nav = Navigation(addressHost: "example.com", hosts: [])
        XCTAssertEqual(beginOwn(nav, "https://example.com/", id: 1), .load(url("https://example.com/")))
        XCTAssertEqual(request(nav, "https://hop.example/", kind: .other), .allow)
        XCTAssertTrue(nav.redirected(id: 1))
        XCTAssertEqual(nav.commit(id: 1, page("https://hop.example/")), .own)
        XCTAssertEqual(nav.failed(id: 1), .error)
        XCTAssertEqual(follow(nav, "https://hop.example/"), .allow)
    }

    func testNewWindowInsideLoadsInMainFrameAndKeepsItsLink() {
        let nav = Navigation(addressHost: "example.com", hosts: [])
        shown(nav, "https://example.com/", id: 1)
        let opened = request(nav, "https://example.com/next", frame: .newWindow, kind: .link)
        XCTAssertEqual(opened, .load)
        // The replacement main-frame load is issued by the view and asked again as WebKit's .other.
        XCTAssertEqual(nav.loaded(id: 2), .none)
        XCTAssertEqual(request(nav, "https://example.com/next", kind: .other), .allow)
        XCTAssertEqual(started(nav, id: 2, "https://example.com/next"), .none)
        let redirect = request(nav, "https://outside.example/", kind: .other)
        XCTAssertEqual(redirect, .open)
    }

    func testAnOutsideNewWindowLinkOpensInTheBrowser() {
        let nav = Navigation(addressHost: "example.com", hosts: [])
        shown(nav, "https://example.com/", id: 1)
        let opened = request(nav, "https://outside.example/", frame: .newWindow, kind: .link)
        XCTAssertEqual(opened, .open)
    }

    func testAScriptedOutsideNewWindowIsCancelled() {
        let nav = Navigation(addressHost: "example.com", hosts: [])
        shown(nav, "https://example.com/", id: 1)
        let opened = request(nav, "https://outside.example/", frame: .newWindow, kind: .other)
        XCTAssertEqual(opened, .cancel)
    }
}
