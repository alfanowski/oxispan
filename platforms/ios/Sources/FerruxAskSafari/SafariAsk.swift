import Ferrux
import SafariServices
import UIKit

/// Registers the system browser.
@MainActor
public enum AskSafari: Module {
    public static func register(in registry: Registry) {
        registry.register { request in
            guard case let .browse(address) = request else { return nil }
            return { session, controller in
                guard let url = URL(string: address),
                      let scheme = url.scheme?.lowercased(),
                      scheme == "http" || scheme == "https"
                else {
                    session.send(.refused(.failed))
                    return
                }
                let browser = SFSafariViewController(url: url)
                let coordinator = SafariCoordinator(session: session)
                browser.delegate = coordinator
                session.present(browser, from: controller)
            }
        }
    }
}

@MainActor
private final class SafariCoordinator: NSObject, @MainActor SFSafariViewControllerDelegate {

    private let session: AskSession

    init(session: AskSession) {
        self.session = session
        super.init()
        session.hold(self)
    }
    func safariViewControllerDidFinish(_ controller: SFSafariViewController) {
        session.finish(controller, .nothing)
    }
}

