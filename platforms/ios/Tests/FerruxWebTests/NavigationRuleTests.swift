import XCTest
import FerruxWeb

final class NavigationRuleTests: XCTestCase {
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

    private func shown(
        _ nav: WebNavigation<Int>,
        _ url: String,
        id: Int = 1
    ) {
        let start = beginOwn(nav, url, id: id)
        XCTAssertEqual(start, WebStart(decision: .allow, own: true, ownEnded: false))
        nav.commit(id: id, page(url))
        XCTAssertEqual(
            nav.finished(id: id, page(url)),
            WebFinish(ended: true, own: true)
        )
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
        let nav = WebNavigation<Int>(addressHost: "example.com", hosts: [])
        _ = beginOwn(nav, "https://example.com/", id: 1)
        XCTAssertEqual(
            nav.request(url("https://redirect.example/next"), frame: .main, kind: .other),
            WebRequest(decision: .allow, ownEnded: false)
        )
        // Before the address load commits, a redirect host is not trusted to anyone else.
        let loading = WebNavigation<Int>(addressHost: "example.com", hosts: [])
        _ = beginOwn(loading, "https://example.com/", id: 1)
        _ = loading.request(url("https://redirect.example/next"), frame: .main, kind: .other)
        XCTAssertEqual(follow(loading, "https://redirect.example/next"), .openInBrowser)
        nav.redirected(id: 1)
        let commit = nav.commit(id: 1, page("https://redirect.example/next"))
        XCTAssertEqual(commit, WebCommit(own: true, abandoned: false))
        XCTAssertFalse(nav.isLoadingAddress)
        XCTAssertEqual(follow(nav, "https://redirect.example/next"), .allow)
        XCTAssertEqual(follow(nav, "https://other.example/", kind: .other), .cancel)
    }

    func testAddressLoadLeftBeforeCommitDoesNotJoinItsHost() {
        let nav = WebNavigation<Int>(addressHost: "example.com", hosts: [])
        _ = beginOwn(nav, "https://example.com/", id: 1)
        XCTAssertEqual(
            nav.request(url("https://redirect.example/next"), frame: .main, kind: .other),
            WebRequest(decision: .allow, ownEnded: false)
        )
        // Even a confirmed redirect does not join until the address load commits.
        nav.redirected(id: 1)
        nav.detach()
        XCTAssertFalse(nav.isLoadingAddress)
        XCTAssertEqual(follow(nav, "https://redirect.example/next"), .openInBrowser)
    }

    func testAddressWithTwoRedirects() {
        let nav = WebNavigation<Int>(addressHost: "example.com", hosts: [])
        nav.start(page("https://example.com/"), own: true)
        XCTAssertTrue(nav.isLoadingAddress)
        _ = nav.loaded(id: 1)
        XCTAssertEqual(
            nav.request(url("https://example.com/"), frame: .main, kind: .other),
            WebRequest(decision: .allow, ownEnded: false)
        )
        XCTAssertEqual(
            nav.started(id: 1, page("https://example.com/")),
            WebStart(decision: .allow, own: true, ownEnded: false)
        )
        XCTAssertEqual(
            nav.request(url("https://first.example/"), frame: .main, kind: .other),
            WebRequest(decision: .allow, ownEnded: false)
        )
        // WebKit reports a server redirect with didReceiveServerRedirect, not didStartProvisional.
        nav.redirected(id: 1)
        XCTAssertEqual(
            nav.request(url("https://final.example/"), frame: .main, kind: .other),
            WebRequest(decision: .allow, ownEnded: false)
        )
        nav.redirected(id: 1)
        XCTAssertTrue(nav.isLoadingAddress)
        XCTAssertEqual(
            nav.commit(id: 1, page("https://final.example/")),
            WebCommit(own: true, abandoned: false)
        )
        XCTAssertFalse(nav.isLoadingAddress)
        XCTAssertEqual(
            nav.finished(id: 1, page("https://final.example/")),
            WebFinish(ended: true, own: true)
        )
        XCTAssertEqual(follow(nav, "https://final.example/next"), .allow)
        XCTAssertEqual(follow(nav, "https://first.example/"), .openInBrowser)
        XCTAssertEqual(follow(nav, "https://final.example/"), .allow)
        XCTAssertEqual(follow(nav, "https://example.com/"), .allow)
    }

    func testOldPageScriptBeforeAddressAnswersAndItsRedirect() {
        let nav = WebNavigation<Int>(addressHost: "example.com", hosts: [])
        let started = beginOwn(nav, "https://example.com/", id: 1)
        XCTAssertEqual(started, WebStart(decision: .allow, own: true, ownEnded: false))
        // WebKit cancels the provisional address load before asking about the script's navigation.
        XCTAssertEqual(nav.failed(id: 1), WebError(own: true))
        XCTAssertFalse(nav.isLoadingAddress)
        // The address load already ended at the cancellation, unlike Android where the request reports it.
        let script = nav.request(
            url("https://example.com/scripted"),
            frame: .main,
            kind: .other
        )
        XCTAssertEqual(script, WebRequest(decision: .allow, ownEnded: false))
        XCTAssertEqual(
            nav.started(id: 2, page("https://example.com/scripted")),
            WebStart(decision: .allow, own: false, ownEnded: false)
        )
        let redirect = nav.request(
            url("https://outside.example/"),
            frame: .main,
            kind: .other
        )
        XCTAssertEqual(redirect, WebRequest(decision: .cancel, ownEnded: false))
    }

    func testOldPageScriptToOutsideBeforeAddressAnswersIsCancelled() {
        let nav = WebNavigation<Int>(addressHost: "example.com", hosts: [])
        _ = beginOwn(nav, "https://example.com/", id: 1)
        XCTAssertEqual(nav.failed(id: 1), WebError(own: true))
        let script = nav.request(
            url("https://outside.example/"),
            frame: .main,
            kind: .other
        )
        XCTAssertEqual(script, WebRequest(decision: .cancel, ownEnded: false))
        XCTAssertFalse(nav.isLoadingAddress)
    }

    func testScriptDuringTheLoad() {
        let nav = WebNavigation<Int>(addressHost: "example.com", hosts: [])
        _ = beginOwn(nav, "https://example.com/", id: 1)
        XCTAssertEqual(nav.failed(id: 1), WebError(own: true))
        let script = nav.request(
            url("https://outside.example/"),
            frame: .main,
            kind: .other
        )
        XCTAssertEqual(script, WebRequest(decision: .cancel, ownEnded: false))
        XCTAssertFalse(nav.isLoadingAddress)
        let redirect = nav.request(
            url("https://elsewhere.example/"),
            frame: .main,
            kind: .other
        )
        XCTAssertEqual(redirect, WebRequest(decision: .cancel, ownEnded: false))
    }

    func testScriptInsideDuringTheLoadEndsAddressTrust() {
        let nav = WebNavigation<Int>(addressHost: "example.com", hosts: [])
        _ = beginOwn(nav, "https://example.com/", id: 1)
        XCTAssertEqual(nav.failed(id: 1), WebError(own: true))
        let script = nav.request(
            url("https://example.com/scripted"),
            frame: .main,
            kind: .other
        )
        XCTAssertEqual(script, WebRequest(decision: .allow, ownEnded: false))
        XCTAssertFalse(nav.isLoadingAddress)
        XCTAssertEqual(
            nav.started(id: 2, page("https://example.com/scripted")),
            WebStart(decision: .allow, own: false, ownEnded: false)
        )
        let redirect = nav.request(
            url("https://outside.example/"),
            frame: .main,
            kind: .other
        )
        XCTAssertEqual(redirect, WebRequest(decision: .cancel, ownEnded: false))
    }

    func testFormPostWithoutAnOverrideIsJudgedAtTheStart() {
        let nav = WebNavigation<Int>(addressHost: "example.com", hosts: [])
        _ = beginOwn(nav, "https://example.com/", id: 1)
        let form = nav.started(id: 2, page("https://outside.example/form"))
        XCTAssertEqual(form, WebStart(decision: .cancel, own: false, ownEnded: true))
        XCTAssertFalse(nav.isLoadingAddress)
    }

    func testFormPostIsJudgedAtItsPolicyAction() {
        let nav = WebNavigation<Int>(addressHost: "example.com", hosts: [])
        _ = beginOwn(nav, "https://example.com/", id: 1)
        // WebKit asks the policy delegate for a form POST; its kind is not the pending address load.
        let form = nav.request(
            url("https://outside.example/form"),
            frame: .main,
            kind: .form
        )
        XCTAssertEqual(form, WebRequest(decision: .cancel, ownEnded: true))
        XCTAssertFalse(nav.isLoadingAddress)
    }

    func testFormPostInsideItsRedirectIsCancelled() {
        let nav = WebNavigation<Int>(addressHost: "example.com", hosts: [])
        _ = beginOwn(nav, "https://example.com/", id: 1)
        let form = nav.started(id: 2, page("https://example.com/form"))
        XCTAssertEqual(form, WebStart(decision: .allow, own: false, ownEnded: true))
        XCTAssertFalse(nav.isLoadingAddress)
        let redirect = nav.request(
            url("https://outside.example/"),
            frame: .main,
            kind: .other
        )
        XCTAssertEqual(redirect, WebRequest(decision: .cancel, ownEnded: false))
    }

    func testLinkTappedBeforeTheFirstLoadEnded() {
        let nav = WebNavigation<Int>(addressHost: "example.com", hosts: [])
        _ = beginOwn(nav, "https://example.com/", id: 1)
        let tapped = nav.request(
            url("https://outside.example/"),
            frame: .main,
            kind: .link
        )
        XCTAssertEqual(tapped, WebRequest(decision: .openInBrowser, ownEnded: true))
        XCTAssertFalse(nav.isLoadingAddress)
    }

    func testLinkTappedDuringAddressLoadWebKitCancelsTheAddressFirst() {
        let nav = WebNavigation<Int>(addressHost: "example.com", hosts: [])
        _ = beginOwn(nav, "https://example.com/", id: 1)
        // WebKit reports the cancelled provisional address load before this policy callback.
        XCTAssertEqual(nav.failed(id: 1), WebError(own: true))
        let tapped = nav.request(
            url("https://outside.example/"),
            frame: .main,
            kind: .link
        )
        XCTAssertEqual(tapped, WebRequest(decision: .openInBrowser, ownEnded: false))
        XCTAssertFalse(nav.isLoadingAddress)
    }

    func testInsideLinkTappedBeforeTheFirstLoadEndedKeepsItsLinkNature() {
        let nav = WebNavigation<Int>(addressHost: "example.com", hosts: [])
        _ = beginOwn(nav, "https://example.com/", id: 1)
        let tapped = nav.request(
            url("https://example.com/next"),
            frame: .main,
            kind: .link
        )
        XCTAssertEqual(tapped, WebRequest(decision: .allow, ownEnded: true))
        XCTAssertFalse(nav.isLoadingAddress)
        XCTAssertEqual(
            nav.started(id: 2, page("https://example.com/next")),
            WebStart(decision: .allow, own: false, ownEnded: false)
        )
        // WebKit keeps the navigation type of a redirect.
        let redirect = nav.request(
            url("https://outside.example/"),
            frame: .main,
            kind: .link
        )
        XCTAssertEqual(redirect, WebRequest(decision: .openInBrowser, ownEnded: false))
    }

    func testLinkRedirectKeepsItsLinkNature() {
        let nav = WebNavigation<Int>(addressHost: "example.com", hosts: [])
        shown(nav, "https://example.com/", id: 1)
        XCTAssertEqual(follow(nav, "https://example.com/redirect"), .allow)
        XCTAssertEqual(
            nav.started(id: 2, page("https://example.com/redirect")),
            WebStart(decision: .allow, own: false, ownEnded: false)
        )
        let redirect = nav.request(
            url("https://outside.example/"),
            frame: .main,
            kind: .link
        )
        XCTAssertEqual(redirect, WebRequest(decision: .openInBrowser, ownEnded: false))
    }

    func testFormRedirectToOutsideIsCancelled() {
        let nav = WebNavigation<Int>(addressHost: "example.com", hosts: [])
        shown(nav, "https://example.com/", id: 1)
        XCTAssertEqual(
            nav.request(url("https://example.com/form"), frame: .main, kind: .form),
            WebRequest(decision: .allow, ownEnded: false)
        )
        XCTAssertEqual(
            nav.started(id: 2, page("https://example.com/form")),
            WebStart(decision: .allow, own: false, ownEnded: false)
        )
        let redirect = nav.request(
            url("https://outside.example/"),
            frame: .main,
            kind: .form
        )
        XCTAssertEqual(redirect, WebRequest(decision: .cancel, ownEnded: false))
    }

    func testBackIsAnOrdinaryNonLinkNavigation() {
        let nav = WebNavigation<Int>(addressHost: "example.com", hosts: ["docs.example.com"])
        shown(nav, "https://example.com/", id: 1)
        XCTAssertEqual(follow(nav, "https://docs.example.com/"), .allow)
        XCTAssertEqual(
            nav.started(id: 2, page("https://docs.example.com/")),
            WebStart(decision: .allow, own: false, ownEnded: false)
        )
        nav.commit(id: 2, page("https://docs.example.com/"))
        XCTAssertEqual(
            nav.finished(id: 2, page("https://docs.example.com/")),
            WebFinish(ended: true, own: false)
        )
        let back = nav.request(
            url("https://example.com/"),
            frame: .main,
            kind: .backForward
        )
        XCTAssertEqual(back, WebRequest(decision: .allow, ownEnded: false))
        XCTAssertEqual(
            nav.started(id: 3, page("https://example.com/")),
            WebStart(decision: .allow, own: false, ownEnded: false)
        )
        let redirect = nav.request(
            url("https://outside.example/"),
            frame: .main,
            kind: .other
        )
        XCTAssertEqual(redirect, WebRequest(decision: .cancel, ownEnded: false))
    }

    func testBackDuringAnAddressLoadLeavesThatLoad() {
        let nav = WebNavigation<Int>(addressHost: "example.com", hosts: [])
        _ = beginOwn(nav, "https://example.com/", id: 1)
        let back = nav.started(id: 2, page("https://example.com/previous"))
        XCTAssertEqual(back, WebStart(decision: .allow, own: false, ownEnded: true))
        XCTAssertFalse(nav.isLoadingAddress)
    }

    func testRotationInTheMiddle() {
        let nav = WebNavigation<Int>(addressHost: "example.com", hosts: [])
        _ = beginOwn(nav, "https://example.com/", id: 1)
        XCTAssertEqual(
            nav.request(url("https://hop.example/"), frame: .main, kind: .other),
            WebRequest(decision: .allow, ownEnded: false)
        )
        nav.detach()
        XCTAssertEqual(
            nav.request(url("https://stray.example/"), frame: .main, kind: .other),
            WebRequest(decision: .cancel, ownEnded: false)
        )
        nav.start(page("https://example.com/"), own: true)
        _ = nav.loaded(id: 2)
        XCTAssertEqual(
            nav.request(url("https://example.com/"), frame: .main, kind: .other),
            WebRequest(decision: .allow, ownEnded: false)
        )
        XCTAssertEqual(
            nav.started(id: 2, page("https://example.com/")),
            WebStart(decision: .allow, own: true, ownEnded: false)
        )
        XCTAssertEqual(
            nav.request(url("https://hop.example/"), frame: .main, kind: .other),
            WebRequest(decision: .allow, ownEnded: false)
        )
        nav.redirected(id: 2)
        XCTAssertEqual(
            nav.commit(id: 2, page("https://hop.example/")),
            WebCommit(own: true, abandoned: false)
        )
        XCTAssertFalse(nav.isLoadingAddress)
        XCTAssertEqual(
            nav.finished(id: 2, page("https://hop.example/")),
            WebFinish(ended: true, own: true)
        )
        XCTAssertEqual(follow(nav, "https://hop.example/"), .allow)
    }

    func testCommitThenRedirect() {
        let nav = WebNavigation<Int>(addressHost: "example.com", hosts: [])
        _ = beginOwn(nav, "https://example.com/", id: 1)
        XCTAssertEqual(
            nav.request(url("https://hop.example/"), frame: .main, kind: .other),
            WebRequest(decision: .allow, ownEnded: false)
        )
        nav.redirected(id: 1)
        XCTAssertEqual(
            nav.commit(id: 1, page("https://hop.example/")),
            WebCommit(own: true, abandoned: false)
        )
        XCTAssertFalse(nav.isLoadingAddress)
        let late = nav.request(
            url("https://outside.example/"),
            frame: .main,
            kind: .other
        )
        XCTAssertEqual(late, WebRequest(decision: .cancel, ownEnded: false))
        XCTAssertEqual(
            nav.finished(id: 1, page("https://hop.example/")),
            WebFinish(ended: true, own: true)
        )
    }

    func testRedirectWithoutAPendingNavigationIsJudgedOrdinary() {
        let nav = WebNavigation<Int>(addressHost: "example.com", hosts: [])
        XCTAssertEqual(
            nav.request(url("https://outside.example/"), frame: .main, kind: .other),
            WebRequest(decision: .cancel, ownEnded: false)
        )
        XCTAssertEqual(
            nav.request(url("https://example.com/"), frame: .main, kind: .other),
            WebRequest(decision: .allow, ownEnded: false)
        )
    }

    func testARedirectToAnotherSchemeIsCancelled() {
        let nav = WebNavigation<Int>(addressHost: "example.com", hosts: [])
        _ = beginOwn(nav, "https://example.com/", id: 1)
        let ftp = nav.request(
            url("ftp://example.com/file"),
            frame: .main,
            kind: .other
        )
        XCTAssertEqual(ftp, WebRequest(decision: .cancel, ownEnded: true))
        XCTAssertFalse(nav.isLoadingAddress)
    }

    func testRepeatedStartOfTheAddressRefusesOwnTrust() {
        let nav = WebNavigation<Int>(addressHost: "example.com", hosts: [])
        _ = beginOwn(nav, "https://example.com/", id: 1)
        XCTAssertEqual(
            nav.started(id: 2, page("https://example.com/")),
            WebStart(decision: .allow, own: false, ownEnded: false)
        )
        XCTAssertTrue(nav.isLoadingAddress)
        XCTAssertEqual(
            nav.commit(id: 1, page("https://example.com/")),
            WebCommit(own: true, abandoned: false)
        )
    }

    func testAHostReachedBeforeARotationIsForgotten() {
        let nav = WebNavigation<Int>(addressHost: "example.com", hosts: [])
        _ = beginOwn(nav, "https://example.com/", id: 1)
        _ = nav.request(url("https://hop.example/"), frame: .main, kind: .other)
        nav.redirected(id: 1)
        nav.detach()
        XCTAssertFalse(nav.isLoadingAddress)
        _ = beginOwn(nav, "https://example.com/", id: 2)
        nav.commit(id: 2, page("https://example.com/"))
        XCTAssertEqual(
            nav.finished(id: 2, page("https://example.com/")),
            WebFinish(ended: true, own: true)
        )
        XCTAssertEqual(follow(nav, "https://hop.example/"), .openInBrowser)
    }

    func testARotationResumesWhereTheRedirectLed() {
        let nav = WebNavigation<Int>(addressHost: "example.com", hosts: [])
        _ = beginOwn(nav, "https://hop.example/", id: 1)
        nav.commit(id: 1, page("https://hop.example/"))
        XCTAssertEqual(follow(nav, "https://hop.example/"), .allow)
    }

    func testAFormSentToThePageOfALinkDoesNotInheritTheLink() {
        let nav = WebNavigation<Int>(addressHost: "example.com", hosts: [])
        XCTAssertEqual(follow(nav, "https://example.com/next"), .allow)
        XCTAssertEqual(
            nav.started(id: 1, page("https://example.com/next")),
            WebStart(decision: .allow, own: false, ownEnded: false)
        )
        XCTAssertEqual(
            nav.started(id: 2, page("https://example.com/next")),
            WebStart(decision: .allow, own: false, ownEnded: false)
        )
        XCTAssertEqual(
            follow(nav, "https://outside.example/", kind: .form),
            .cancel
        )
    }

    func testAnErrorOfThePageBeforeDoesNotFailTheAddress() {
        let nav = WebNavigation<Int>(addressHost: "example.com", hosts: [])
        _ = beginOwn(nav, "https://example.com/", id: 1)
        // WebKit identifies the navigation: an error of another navigation is not this address load.
        XCTAssertNil(nav.failed(id: 2))
        XCTAssertTrue(nav.isLoadingAddress)
        XCTAssertEqual(nav.failed(id: 1), WebError(own: true))
        XCTAssertFalse(nav.isLoadingAddress)
    }

    func testAnErrorOnTheAddressKeepsTheHostItEndedOn() {
        let nav = WebNavigation<Int>(addressHost: "example.com", hosts: [])
        _ = beginOwn(nav, "https://example.com/", id: 1)
        _ = nav.request(url("https://hop.example/"), frame: .main, kind: .other)
        XCTAssertEqual(nav.failed(id: 1), WebError(own: true))
        // iOS abandons a pre-commit failure, so the reached host does not join; Android still joins it.
        XCTAssertEqual(follow(nav, "https://hop.example/"), .openInBrowser)
    }

    func testAnErrorFromOutsideDoesNotReplaceAShownPage() {
        let nav = WebNavigation<Int>(addressHost: "example.com", hosts: [])
        shown(nav, "https://example.com/", id: 1)
        // WebKit identifies the navigation: a finished page has no pending error to report.
        XCTAssertNil(nav.failed(id: 1))
        XCTAssertNil(nav.failed(id: 2))
    }

    func testALateCommitOfAnotherPageEndsNothing() {
        let nav = WebNavigation<Int>(addressHost: "example.com", hosts: [])
        _ = beginOwn(nav, "https://example.com/", id: 1)
        // A foreign identity is ignored.
        XCTAssertEqual(
            nav.commit(id: 2, page("https://example.com/")),
            WebCommit(own: false, abandoned: false)
        )
        XCTAssertTrue(nav.isLoadingAddress)
        // The active identity with a mismatched destination abandons the load.
        XCTAssertEqual(
            nav.commit(id: 1, page("https://old.example/")),
            WebCommit(own: false, abandoned: true)
        )
        XCTAssertFalse(nav.isLoadingAddress)
        XCTAssertEqual(
            nav.finished(id: 1, page("https://old.example/")),
            WebFinish(ended: false, own: false, matched: false)
        )
        XCTAssertEqual(
            nav.request(url("https://outside.example/"), frame: .main, kind: .other),
            WebRequest(decision: .cancel, ownEnded: false)
        )
    }

    func testAReloadIsNotTheAddress() {
        let nav = WebNavigation<Int>(addressHost: "example.com", hosts: [])
        _ = beginOwn(nav, "https://example.com/", id: 1)
        nav.start(page("https://example.com/other"), own: false)
        XCTAssertFalse(nav.isLoadingAddress)
        XCTAssertEqual(
            nav.request(url("https://example.com/other"), frame: .main, kind: .reload),
            WebRequest(decision: .allow, ownEnded: false)
        )
        XCTAssertEqual(
            nav.started(id: 2, page("https://example.com/other")),
            WebStart(decision: .allow, own: false, ownEnded: false)
        )
    }

    func testHostsChangeWhileLoading() {
        let nav = WebNavigation<Int>(addressHost: "example.com", hosts: [])
        XCTAssertFalse(nav.isLoadingAddress)
        _ = beginOwn(nav, "https://example.com/", id: 1)
        XCTAssertTrue(nav.isLoadingAddress)
        nav.setHosts(["docs.example.com"])
        XCTAssertTrue(nav.isLoadingAddress)
        XCTAssertEqual(
            nav.request(url("https://redirect.example/"), frame: .main, kind: .other),
            WebRequest(decision: .allow, ownEnded: false)
        )
        nav.redirected(id: 1)
        nav.commit(id: 1, page("https://redirect.example/"))
        XCTAssertFalse(nav.isLoadingAddress)
        XCTAssertEqual(follow(nav, "https://redirect.example/"), .allow)
        XCTAssertEqual(follow(nav, "https://other.example/", kind: .other), .cancel)
        XCTAssertEqual(follow(nav, "https://docs.example.com/"), .allow)
    }

    func testNewAddressForgetsTheHostTheOldOneReached() {
        let nav = WebNavigation<Int>(addressHost: "example.com", hosts: [])
        _ = beginOwn(nav, "https://example.com/", id: 1)
        XCTAssertEqual(
            nav.request(url("https://redirect.example/"), frame: .main, kind: .other),
            WebRequest(decision: .allow, ownEnded: false)
        )
        nav.redirected(id: 1)
        nav.commit(id: 1, page("https://redirect.example/"))
        XCTAssertEqual(
            nav.finished(id: 1, page("https://redirect.example/")),
            WebFinish(ended: true, own: true)
        )
        nav.setAddress("example.org")
        XCTAssertEqual(follow(nav, "https://redirect.example/"), .openInBrowser)
        XCTAssertEqual(
            nav.request(url("https://example.org/"), frame: .main, kind: .other),
            WebRequest(decision: .allow, ownEnded: false)
        )
        nav.start(page("https://example.org/"), own: true)
        nav.setAddress("example.net")
        XCTAssertFalse(nav.isLoadingAddress)
    }

    func testAStaleNavigationCallbackIsIgnored() {
        let nav = WebNavigation<Int>(addressHost: "example.com", hosts: [])
        _ = beginOwn(nav, "https://example.com/", id: 1)
        nav.commit(id: 2, page("https://example.com/"))
        XCTAssertEqual(
            nav.finished(id: 2, page("https://example.com/")),
            WebFinish(ended: false, own: false, matched: false)
        )
        XCTAssertNil(nav.failed(id: 2))
        XCTAssertTrue(nav.isLoadingAddress)
        nav.commit(id: 1, page("https://example.com/"))
        XCTAssertFalse(nav.isLoadingAddress)
        XCTAssertEqual(
            nav.finished(id: 1, page("https://example.com/")),
            WebFinish(ended: true, own: true)
        )
    }

    func testAnUntrustedOutsideNavigationNeverFinishesAsInside() {
        let nav = WebNavigation<Int>(addressHost: "example.com", hosts: [])
        _ = beginOwn(nav, "https://example.com/", id: 1)
        XCTAssertEqual(nav.failed(id: 1), WebError(own: true))
        XCTAssertEqual(
            nav.request(url("https://evil.example/"), frame: .main, kind: .other),
            WebRequest(decision: .cancel, ownEnded: false)
        )
        nav.commit(id: 2, page("https://evil.example/"))
        XCTAssertEqual(
            nav.finished(id: 2, page("https://evil.example/")),
            WebFinish(ended: false, own: false, matched: false)
        )
        XCTAssertFalse(nav.isLoadingAddress)
    }

    func testAFinishedAddressLoadJoinsTheHostItEndedOn() {
        let nav = WebNavigation<Int>(addressHost: "example.com", hosts: [])
        _ = beginOwn(nav, "https://example.com/", id: 1)
        _ = nav.request(url("https://hop.example/"), frame: .main, kind: .other)
        nav.redirected(id: 1)
        XCTAssertEqual(
            nav.finished(id: 1, page("https://hop.example/")),
            WebFinish(ended: true, own: true)
        )
        XCTAssertEqual(follow(nav, "https://hop.example/"), .allow)
    }

    func testAnErrorAfterTheAddressCommittedKeepsTheHost() {
        let nav = WebNavigation<Int>(addressHost: "example.com", hosts: [])
        _ = beginOwn(nav, "https://example.com/", id: 1)
        _ = nav.request(url("https://hop.example/"), frame: .main, kind: .other)
        nav.redirected(id: 1)
        nav.commit(id: 1, page("https://hop.example/"))
        XCTAssertEqual(nav.failed(id: 1), WebError(own: true))
        XCTAssertEqual(follow(nav, "https://hop.example/"), .allow)
    }

    func testNewWindowInsideLoadsInMainFrameAndKeepsItsLink() {
        let nav = WebNavigation<Int>(addressHost: "example.com", hosts: [])
        shown(nav, "https://example.com/", id: 1)
        let opened = nav.request(
            url("https://example.com/next"),
            frame: .newWindow,
            kind: .link
        )
        XCTAssertEqual(opened, WebRequest(decision: .loadInMainFrame, ownEnded: false, affectsMain: false))
        // The replacement main-frame load is started by the app and asked again with WebKit's .other type.
        nav.start(page("https://example.com/next"), own: false)
        _ = nav.loaded(id: 2)
        XCTAssertEqual(
            nav.request(url("https://example.com/next"), frame: .main, kind: .other),
            WebRequest(decision: .allow, ownEnded: false)
        )
        XCTAssertEqual(
            nav.started(id: 2, page("https://example.com/next")),
            WebStart(decision: .allow, own: false, ownEnded: false)
        )
        let redirect = nav.request(
            url("https://outside.example/"),
            frame: .main,
            kind: .other
        )
        XCTAssertEqual(redirect, WebRequest(decision: .openInBrowser, ownEnded: false))
    }

    func testAnOutsideNewWindowLinkOpensInTheBrowser() {
        let nav = WebNavigation<Int>(addressHost: "example.com", hosts: [])
        shown(nav, "https://example.com/", id: 1)
        let opened = nav.request(
            url("https://outside.example/"),
            frame: .newWindow,
            kind: .link
        )
        XCTAssertEqual(opened, WebRequest(decision: .openInBrowser, ownEnded: false, affectsMain: false))
    }

    func testAScriptedOutsideNewWindowIsCancelled() {
        let nav = WebNavigation<Int>(addressHost: "example.com", hosts: [])
        shown(nav, "https://example.com/", id: 1)
        let opened = nav.request(
            url("https://outside.example/"),
            frame: .newWindow,
            kind: .other
        )
        XCTAssertEqual(opened, WebRequest(decision: .cancel, ownEnded: false, affectsMain: false))
    }
}
