import Ferrux
import PassKit
import UIKit

/// Registers the wallet pass screen.
@MainActor
public enum AskPasses: Module {
    public static func register(in registry: Registry) {
        registry.register(PassesPresenter())
    }
}

@MainActor
private final class PassesPresenter: AskPresenting {
    func screen(for request: AskRequest) -> AskScreen? {
        guard case let .addPass(file) = request else { return nil }
        return { session, controller in
            guard let data = try? Data(contentsOf: file.url),
                  let pass = try? PKPass(data: data),
                  let passes = PKAddPassesViewController(pass: pass)
            else {
                session.send(.refused(.failed))
                return
            }
            let coordinator = AddPassCoordinator(session: session)
            passes.delegate = coordinator
            session.hold(coordinator)
            session.present(passes, from: controller)
        }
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
