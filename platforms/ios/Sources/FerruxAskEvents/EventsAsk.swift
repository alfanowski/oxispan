import EventKit
import EventKitUI
import Ferrux
import UIKit

/// Registers the system event editor.
@MainActor
public enum AskEvents: Module {
    public static func register(in registry: Registry) {
        registry.register(EventsPresenter())
    }
}

@MainActor
private final class EventsPresenter: AskPresenting {
    func screen(for request: AskRequest) -> AskScreen? {
        guard case let .addEvent(title, start, end, notes) = request else { return nil }
        return { session, controller in
            guard let startDate = Self.date(start), let endDate = Self.date(end) else {
                session.send(.refused(.failed))
                return
            }
            let store = EKEventStore()
            let editor = EKEventEditViewController()
            editor.eventStore = store
            let event = EKEvent(eventStore: store)
            event.title = title
            event.startDate = startDate
            event.endDate = endDate
            event.notes = notes
            editor.event = event
            let coordinator = EventCoordinator(session: session)
            editor.editViewDelegate = coordinator
            session.hold(coordinator)
            session.present(editor, from: controller)
        }
    }

    private static func date(_ when: AskDateTime) -> Date? {
        var calendar = Calendar(identifier: .gregorian)
        calendar.timeZone = .current
        return calendar.date(from: DateComponents(
            year: when.year, month: when.month, day: when.day,
            hour: when.hour, minute: when.minute
        ))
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
