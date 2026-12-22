import EventKit
import EventKitUI
import Ferrux
import UIKit

/// Registers the system event editor.
@MainActor
public enum AskEvents: Module {
    public static func register(in registry: Registry) {
        registry.register { request in
            guard case let .addEvent(title, start, end, notes) = request else { return nil }
            return { session, controller in
                guard let startDate = eventDate(start), let endDate = eventDate(end) else {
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
                session.present(editor, from: controller)
            }
        }
    }
}

@MainActor
private func eventDate(_ when: AskDateTime) -> Date? {
    var calendar = Calendar(identifier: .gregorian)
    calendar.timeZone = .current
    return calendar.date(from: DateComponents(
        year: when.day.year, month: when.day.month, day: when.day.day,
        hour: when.time.hour, minute: when.time.minute
    ))
}

@MainActor
private final class EventCoordinator: NSObject, @MainActor EKEventEditViewDelegate {

    private let session: AskSession

    init(session: AskSession) {
        self.session = session
        super.init()
        session.hold(self)
    }
    func eventEditViewController(
        _ controller: EKEventEditViewController,
        didCompleteWith action: EKEventEditViewAction
    ) {
        session.finish(controller, action == .saved ? .nothing : .cancelled)
    }
}

