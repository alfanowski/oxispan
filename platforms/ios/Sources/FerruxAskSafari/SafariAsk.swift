import Ferrux
import SafariServices
import UIKit

/// Registers the system browser.
@MainActor
public enum AskSafari {
    public static func install() {
        AskRegistry.register(.browse, SafariPresenter())
    }
}

@MainActor
private final class SafariPresenter: AskPresenting {
    func present(
        _ request: AskRequest,
        from controller: UIViewController,
        source _: (any UIPopoverPresentationControllerSourceItem)?,
        answer: @escaping @MainActor (AskAnswer) -> Void
    ) {
        let session = AskSession(request, source: nil, answer: answer)
        guard case let .browse(address) = request,
              let url = URL(string: address),
              let scheme = url.scheme?.lowercased(),
              scheme == "http" || scheme == "https"
        else {
            session.send(.refused(.failed))
            return
        }
        let browser = SFSafariViewController(url: url)
        let coordinator = SafariCoordinator(session: session)
        browser.delegate = coordinator
        AskHold.keep(coordinator, on: browser)
        controller.present(browser, animated: true)
        browser.presentationController?.delegate = coordinator
    }
}

@MainActor
private final class SafariCoordinator: NSObject, @MainActor SFSafariViewControllerDelegate, @MainActor UIAdaptivePresentationControllerDelegate {
    private let session: AskSession

    init(session: AskSession) {
        self.session = session
    }

    func safariViewControllerDidFinish(_: SFSafariViewController) {
        session.send(.nothing)
    }

    func presentationControllerDidDismiss(_: UIPresentationController) {
        session.send(.nothing)
    }
}
