// An app that imports Ferrux needs nothing else.
@_exported import UIKit

/// An app written in Rust with Ferrux. This is all the Swift it needs:
///
/// ```swift
/// import Ferrux
///
/// @main final class NotesApp: FerruxApp {}
/// ```
///
/// With custom components it takes one line more, `drawings`.
open class FerruxApp: UIResponder, UIApplicationDelegate {
    /// The optional frameworks this app links and shows.
    open var modules: [any Module.Type] { [] }

    /// What draws the custom components: `Drawings.all`, from the app's bindings.
    open var drawings: [any Drawing.Type] { [] }

    open func application(
        _: UIApplication, configurationForConnecting session: UISceneSession, options _: UIScene.ConnectionOptions
    ) -> UISceneConfiguration {
        let configuration = UISceneConfiguration(name: nil, sessionRole: session.role)
        configuration.delegateClass = Scene.self
        return configuration
    }
}

final class Scene: UIResponder, UIWindowSceneDelegate {
    private var renderer: Renderer?

    func scene(_ scene: UIScene, willConnectTo _: UISceneSession, options _: UIScene.ConnectionOptions) {
        guard let scene = scene as? UIWindowScene else { return }
        let app = UIApplication.shared.delegate as? FerruxApp
        renderer = Renderer(
            window: UIWindow(windowScene: scene),
            modules: app?.modules ?? [],
            drawings: app?.drawings ?? []
        )
    }

    func sceneDidDisconnect(_: UIScene) { renderer = nil }
}
