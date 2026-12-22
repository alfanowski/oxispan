import EventKit
import EventKitUI
import Ferrux
import UIKit

/// Registers the system event editor.
@MainActor
public enum AskEvents {
    public static func install() {
        AskRegistry.register(.addEvent, EventsPresenter())
    }
}

@MainActor
private final class EventsPresenter: AskPresenting {
    func present(
        _ request: AskRequest,
        from controller: UIViewController,
        source _: (any UIPopoverPresentationControllerSourceItem)?,
        answer: @escaping @MainActor (AskAnswer) -> Void
    ) {
        let session = AskSession(request, source: nil, answer: answer)
        guard case .addEvent = request else {
            session.send(.refused(.unavailable))
            return
        }
        let store = EKEventStore()
        let editor = EKEventEditViewController()
        editor.eventStore = store
        editor.event = EKEvent(eventStore: store)
        let coordinator = EventCoordinator(session: session)
        editor.editViewDelegate = coordinator
        AskHold.keep(coordinator, on: editor)
        controller.present(editor, animated: true)
    }
}

@MainActor
private final class EventCoordinator: NSObject, @MainActor EKEventEditViewDelegate {
    private let session: AskSession

    init(session: AskSession) {
        self.session = session
    }

    func eventEditViewController(
        _ controller: EKEventEditViewController,
        didCompleteWith action: EKEventEditViewAction
    ) {
        let answer: AskAnswer = action == .saved ? .nothing : .cancelled
        let session = session
        controller.dismiss(animated: true) { session.send(answer) }
    }
}
