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
            let rule = WebNavigationRule(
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
}
