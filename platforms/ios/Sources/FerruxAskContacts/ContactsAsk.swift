import Contacts
import ContactsUI
import Ferrux
import UIKit

/// Registers the contact picker and contact card.
@MainActor
public enum AskContacts: Module {
    public static func register(in registry: Registry) {
        registry.register { request in
            switch request {
            case .pickContact:
                return { session, controller in
                    let picker = CNContactPickerViewController()
                    let coordinator = PickerCoordinator(session: session)
                    picker.delegate = coordinator
                    session.present(picker, from: controller)
                }
            case let .showContact(contact):
                return { session, controller in
                    guard AskUsage.allowed("NSContactsUsageDescription") else {
                        session.send(.refused(.unavailable))
                        return
                    }
                    Task { @MainActor in
                        let store = CNContactStore()
                        let granted: Bool
                        switch CNContactStore.authorizationStatus(for: .contacts) {
                        case .authorized, .limited:
                            granted = true
                        case .notDetermined:
                            granted = (try? await store.requestAccess(for: .contacts)) ?? false
                        default:
                            granted = false
                        }
                        guard !session.isFinished else { return }
                        guard granted else {
                            session.send(.refused(.denied))
                            return
                        }
                        let card: CNContact
                        do {
                            card = try store.unifiedContact(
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
                        session.present(nav, from: controller)
                    }
                }
            default:
                return nil
            }
        }
    }
}

@MainActor
private final class PickerCoordinator: NSObject, @MainActor CNContactPickerDelegate {

    private let session: AskSession

    init(session: AskSession) {
        self.session = session
        super.init()
        session.hold(self)
    }
    func contactPicker(_ controller: CNContactPickerViewController, didSelect contact: CNContact) {
        let formatted = CNContactFormatter.string(from: contact, style: .fullName)?
            .trimmingCharacters(in: .whitespacesAndNewlines)
        let name = formatted?.isEmpty == false ? formatted! : contact.identifier
        let phoneNumbers = contact.phoneNumbers
            .map { $0.value.stringValue }
            .filter { !$0.isEmpty }
        let addresses = contact.postalAddresses
            .map { CNPostalAddressFormatter.string(from: $0.value, style: .mailingAddress) }
            .filter { !$0.isEmpty }
        session.finish(controller, .contact(AskContact(
            identifier: contact.identifier,
            name: name,
            phoneNumbers: phoneNumbers,
            addresses: addresses
        )))
    }

    func contactPickerDidCancel(_ controller: CNContactPickerViewController) {
        session.finish(controller, .cancelled)
    }
}


@MainActor
private final class CardCoordinator: NSObject, @MainActor CNContactViewControllerDelegate {

    private let session: AskSession

    init(session: AskSession) {
        self.session = session
        super.init()
        session.hold(self)
    }
    func contactViewController(_ controller: CNContactViewController, didCompleteWith _: CNContact?) {
        session.finish(controller, .nothing)
    }
}

