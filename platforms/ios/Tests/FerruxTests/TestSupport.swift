import UIKit

/// A transition whose completion the test releases when the interaction ends.
@MainActor
final class TransitionStub: NSObject, UIViewControllerTransitionCoordinator {
    var cancels = false
    private var completion: ((any UIViewControllerTransitionCoordinatorContext) -> Void)?

    var isAnimated: Bool { false }
    var presentationStyle: UIModalPresentationStyle { .none }
    var initiallyInteractive: Bool { true }
    var isInterruptible: Bool { true }
    var isInteractive: Bool { true }
    var isCancelled: Bool { cancels }
    var transitionDuration: TimeInterval { 0 }
    var percentComplete: CGFloat { 0 }
    var completionVelocity: CGFloat { 0 }
    var completionCurve: UIView.AnimationCurve { .linear }
    var containerView: UIView { UIView() }
    var targetTransform: CGAffineTransform { .identity }

    func viewController(forKey _: UITransitionContextViewControllerKey) -> UIViewController? { nil }
    func view(forKey _: UITransitionContextViewKey) -> UIView? { nil }

    func animate(
        alongsideTransition _: ((any UIViewControllerTransitionCoordinatorContext) -> Void)?,
        completion: ((any UIViewControllerTransitionCoordinatorContext) -> Void)?
    ) -> Bool {
        self.completion = completion
        return true
    }

    func animateAlongsideTransition(
        in _: UIView?,
        animation _: ((any UIViewControllerTransitionCoordinatorContext) -> Void)?,
        completion: ((any UIViewControllerTransitionCoordinatorContext) -> Void)?
    ) -> Bool {
        self.completion = completion
        return true
    }

    func notifyWhenInteractionEnds(_: @escaping (any UIViewControllerTransitionCoordinatorContext) -> Void) {}
    func notifyWhenInteractionChanges(_: @escaping (any UIViewControllerTransitionCoordinatorContext) -> Void) {}

    func finish() {
        let completion = completion
        self.completion = nil
        completion?(self)
    }
}

/// A presented controller under an interactive dismissal the test can cancel or complete.
@MainActor
final class DismissalController: UIViewController {
    var dismissing = true
    var presentedBy: UIViewController? = UIViewController()
    var coordinator: UIViewControllerTransitionCoordinator?
    var dismissals = 0
    var events: [String] = []

    override var isBeingDismissed: Bool { dismissing }
    override var presentingViewController: UIViewController? { presentedBy }
    override var transitionCoordinator: UIViewControllerTransitionCoordinator? { coordinator }

    override func dismiss(animated _: Bool, completion: (() -> Void)? = nil) {
        dismissals += 1
        events.append("dismiss")
        presentedBy = nil
        dismissing = false
        completion?()
    }
}
