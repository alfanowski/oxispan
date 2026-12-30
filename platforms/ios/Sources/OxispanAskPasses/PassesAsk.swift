import Oxispan
import PassKit
import UIKit

/// Registers the wallet pass screen.
@MainActor
public enum AskPasses: Module {
    public static func register(in registry: Registry) {
        registry.register { request in
            guard case let .addPass(file) = request else { return nil }
            return { session, controller in
                Task { @MainActor in
                    let data = await Task.detached { try? Data(contentsOf: file.url) }.value
                    guard !session.isFinished else { return }
                    guard session.canPresent(from: controller) else {
                        session.send(.cancelled)
                        return
                    }
                    guard let data,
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
}

@MainActor
private final class AddPassCoordinator: AskCoordinator, @MainActor PKAddPassesViewControllerDelegate {
    func addPassesViewControllerDidFinish(_ controller: PKAddPassesViewController) {
        finish(controller, .nothing)
    }
}
