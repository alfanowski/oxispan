import XCTest
import UIKit
@testable import Ferrux

@MainActor
final class PresentationTests: XCTestCase {
    private final class DismissingController: UIViewController {
        var presentedBy: UIViewController? = UIViewController()
        var dismissals = 0

        override var isBeingDismissed: Bool { true }
        override var presentingViewController: UIViewController? { presentedBy }
        override var transitionCoordinator: UIViewControllerTransitionCoordinator? { nil }

        override func dismiss(animated _: Bool, completion _: (() -> Void)? = nil) {
            dismissals += 1
        }
    }

    func testAfterGoneRunsWhenDismissalHasNoCoordinator() {
        let controller = DismissingController()
        var runs = 0
        afterGone(controller) { runs += 1 }
        XCTAssertEqual(runs, 1)
        XCTAssertEqual(controller.dismissals, 0)
    }

    func testAfterGoneRunsWhenControllerIsGone() {
        var runs = 0
        afterGone(nil) { runs += 1 }
        XCTAssertEqual(runs, 1)
    }

    func testAfterGoneRunsAtOnceWhenNotPresented() {
        let controller = UIViewController()
        var runs = 0
        afterGone(controller) { runs += 1 }
        XCTAssertEqual(runs, 1)
    }
}
