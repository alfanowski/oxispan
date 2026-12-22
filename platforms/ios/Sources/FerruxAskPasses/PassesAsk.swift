import Ferrux
import PassKit
import UIKit

/// Registers Apple Pay and wallet passes.
@MainActor
public enum AskPasses {
    public static func install() {
        let presenter = PassesPresenter()
        AskRegistry.register(.pay, presenter)
        AskRegistry.register(.addPass, presenter)
    }
}

@MainActor
private final class PassesPresenter: AskPresenting {
    func present(
        _ request: AskRequest,
        from controller: UIViewController,
        source _: (any UIPopoverPresentationControllerSourceItem)?,
        answer: @escaping @MainActor (AskAnswer) -> Void
    ) {
        let session = AskSession(request, source: nil, answer: answer)
        switch request {
        case let .pay(merchant, label, amount, currency):
            pay(
                merchant: merchant,
                label: label,
                amount: amount,
                currency: currency,
                session,
                from: controller
            )
        case let .addPass(file):
            addPass(file, session, from: controller)
        default:
            session.send(.refused(.unavailable))
        }
    }

    private func pay(
        merchant: String,
        label: String,
        amount: Double,
        currency: String,
        _ session: AskSession,
        from controller: UIViewController
    ) {
        let networks: [PKPaymentNetwork] = [.visa, .masterCard, .amex, .discover]
        guard PKPaymentAuthorizationViewController.canMakePayments(usingNetworks: networks) else {
            session.send(.refused(.unavailable))
            return
        }
        let request = PKPaymentRequest()
        request.merchantIdentifier = merchant
        request.countryCode = Locale.current.region?.identifier ?? "US"
        request.currencyCode = currency
        request.supportedNetworks = networks
        request.merchantCapabilities = [.threeDSecure, .emv]
        request.paymentSummaryItems = [
            PKPaymentSummaryItem(label: label, amount: NSDecimalNumber(value: amount)),
        ]
        guard let payment = PKPaymentAuthorizationViewController(paymentRequest: request) else {
            session.send(.refused(.unavailable))
            return
        }
        let coordinator = PaymentCoordinator(session: session)
        payment.delegate = coordinator
        AskHold.keep(coordinator, on: payment)
        controller.present(payment, animated: true)
    }

    private func addPass(_ file: AskFile, _ session: AskSession, from controller: UIViewController) {
        guard let data = try? Data(contentsOf: file.url),
              let pass = try? PKPass(data: data),
              let passes = PKAddPassesViewController(pass: pass)
        else {
            session.send(.refused(.failed))
            return
        }
        let coordinator = AddPassCoordinator(session: session)
        passes.delegate = coordinator
        AskHold.keep(coordinator, on: passes)
        controller.present(passes, animated: true)
    }
}

@MainActor
private final class PaymentCoordinator: NSObject, @MainActor PKPaymentAuthorizationViewControllerDelegate {
    private let session: AskSession
    private var authorized = false

    init(session: AskSession) {
        self.session = session
    }

    func paymentAuthorizationViewController(
        _: PKPaymentAuthorizationViewController,
        didAuthorizePayment _: PKPayment,
        handler completion: @escaping @Sendable (PKPaymentAuthorizationResult) -> Void
    ) {
        authorized = true
        completion(PKPaymentAuthorizationResult(status: .success, errors: nil))
    }

    func paymentAuthorizationViewControllerDidFinish(_ controller: PKPaymentAuthorizationViewController) {
        let answer: AskAnswer = authorized ? .nothing : .cancelled
        let session = session
        controller.dismiss(animated: true) { session.send(answer) }
    }
}

@MainActor
private final class AddPassCoordinator: NSObject, @MainActor PKAddPassesViewControllerDelegate {
    private let session: AskSession

    init(session: AskSession) {
        self.session = session
    }

    func addPassesViewControllerDidFinish(_ controller: PKAddPassesViewController) {
        let session = session
        controller.dismiss(animated: true) { session.send(.nothing) }
    }
}
