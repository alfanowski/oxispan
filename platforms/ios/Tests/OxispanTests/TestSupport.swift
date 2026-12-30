import UIKit
import XCTest
@testable import Oxispan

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

/// A state where every property already has another value than its default.
func fullProps() -> Props {
    var props = Props()
    props.title = "Title"
    props.detail = "Detail"
    props.symbol = .favorite
    props.role = .destructive
    props.enabled = false
    props.opens = true
    props.purpose = .email
    props.text = "typed"
    props.on = true
    props.options = ["One", "Two"]
    props.selected = 1
    props.moment = .date(year: 2028, month: 2, day: 29)
    props.range = -1...2
    props.step = 0.5
    props.amount = 0.5
    props.source = .url("https://example.com/a.png")
    props.badge = 7
    props.refreshing = true
    props.tip = "Tip"
    props.span = Span(from: -0.5, to: 0.5)
    props.period = Period(
        from: Day(year: 2026, month: 12, day: 31),
        to: Day(year: 2027, month: 1, day: 1)
    )
    props.marked = [Day(year: 2026, month: 12, day: 31)]
    props.color = Color(red: 0, green: 128, blue: 255)
    props.font = "Georgia"
    props.chosen = [0, 2]
    props.tokens = ["draft", "è"]
    props.request = .currentLocation
    props.address = "https://example.com/notes"
    props.hosts = ["example.com"]
    props.persistent = true
    props.playing = true
    props.coordinate = Coordinate(latitude: 45.0703, longitude: 7.6869)!
    props.drawing = Data([0, 1, 2, 3])
    props.component = "SeatingPlan"
    props.data = .list([.flag(true), .text("a")])
    return props
}

/// Returns one field to what `Props()` says before the property is set.
func reset(_ props: inout Props, _ key: PropKey) {
    let blank = Props()
    switch key {
    case .title: props.title = blank.title
    case .detail: props.detail = blank.detail
    case .symbol: props.symbol = blank.symbol
    case .role: props.role = blank.role
    case .enabled: props.enabled = blank.enabled
    case .opens: props.opens = blank.opens
    case .purpose: props.purpose = blank.purpose
    case .text: props.text = blank.text
    case .on: props.on = blank.on
    case .options: props.options = blank.options
    case .selected: props.selected = blank.selected
    case .moment: props.moment = blank.moment
    case .range:
        props.range = blank.range
        props.step = blank.step
    case .amount: props.amount = blank.amount
    case .source: props.source = blank.source
    case .badge: props.badge = blank.badge
    case .refreshing: props.refreshing = blank.refreshing
    case .tip: props.tip = blank.tip
    case .span: props.span = blank.span
    case .period: props.period = blank.period
    case .marked: props.marked = blank.marked
    case .color: props.color = blank.color
    case .font: props.font = blank.font
    case .chosen: props.chosen = blank.chosen
    case .tokens: props.tokens = blank.tokens
    case .request: props.request = blank.request
    case .address: props.address = blank.address
    case .hosts: props.hosts = blank.hosts
    case .persistent: props.persistent = blank.persistent
    case .playing: props.playing = blank.playing
    case .coordinate: props.coordinate = blank.coordinate
    case .drawing: props.drawing = blank.drawing
    case .component: props.component = blank.component
    case .data: props.data = blank.data
    }
}

func cleared(_ full: Props, _ key: PropKey) -> Props {
    var props = full
    reset(&props, key)
    return props
}

func apply(_ op: Op, to props: inout Props) {
    switch op {
    case .set(_, _, let change), .clear(_, _, let change):
        change(&props)
    case .write(_, let text, _):
        props.text = text
    case .drawing(_, let data, _):
        props.drawing = data
    case .create, .place, .remove:
        XCTFail("not a property op")
    }
}
