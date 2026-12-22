import UIKit

/// A group of optional screens an app links, named by `FerruxApp.modules`.
@MainActor
public protocol Module {
    /// Adds this module's pieces to `registry`.
    static func register(in registry: Registry)
}

/// The screen a module shows for a request, or `nil` when it has none.
package typealias AskHandler = @MainActor (AskRequest) -> AskScreen?

/// An alternative control for an action, when the system requires one.
package typealias AskControl = @MainActor (AskRequest, @escaping @MainActor () -> Void) -> UIControl?

/// What the renderer can show: the core's UIKit screens, then each module's.
@MainActor
public final class Registry {
    private var asks: [AskHandler] = []
    private var controls: [AskControl] = []

    init(modules: [any Module.Type]) {
        register(uikitAsk)
        for module in modules { module.register(in: self) }
    }

    /// Adds the system screens of one framework family.
    package func register(_ screen: @escaping AskHandler) {
        asks.append(screen)
    }

    /// Adds an alternative control for an action.
    package func register(control: @escaping AskControl) {
        controls.append(control)
    }

    func screen(for request: AskRequest) -> AskScreen? {
        for handler in asks {
            if let screen = handler(request) { return screen }
        }
        return nil
    }

    func control(for request: AskRequest, run: @escaping @MainActor () -> Void) -> UIControl? {
        for handler in controls {
            if let control = handler(request, run) { return control }
        }
        return nil
    }
}
