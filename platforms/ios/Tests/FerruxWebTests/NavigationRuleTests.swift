import XCTest
import FerruxWeb

final class NavigationRuleTests: XCTestCase {
    func testNavigationRule() {
        let cases: [(
            name: String,
            address: String?,
            hosts: [String],
            url: String?,
            frame: WebFrame,
            isLink: Bool,
            expected: WebDecision
        )] = [
            (
                "the first load of the address host stays inside",
                "https://example.com",
                [],
                "https://example.com/",
                .main,
                false,
                .allow
            ),
            (
                "an additional host stays inside",
                "https://example.com",
                ["docs.example.com"],
                "https://docs.example.com/a",
                .main,
                false,
                .allow
            ),
            (
                "a sub-frame of an outside host stays inside",
                "https://example.com",
                [],
                "https://ads.example/banner",
                .subframe,
                true,
                .allow
            ),
            (
                "an outside link in the main frame opens in the browser",
                "https://example.com",
                [],
                "https://other.example/a",
                .main,
                true,
                .openInBrowser
            ),
            (
                "an outside http link too",
                "https://example.com",
                [],
                "http://other.example/a",
                .main,
                true,
                .openInBrowser
            ),
            (
                "a scripted outside navigation is cancelled",
                "https://example.com",
                [],
                "https://other.example/a",
                .main,
                false,
                .cancel
            ),
            (
                "an outside link with another scheme is cancelled",
                "https://example.com",
                [],
                "mailto:a@example.com",
                .main,
                true,
                .cancel
            ),
            (
                "inside in a new window loads in the main frame",
                "https://example.com",
                [],
                "https://example.com/page",
                .newWindow,
                true,
                .loadInMainFrame
            ),
            (
                "an outside link in a new window opens in the browser",
                "https://example.com",
                [],
                "https://other.example/",
                .newWindow,
                true,
                .openInBrowser
            ),
            (
                "a scripted outside new window is cancelled",
                "https://example.com",
                [],
                "https://other.example/",
                .newWindow,
                false,
                .cancel
            ),
            (
                "a redirect of a followed outside link opens in the browser",
                "https://example.com",
                [],
                "https://other.example/",
                .main,
                true,
                .openInBrowser
            ),
            (
                "a redirect of a scripted navigation is cancelled",
                "https://example.com",
                [],
                "https://other.example/",
                .main,
                false,
                .cancel
            ),
            (
                "a missing address is cancelled",
                "https://example.com",
                [],
                nil,
                .main,
                true,
                .cancel
            ),
            (
                "an http address without a host is cancelled",
                "https://example.com",
                [],
                "http:///path",
                .main,
                true,
                .cancel
            ),
            (
                "a sub-frame with another scheme stays inside",
                "https://example.com",
                [],
                "about:blank",
                .subframe,
                false,
                .allow
            ),
            (
                "host names are compared without case",
                "https://Example.COM",
                [],
                "https://example.com/",
                .main,
                false,
                .allow
            ),
        ]
        for c in cases {
            var rule = WebNavigationRule(
                address: c.address.flatMap { URL(string: $0) },
                hosts: c.hosts
            )
            let decision = rule.decide(
                url: c.url.flatMap { URL(string: $0) },
                frame: c.frame,
                isLink: c.isLink
            )
            XCTAssertEqual(decision, c.expected, c.name)
        }
    }

    func testAddressRedirects() {
        enum Step {
            case begin
            case settle
            case decide(String, isLink: Bool, WebDecision)
        }

        let cases: [(
            name: String,
            address: String,
            hosts: [String],
            steps: [Step]
        )] = [
            (
                "a redirect of the address joins the host it ends on",
                "https://example.com",
                [],
                [
                    .begin,
                    .decide("https://www.example.com/", isLink: false, .allow),
                    .settle,
                    .decide("https://www.example.com/next", isLink: true, .allow),
                ]
            ),
            (
                "a redirect chain stays inside",
                "https://example.com",
                [],
                [
                    .begin,
                    .decide("https://example.net/", isLink: false, .allow),
                    .decide("https://www.example.com/", isLink: false, .allow),
                    .settle,
                    .decide("https://www.example.com/page", isLink: false, .allow),
                ]
            ),
            (
                "a redirect to another scheme is cancelled",
                "https://example.com",
                [],
                [
                    .begin,
                    .decide("ftp://example.com/file", isLink: false, .cancel),
                ]
            ),
            (
                "an intermediate redirect host does not stay inside",
                "https://example.com",
                [],
                [
                    .begin,
                    .decide("https://hop.example/", isLink: false, .allow),
                    .decide("https://final.example/", isLink: false, .allow),
                    .settle,
                    .decide("https://hop.example/next", isLink: true, .openInBrowser),
                    .decide("https://final.example/next", isLink: true, .allow),
                ]
            ),
            (
                "an outside link followed during the address load opens in the browser",
                "https://example.com",
                [],
                [
                    .begin,
                    .decide("https://other.example/", isLink: true, .openInBrowser),
                ]
            ),
            (
                "an outside script after the address load is cancelled",
                "https://example.com",
                [],
                [
                    .begin,
                    .settle,
                    .decide("https://other.example/", isLink: false, .cancel),
                ]
            ),
        ]
        for c in cases {
            var rule = WebNavigationRule(
                address: URL(string: c.address),
                hosts: c.hosts
            )
            for step in c.steps {
                switch step {
                case .begin:
                    rule.loadAddress()
                case .settle:
                    rule.settle()
                case .decide(let url, let isLink, let expected):
                    let decision = rule.decide(
                        url: URL(string: url),
                        frame: .main,
                        isLink: isLink
                    )
                    XCTAssertEqual(decision, expected, c.name)
                }
            }
        }
    }

    func testHostsChangeWhileLoading() {
        var rule = WebNavigationRule(address: URL(string: "https://example.com"), hosts: [])
        XCTAssertFalse(rule.isLoadingAddress)
        rule.loadAddress()
        XCTAssertTrue(rule.isLoadingAddress)
        rule.setHosts(["docs.example.com"])
        XCTAssertTrue(rule.isLoadingAddress)
        XCTAssertEqual(
            rule.decide(url: URL(string: "https://redirect.example/"), frame: .main, isLink: false),
            .allow
        )
        rule.settle()
        XCTAssertFalse(rule.isLoadingAddress)
        XCTAssertEqual(
            rule.decide(url: URL(string: "https://redirect.example/next"), frame: .main, isLink: true),
            .allow
        )
        XCTAssertEqual(
            rule.decide(url: URL(string: "https://other.example/"), frame: .main, isLink: false),
            .cancel
        )
        XCTAssertEqual(
            rule.decide(url: URL(string: "https://docs.example.com/a"), frame: .main, isLink: true),
            .allow
        )
    }

    func testAddressTrustEndsAtCommit() {
        var rule = WebNavigationRule(address: URL(string: "https://example.com"), hosts: [])
        rule.loadAddress()
        XCTAssertEqual(
            rule.decide(url: URL(string: "https://redirect.example/"), frame: .main, isLink: false),
            .allow
        )
        rule.settle()
        XCTAssertFalse(rule.isLoadingAddress)
        XCTAssertEqual(
            rule.decide(url: URL(string: "https://other.example/"), frame: .main, isLink: false),
            .cancel
        )
        XCTAssertEqual(
            rule.decide(url: URL(string: "https://redirect.example/next"), frame: .main, isLink: false),
            .allow
        )
    }

    func testAddressLoadLeftBeforeCommitDoesNotJoinItsHost() {
        var rule = WebNavigationRule(address: URL(string: "https://example.com"), hosts: [])
        rule.loadAddress()
        XCTAssertEqual(
            rule.decide(url: URL(string: "https://redirect.example/"), frame: .main, isLink: false),
            .allow
        )
        rule.abandon()
        XCTAssertFalse(rule.isLoadingAddress)
        XCTAssertEqual(
            rule.decide(url: URL(string: "https://redirect.example/next"), frame: .main, isLink: true),
            .openInBrowser
        )
    }

    func testNewAddressForgetsTheHostTheOldOneReached() {
        var rule = WebNavigationRule(address: URL(string: "https://example.com"), hosts: [])
        rule.loadAddress()
        XCTAssertEqual(
            rule.decide(url: URL(string: "https://redirect.example/"), frame: .main, isLink: false),
            .allow
        )
        rule.settle()
        rule.setAddress(URL(string: "https://example.org"))
        XCTAssertEqual(
            rule.decide(url: URL(string: "https://redirect.example/"), frame: .main, isLink: true),
            .openInBrowser
        )
        XCTAssertEqual(
            rule.decide(url: URL(string: "https://example.org/"), frame: .main, isLink: false),
            .allow
        )
    }
}
