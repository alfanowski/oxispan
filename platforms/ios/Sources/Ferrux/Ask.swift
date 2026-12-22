import UIKit
import os

/// Why the system did not do what was asked. Tags match `Refusal` on the wire.
public enum Refusal: UInt8, Sendable {
    case denied = 0
    case unavailable = 1
    case failed = 2
}

/// A file copy that crossed from the system to the app.
public struct AskFile: Equatable, Sendable {
    public let path: String
    public let contentType: String
    public let name: String

    public init(path: String, contentType: String, name: String) {
        (self.path, self.contentType, self.name) = (path, contentType, name)
    }

    public var url: URL { URL(fileURLWithPath: path) }
}

/// A person picked from contacts.
public struct AskContact: Equatable, Sendable {
    public let identifier: String
    public let name: String
    public let phoneNumbers: [String]
    public let addresses: [String]

    public init(identifier: String, name: String, phoneNumbers: [String], addresses: [String]) {
        (self.identifier, self.name) = (identifier, name)
        (self.phoneNumbers, self.addresses) = (phoneNumbers, addresses)
    }
}

/// A place on the earth.
public struct AskPlace: Equatable, Sendable {
    public let name: String
    public let latitude: Double
    public let longitude: Double

    public init(name: String, latitude: Double, longitude: Double) {
        (self.name, self.latitude, self.longitude) = (name, latitude, longitude)
    }
}

/// A day and a time of day, with no time zone.
public struct AskDateTime: Equatable, Sendable {
    public let year: Int
    public let month: Int
    public let day: Int
    public let hour: Int
    public let minute: Int

    public init(year: Int, month: Int, day: Int, hour: Int, minute: Int) {
        (self.year, self.month, self.day) = (year, month, day)
        (self.hour, self.minute) = (hour, minute)
    }
}

/// What a sign-in gave back.
public struct AskCredential: Equatable, Sendable {
    public let identifier: String
    public let name: String?
    public let email: String?
    public let token: String?
    public let code: String?

    public init(identifier: String, name: String?, email: String?, token: String?, code: String?) {
        (self.identifier, self.name, self.email) = (identifier, name, email)
        (self.token, self.code) = (token, code)
    }
}

/// What an action asks the system to show.
public enum AskRequest: Equatable, Sendable {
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
public enum AskAnswer: Equatable, Sendable {
    case nothing
    case files([AskFile])
    case file(AskFile)
    case contact(AskContact)
    case place(AskPlace)
    case credential(AskCredential)
    case cancelled
    case refused(Refusal)
}

/// What a module does to present one of its system screens.
public typealias AskScreen = @MainActor (AskSession, UIViewController) -> Void

/// A family of system screens, registered into the renderer's registry.
@MainActor
public protocol AskPresenting: AnyObject {
    /// The screen this module shows for `request`, or `nil` when it has none.
    func screen(for request: AskRequest) -> AskScreen?

    /// An alternative control for the action, when the system requires one.
    func control(for request: AskRequest, run: @escaping @MainActor () -> Void) -> UIControl?
}

public extension AskPresenting {
    func control(for _: AskRequest, run _: @escaping @MainActor () -> Void) -> UIControl? { nil }
}

/// One open system screen, owned by the renderer from the tap to the answer.
@MainActor
public final class AskSession: NSObject, @MainActor UIAdaptivePresentationControllerDelegate {
    public let request: AskRequest
    public let source: (any UIPopoverPresentationControllerSourceItem)?
    private var finish: (@MainActor (AskAnswer) -> Void)?
    private var held: [AnyObject] = []

    public init(
        _ request: AskRequest,
        source: (any UIPopoverPresentationControllerSourceItem)?,
        finish: @escaping @MainActor (AskAnswer) -> Void
    ) {
        (self.request, self.source, self.finish) = (request, source, finish)
    }

    public var isFinished: Bool { finish == nil }

    /// Keeps a coordinator alive for as long as its screen is up.
    public func hold(_ object: AnyObject) {
        held.append(object)
    }

    /// Shows `screen` over `host`, or refuses when `host` already presents.
    public func present(_ screen: UIViewController, from host: UIViewController) {
        guard host.presentedViewController == nil else {
            send(.refused(.unavailable))
            return
        }
        host.present(screen, animated: true)
        screen.presentationController?.delegate = self
    }

    public func send(_ answer: AskAnswer) {
        guard let finish else { return }
        self.finish = nil
        finish(answer)
        held.removeAll()
    }

    public func presentationControllerDidDismiss(_: UIPresentationController) {
        send(.cancelled)
    }
}

/// Checks the usage description before presenting, so a missing one refuses
/// instead of crashing the app.
@MainActor
public enum AskUsage {
    private static let logger = Logger(subsystem: "dev.ferrux", category: "ask")

    public static func allowed(_ key: String, for request: AskRequest) -> Bool {
        let value = Bundle.main.object(forInfoDictionaryKey: key) as? String
        if let value, !value.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
            return true
        }
        logger.error(
            "Ferrux: \(String(describing: request), privacy: .public) needs \(key, privacy: .public) in Info.plist; answering Refused(Unavailable)."
        )
        return false
    }
}
