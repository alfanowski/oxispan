import UIKit

/// A group of optional screens and views an app links, named by `FerruxApp.modules`.
@MainActor
public protocol Module {
    /// Adds this module's pieces to `registry`.
    static func register(in registry: Registry)
}

/// What the renderer can show: the core's UIKit screens, then each module's.
@MainActor
public final class Registry {
    private var asks: [any AskPresenting] = []
    private var views: [Kind: @MainActor () -> UIView] = [:]

    init(modules: [any Module.Type]) {
        register(UIKitAsk())
        for module in modules { module.register(in: self) }
    }

    /// Adds the system screens of one framework family.
    public func register(_ ask: any AskPresenting) {
        asks.append(ask)
    }

    /// Adds the view an optional framework draws for `kind`.
    public func register(_ kind: Kind, view: @escaping @MainActor () -> UIView) {
        views[kind] = view
    }

    /// The view registered for `kind`, if its framework is linked.
    public func view(for kind: Kind) -> (@MainActor () -> UIView)? {
        views[kind]
    }

    func screen(for request: AskRequest) -> AskScreen? {
        for ask in asks {
            if let screen = ask.screen(for: request) { return screen }
        }
        return nil
    }

    func control(for request: AskRequest, run: @escaping @MainActor () -> Void) -> UIControl? {
        for ask in asks {
            if let control = ask.control(for: request, run: run) { return control }
        }
        return nil
    }
}
