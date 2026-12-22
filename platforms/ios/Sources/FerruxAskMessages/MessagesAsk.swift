import Ferrux
import MessageUI
import UIKit

/// Registers the system mail and message composers.
@MainActor
public enum AskMessages: Module {
    public static func register(in registry: Registry) {
        registry.register(MessagesPresenter())
    }
}

@MainActor
private final class MessagesPresenter: AskPresenting {
    func screen(for request: AskRequest) -> AskScreen? {
        switch request {
        case let .composeMail(to, subject, body):
            return { session, controller in
                guard MFMailComposeViewController.canSendMail() else {
                    session.send(.refused(.unavailable))
                    return
                }
                let composer = MFMailComposeViewController()
                let coordinator = MessagesCoordinator(session: session)
                composer.mailComposeDelegate = coordinator
                composer.setToRecipients(to)
                if let subject { composer.setSubject(subject) }
                if let body { composer.setMessageBody(body, isHTML: false) }
                session.hold(coordinator)
                session.present(composer, from: controller)
            }
        case let .composeMessage(to, body):
            return { session, controller in
                guard MFMessageComposeViewController.canSendText() else {
                    session.send(.refused(.unavailable))
                    return
                }
                let composer = MFMessageComposeViewController()
                let coordinator = MessagesCoordinator(session: session)
                composer.messageComposeDelegate = coordinator
                composer.recipients = to
                if let body { composer.body = body }
                session.hold(coordinator)
                session.present(composer, from: controller)
            }
        default:
            return nil
        }
    }
}

@MainActor
private final class MessagesCoordinator: NSObject, @MainActor MFMailComposeViewControllerDelegate, @MainActor MFMessageComposeViewControllerDelegate {
    private let session: AskSession

    init(session: AskSession) {
        self.session = session
    }

    func mailComposeController(
        _ controller: MFMailComposeViewController,
        didFinishWith result: MFMailComposeResult,
        error: (any Error)?
    ) {
        let answer: AskAnswer
        if error != nil {
            answer = .refused(.failed)
        } else if result == .cancelled {
            answer = .cancelled
        } else {
            answer = .nothing
        }
        let session = session
        controller.dismiss(animated: true) { session.send(answer) }
    }

    func messageComposeViewController(
        _ controller: MFMessageComposeViewController,
        didFinishWith result: MessageComposeResult
    ) {
        let answer: AskAnswer
        switch result {
        case .cancelled: answer = .cancelled
        case .sent: answer = .nothing
        case .failed: answer = .refused(.failed)
        @unknown default: answer = .refused(.failed)
        }
        let session = session
        controller.dismiss(animated: true) { session.send(answer) }
    }
}
