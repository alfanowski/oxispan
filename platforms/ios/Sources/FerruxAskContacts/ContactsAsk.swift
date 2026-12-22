import Contacts
import ContactsUI
import Ferrux
import UIKit

/// Registers the contact picker and contact card.
@MainActor
public enum AskContacts {
    public static func install() {
        let presenter = ContactsPresenter()
        AskRegistry.register(.pickContact, presenter)
        AskRegistry.register(.showContact, presenter)
    }
}

@MainActor
private final class ContactsPresenter: AskPresenting {
    func present(
        _ request: AskRequest,
        from controller: UIViewController,
        source _: (any UIPopoverPresentationControllerSourceItem)?,
        answer: @escaping @MainActor (AskAnswer) -> Void
    ) {
        let session = AskSession(request, source: nil, answer: answer)
        switch request {
        case .pickContact:
            let picker = CNContactPickerViewController()
            let coordinator = PickerCoordinator(session: session)
            picker.delegate = coordinator
            AskHold.keep(coordinator, on: picker)
            controller.present(picker, animated: true)
        case let .showContact(contact):
            guard AskUsage.allowed("NSContactsUsageDescription", for: request) else {
                session.send(.refused(.unavailable))
                return
            }
            let card: CNContact
            do {
                card = try CNContactStore().unifiedContact(
                    withIdentifier: contact.identifier,
                    keysToFetch: [CNContactViewController.descriptorForRequiredKeys()]
                )
            } catch {
                session.send(.refused(.failed))
                return
            }
            let view = CNContactViewController(for: card)
            let coordinator = CardCoordinator(session: session)
            view.delegate = coordinator
            let nav = UINavigationController(rootViewController: view)
            AskHold.keep(coordinator, on: nav)
            controller.present(nav, animated: true)
            nav.presentationController?.delegate = coordinator
        default:
            session.send(.refused(.unavailable))
        }
    }
}

@MainActor
private final class PickerCoordinator: NSObject, @MainActor CNContactPickerDelegate {
    private let session: AskSession

    init(session: AskSession) {
        self.session = session
    }

    func contactPicker(_: CNContactPickerViewController, didSelect contact: CNContact) {
        let formatted = CNContactFormatter.string(from: contact, style: .fullName)?
            .trimmingCharacters(in: .whitespacesAndNewlines)
        let name = formatted?.isEmpty == false ? formatted! : contact.identifier
        session.send(.contact(AskContact(identifier: contact.identifier, name: name)))
    }

    func contactPickerDidCancel(_: CNContactPickerViewController) {
        session.send(.cancelled)
    }
}

@MainActor
private final class CardCoordinator: NSObject, @MainActor CNContactViewControllerDelegate, @MainActor UIAdaptivePresentationControllerDelegate {
    private let session: AskSession

    init(session: AskSession) {
        self.session = session
    }

    func contactViewController(_ controller: CNContactViewController, didCompleteWith _: CNContact?) {
        controller.dismiss(animated: true) { [session] in session.send(.nothing) }
    }

    func presentationControllerDidDismiss(_: UIPresentationController) {
        session.send(.nothing)
    }
}
