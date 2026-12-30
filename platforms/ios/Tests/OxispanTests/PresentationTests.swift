import XCTest
import UIKit
@testable import Oxispan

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

    func testAfterGoneDismissesControllerWhoseInteractiveDismissalWasCancelled() {
        let coordinator = TransitionStub()
        coordinator.cancels = true
        let controller = DismissalController()
        controller.coordinator = coordinator

        var runs = 0
        afterGone(controller) {
            runs += 1
            controller.events.append("then")
        }
        XCTAssertEqual(runs, 0)

        // The user lets the swipe go back: the transition ends cancelled, screen still up.
        controller.dismissing = false
        coordinator.finish()

        XCTAssertEqual(controller.dismissals, 1)
        XCTAssertEqual(runs, 1)
        XCTAssertEqual(controller.events, ["dismiss", "then"])
    }
}
