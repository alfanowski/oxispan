import Ferrux
import PassKit
import UIKit

/// Registers the wallet pass screen.
@MainActor
public enum AskPasses: Module {
    public static func register(in registry: Registry) {
        registry.register { request in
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
                session.present(passes, from: controller)
            }
        }
    }
}

@MainActor
private final class AddPassCoordinator: NSObject, @MainActor PKAddPassesViewControllerDelegate {

    private let session: AskSession

    init(session: AskSession) {
        self.session = session
        super.init()
        session.hold(self)
    }
    func addPassesViewControllerDidFinish(_ controller: PKAddPassesViewController) {
        session.finish(controller, .nothing)
    }
}

