import ObjectiveC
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

    public init(identifier: String, name: String) {
        (self.identifier, self.name) = (identifier, name)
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

/// What a sign-in gave back.
public struct AskCredential: Equatable, Sendable {
    public let identifier: String
    public let name: String?
    public let email: String?
    public let token: String?

    public init(identifier: String, name: String?, email: String?, token: String?) {
        (self.identifier, self.name, self.email, self.token) = (identifier, name, email, token)
    }
}

/// The request tags on the wire, in `crates/protocol/src/ask.rs` order.
public enum AskKind: UInt8, Sendable {
    case share = 0
    case browse
    case pickMedia
    case takePhoto
    case pickFile
    case scan
    case composeMail
    case composeMessage
    case pickContact
    case showContact
    case addEvent
    case preview
    case signIn
    case pay
    case addPass
    case define
    case currentLocation
    case editVideo
    case showPlace
    case lookAround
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
    case addEvent
    case preview(files: [AskFile])
    case signIn
    case pay(merchant: String, label: String, amount: Double, currency: String)
    case addPass(AskFile)
    case define(term: String)
    case currentLocation
    case editVideo(AskFile)
    case showPlace(AskPlace)
    case lookAround(AskPlace)

    public var kind: AskKind {
        switch self {
        case .share: .share
        case .browse: .browse
        case .pickMedia: .pickMedia
        case .takePhoto: .takePhoto
        case .pickFile: .pickFile
        case .scan: .scan
        case .composeMail: .composeMail
        case .composeMessage: .composeMessage
        case .pickContact: .pickContact
        case .showContact: .showContact
        case .addEvent: .addEvent
        case .preview: .preview
        case .signIn: .signIn
        case .pay: .pay
        case .addPass: .addPass
        case .define: .define
        case .currentLocation: .currentLocation
        case .editVideo: .editVideo
        case .showPlace: .showPlace
        case .lookAround: .lookAround
        }
    }
}

/// What came back from a system screen.
public enum AskAnswer: Equatable, Sendable {
    case nothing
    case files([AskFile])
    case contact(AskContact)
    case place(AskPlace)
    case credential(AskCredential)
    case cancelled
    case refused(Refusal)
}

/// Limits shared with the optional presenters.
public enum AskLimits {
    /// The most files one answer may carry.
    public static let files = 32
}

/// The wire bounds, matching `crates/protocol/src/ask.rs`.
enum AskBounds {
    static let files = AskLimits.files
    static let recipients = 32
    static let text = 64 * 1024
    static let short = 1024
    static let path = 4096
    static let type = 255
    static let token = 8192
}

/// A family of system screens, registered by an optional Ferrux product.
@MainActor
public protocol AskPresenting: AnyObject {
    /// Presents the system's screen for `request`, calling `answer` once.
    func present(
        _ request: AskRequest,
        from controller: UIViewController,
        source: (any UIPopoverPresentationControllerSourceItem)?,
        answer: @escaping @MainActor (AskAnswer) -> Void
    )

    /// An alternative control for the action, when the system requires one.
    func control(for request: AskRequest, run: @escaping @MainActor () -> Void) -> UIControl?
}

public extension AskPresenting {
    func control(for _: AskRequest, run _: @escaping @MainActor () -> Void) -> UIControl? { nil }
}

/// Who can present which request. Core knows only this shape.
@MainActor
public enum AskRegistry {
    private static var presenters: [AskKind: any AskPresenting] = [:]

    public static func register(_ kind: AskKind, _ presenter: any AskPresenting) {
        presenters[kind] = presenter
    }

    public static func presenter(for request: AskRequest) -> (any AskPresenting)? {
        presenters[request.kind]
    }

    public static func control(
        for request: AskRequest,
        run: @escaping @MainActor () -> Void
    ) -> UIControl? {
        presenters[request.kind]?.control(for: request, run: run)
    }
}

/// One open system screen, and the one answer it may send.
@MainActor
public final class AskSession {
    public let request: AskRequest
    public let source: (any UIPopoverPresentationControllerSourceItem)?
    private var answer: (@MainActor (AskAnswer) -> Void)?

    public init(
        _ request: AskRequest,
        source: (any UIPopoverPresentationControllerSourceItem)?,
        answer: @escaping @MainActor (AskAnswer) -> Void
    ) {
        (self.request, self.source, self.answer) = (request, source, answer)
    }

    public var isFinished: Bool { answer == nil }

    public func send(_ answer: AskAnswer) {
        guard let finish = self.answer else { return }
        self.answer = nil
        finish(answer)
    }
}

/// Keeps a presenter's coordinator alive for as long as its screen is up.
@MainActor
public enum AskHold {
    private static let key = UnsafeMutablePointer<UInt8>.allocate(capacity: 1)

    public static func keep(_ object: AnyObject, on controller: UIViewController) {
        objc_setAssociatedObject(controller, key, object, .OBJC_ASSOCIATION_RETAIN_NONATOMIC)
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
            "Ferrux: \(String(describing: request.kind), privacy: .public) needs \(key, privacy: .public) in Info.plist; answering Refused(Unavailable)."
        )
        return false
    }
}
