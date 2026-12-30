// An app that imports Oxispan needs nothing else.
@_exported import UIKit

/// An app written in Rust with Oxispan. This is all the Swift it needs:
///
/// ```swift
/// import Oxispan
///
/// @main final class NotesApp: OxispanApp {}
/// ```
///
/// With custom components it takes one line more, `drawings`.
open class OxispanApp: UIResponder, UIApplicationDelegate {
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
    private static let keptKey = "kept"
    private static let activityType = "dev.oxispan.kept"
    private var rootWindow: UIWindow?
    private var renderer: Renderer?

    func scene(_ scene: UIScene, willConnectTo _: UISceneSession, options _: UIScene.ConnectionOptions) {
        guard let scene = scene as? UIWindowScene else { return }
        rootWindow = UIWindow(windowScene: scene)
    }

    // Apple says `stateRestorationActivity` may not be immediately available when the scene
    // connects, depending on the app's protection class and the device's lock state. Reading it
    // at the first foreground is an assumption; a locked phone has not been tried.
    func sceneWillEnterForeground(_ scene: UIScene) {
        guard renderer == nil, let rootWindow else { return }
        let app = UIApplication.shared.delegate as? OxispanApp
        renderer = Renderer(
            window: rootWindow,
            modules: app?.modules ?? [],
            drawings: app?.drawings ?? [],
            kept: Self.keptBytes(of: scene.session.stateRestorationActivity)
        )
    }

    func stateRestorationActivity(for scene: UIScene) -> NSUserActivity? {
        Self.restorationActivity(saved: renderer?.save(), keeping: scene.session.stateRestorationActivity)
    }

    /// Keeps the previous activity untouched when there are no bytes, so a nil save
    /// never replaces kept state with an empty one.
    static func restorationActivity(saved bytes: Data?, keeping previous: NSUserActivity?) -> NSUserActivity? {
        guard let bytes else { return previous }
        return restorationActivity(bytes)
    }

    func sceneDidDisconnect(_: UIScene) {
        renderer = nil
        rootWindow = nil
    }

    static func restorationActivity(_ bytes: Data) -> NSUserActivity {
        let activity = NSUserActivity(activityType: activityType)
        activity.userInfo = [keptKey: bytes]
        activity.isEligibleForHandoff = false
        return activity
    }

    static func keptBytes(of activity: NSUserActivity?) -> Data? {
        activity?.userInfo?[keptKey] as? Data
    }
}
