import UIKit
import os

/// Why the system did not do what was asked. Tags match `Refusal` on the wire.
package enum Refusal: UInt8, CaseIterable, Sendable {
    case denied = 0
    case unavailable = 1
    case failed = 2
}

/// A file copy that crossed from the system to the app.
package struct AskFile: Equatable, Sendable {
    package let path: String
    package let contentType: String
    package let name: String

    package init(path: String, contentType: String, name: String) {
        (self.path, self.contentType, self.name) = (path, contentType, name)
    }

    package var url: URL { URL(fileURLWithPath: path) }
}

/// A person picked from contacts.
package struct AskContact: Equatable, Sendable {
    package let identifier: String
    package let name: String
    package let phoneNumbers: [String]
    package let addresses: [String]

    package init(identifier: String, name: String, phoneNumbers: [String], addresses: [String]) {
        (self.identifier, self.name) = (identifier, name)
        (self.phoneNumbers, self.addresses) = (phoneNumbers, addresses)
    }
}

/// A place on the earth.
package struct AskPlace: Equatable, Sendable {
    package let name: String
    package let coordinate: Coordinate

    package init(name: String, coordinate: Coordinate) {
        (self.name, self.coordinate) = (name, coordinate)
    }
}

/// A day and a time of day, with no time zone.
package struct AskDateTime: Equatable, Sendable {
    package let day: Day
    package let time: Time

    package init(day: Day, time: Time) {
        (self.day, self.time) = (day, time)
    }
}

/// What a sign-in gave back.
package struct AskCredential: Equatable, Sendable {
    package let identifier: String
    package let name: String?
    package let email: String?
    package let token: String?
    package let code: String?

    package init(identifier: String, name: String?, email: String?, token: String?, code: String?) {
        (self.identifier, self.name, self.email) = (identifier, name, email)
        (self.token, self.code) = (token, code)
    }
}

/// What an action asks the system to show.
package enum AskRequest: Equatable, Sendable {
    case share(text: String?, address: String?, files: [AskFile])
    case browse(address: String)
    case pickMedia(limit: UInt32)
    case takePhoto
    case pickFile(multiple: Bool)
    case scan
    case composeMail(to: [String], subject: String?, body: String?)
    case composeMessage(to: [String], body: String?)
    case pickContact
    case showContact(AskContact)
    case addEvent(title: String, start: AskDateTime, end: AskDateTime, notes: String?)
    case preview(files: [AskFile])
    case signIn(nonce: String)
    case addPass(AskFile)
    case define(term: String)
    case currentLocation
    case editVideo(AskFile)
    case showPlace(AskPlace)
    case lookAround(AskPlace)
}

/// What came back from a system screen.
package enum AskAnswer: Equatable, Sendable {
    case nothing
    case files([AskFile])
    case contact(AskContact)
    case place(AskPlace)
    case credential(AskCredential)
    case cancelled
    case refused(Refusal)
    case file(AskFile)
}

/// What a module does to present one of its system screens.
package typealias AskScreen = @MainActor (AskSession, UIViewController) -> Void

/// One open system screen, owned by the renderer from the tap to the answer.
@MainActor
package final class AskSession: NSObject, @MainActor UIAdaptivePresentationControllerDelegate {
    package let request: AskRequest
    package let source: (any UIPopoverPresentationControllerSourceItem)?
    private var finish: (@MainActor (AskAnswer) -> Void)?
    private var held: [AnyObject] = []
    private weak var presented: UIViewController?
    private var cancelling = false

    package init(
        _ request: AskRequest,
        source: (any UIPopoverPresentationControllerSourceItem)?,
        finish: @escaping @MainActor (AskAnswer) -> Void
    ) {
        (self.request, self.source, self.finish) = (request, source, finish)
    }

    package var isFinished: Bool { finish == nil }

    /// Keeps a coordinator alive for as long as its screen is up.
    package func hold(_ object: AnyObject) {
        held.append(object)
    }

    /// Shows `screen` over `host`, or refuses when `host` already presents.
    package func present(_ screen: UIViewController, from host: UIViewController) {
        guard !isFinished else { return }
        guard host.presentedViewController == nil else {
            send(.refused(.unavailable))
            return
        }
        guard host.hasWindow, !host.isBeingDismissed else {
            send(.cancelled)
            return
        }
        presented = screen
        host.present(screen, animated: true)
        screen.presentationController?.delegate = self
    }

    /// Whether `host` can still show a screen: the session is open and its page is on screen.
    package func canPresent(from host: UIViewController) -> Bool {
        !isFinished && host.hasWindow && !host.isBeingDismissed
    }

    /// Closes this ask when its node goes away: its screen is dismissed and it answers once.
    package func cancel() {
        guard finish != nil, !cancelling else { return }
        cancelling = true
        if let presented {
            presented.presentationController?.delegate = nil
            afterGone(presented, animated: false) { [self] in send(.cancelled) }
        } else {
            send(.cancelled)
        }
    }

    package func send(_ answer: AskAnswer) {
        guard let finish else {
            AskFiles.discard(answer)
            return
        }
        self.finish = nil
        presented = nil
        finish(answer)
        held.removeAll()
    }

    /// Dismisses `controller` and then answers, so the next request can present.
    package func finish(_ controller: UIViewController, _ answer: AskAnswer) {
        afterGone(controller) { [self] in send(answer) }
    }

    package func presentationControllerDidDismiss(_: UIPresentationController) {
        send(.cancelled)
    }
}

/// Runs `then` once `controller` has left the screen, or at once when it is already gone.
@MainActor
func afterGone(
    _ controller: UIViewController?,
    animated: Bool = true,
    then: @escaping @MainActor () -> Void
) {
    guard let controller else {
        then()
        return
    }
    if controller.isBeingDismissed, let transition = controller.transitionCoordinator {
        // Some system screens close by themselves: asking again may never say it is over.
        // An interactive dismissal can also be abandoned, leaving the screen still presented.
        transition.animate(alongsideTransition: nil) { _ in
            leave(controller, animated: animated, then: then)
        }
    } else {
        leave(controller, animated: animated, then: then)
    }
}

/// Dismisses a still-presented controller before answering, so the next screen can present.
@MainActor
private func leave(_ controller: UIViewController, animated: Bool, then: @escaping @MainActor () -> Void) {
    if controller.presentingViewController != nil, !controller.isBeingDismissed {
        controller.dismiss(animated: animated) { then() }
    } else {
        then()
    }
}

/// The base of a screen's coordinator: the session holds it until it answers.
///
/// Open only because the package's modules extend it: what it does is theirs.
@MainActor
open class AskCoordinator: NSObject {
    package let session: AskSession

    package init(session: AskSession) {
        self.session = session
        super.init()
        session.hold(self)
    }

    /// Dismisses `controller` and then answers.
    package func finish(_ controller: UIViewController, _ answer: AskAnswer) {
        session.finish(controller, answer)
    }
}

/// Checks the usage description before presenting, so a missing one refuses
/// instead of crashing the app. The log names the key and never the request,
/// which can hold a person's data.
@MainActor
package enum AskUsage {
    private static let logger = Logger(subsystem: "dev.oxispan", category: "ask")

    package static func allowed(_ key: String) -> Bool {
        let value = Bundle.main.object(forInfoDictionaryKey: key) as? String
        if let value, !value.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
            return true
        }
        logger.error(
            "Oxispan: a system screen needs \(key, privacy: .public) in Info.plist; answering Refused(Unavailable)."
        )
        return false
    }
}

private extension UIViewController {
    /// Whether this controller's view is in a window without loading it.
    var hasWindow: Bool { viewIfLoaded?.window != nil }
}
