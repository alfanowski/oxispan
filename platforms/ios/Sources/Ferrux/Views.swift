import UIKit

/// Tells the core what the user did.
package typealias EventSink = @MainActor @Sendable (Event) -> Void

/// A view drawn by a framework that only apps using it link.
@MainActor
package protocol ViewContent: AnyObject {
    var view: UIView { get }
    func show(_ props: Props, _ node: Node, send: @escaping EventSink)
    func pause()
    func resume()
}

/// The cells of the optional frameworks. Each module registers its own.
@MainActor
package enum Views {
    package typealias Make = @MainActor () -> any ViewContent
    private static var makers: [Kind: Make] = [:]

    package static func register(_ kind: Kind, _ make: @escaping Make) {
        makers[kind] = make
    }

    static func make(_ kind: Kind) -> (any ViewContent)? { makers[kind]?() }
}

extension Node {
    /// The controller that shows this node or what holds it.
    package var controller: UIViewController? {
        var node: Node? = self
        while let current = node {
            if let owner = current.owner as? UIViewController { return owner }
            node = current.parent
        }
        return nil
    }
}
