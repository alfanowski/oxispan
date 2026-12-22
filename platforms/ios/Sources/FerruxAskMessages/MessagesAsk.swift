import Ferrux
import MessageUI
import UIKit

/// Registers the system mail and message composers.
@MainActor
public enum AskMessages {
    public static func install() {
        let presenter = MessagesPresenter()
        AskRegistry.register(.composeMail, presenter)
        AskRegistry.register(.composeMessage, presenter)
    }
}

@MainActor
private final class MessagesPresenter: AskPresenting {
    func present(
        _ request: AskRequest,
        from controller: UIViewController,
        source _: (any UIPopoverPresentationControllerSourceItem)?,
        answer: @escaping @MainActor (AskAnswer) -> Void
    ) {
        let session = AskSession(request, source: nil, answer: answer)
        let coordinator = MessagesCoordinator(session: session)
        switch request {
        case let .composeMail(to, subject, body):
            guard MFMailComposeViewController.canSendMail() else {
                session.send(.refused(.unavailable))
                return
            }
            let composer = MFMailComposeViewController()
            composer.mailComposeDelegate = coordinator
            composer.setToRecipients(to)
            if let subject { composer.setSubject(subject) }
            if let body { composer.setMessageBody(body, isHTML: false) }
            AskHold.keep(coordinator, on: composer)
            controller.present(composer, animated: true)
        case let .composeMessage(to, body):
            guard MFMessageComposeViewController.canSendText() else {
                session.send(.refused(.unavailable))
                return
            }
            let composer = MFMessageComposeViewController()
            composer.messageComposeDelegate = coordinator
            composer.recipients = to
            if let body { composer.body = body }
            AskHold.keep(coordinator, on: composer)
            controller.present(composer, animated: true)
        default:
            session.send(.refused(.unavailable))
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
