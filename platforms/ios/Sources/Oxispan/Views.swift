import UIKit

/// A view drawn by a framework that only apps using it link.
@MainActor
package protocol ViewContent: AnyObject {
    var view: UIView { get }
    /// Height per width when the content sits in a cell, and none when it
    /// fills a page.
    var ratio: CGFloat? { get }
    /// Applies what the node says now.
    func show()
    /// The host left the window: stop working.
    func pause()
    /// The host came back into the window.
    func resume()
}

@MainActor
extension ViewContent {
    package func pause() {}
    package func resume() {}
}

/// Where a node keeps the view its content made, and the only place that
/// hosts it.
@MainActor
final class ContentHost: UIView {
    private weak var content: (any ViewContent)?
    private var ratio: NSLayoutConstraint?
    private var boxed = false
    private var active: Bool?

    func show(_ content: any ViewContent, boxed: Bool) {
        if self.content !== content {
            clear()
            self.content = content
            self.boxed = boxed
            install(content)
        } else if self.boxed != boxed {
            self.boxed = boxed
            ratio?.isActive = boxed
        }
    }

    /// Detaches the content, so an off-screen one can be made again.
    func clear() {
        guard let content else { return }
        if content.view.superview === self {
            content.pause()
            content.view.removeFromSuperview()
        }
        ratio?.isActive = false
        ratio = nil
        self.content = nil
        active = nil
    }

    private func install(_ content: any ViewContent) {
        let view = content.view
        pin(view)
        if let value = content.ratio {
            let ratio = view.heightAnchor.constraint(equalTo: view.widthAnchor, multiplier: value)
            ratio.priority = .required - 1
            ratio.isActive = boxed
            self.ratio = ratio
        }
        sync()
    }

    override func didMoveToWindow() {
        super.didMoveToWindow()
        sync()
    }

    private func sync() {
        guard let content, content.view.superview === self else { return }
        let active = window != nil
        guard self.active != active else { return }
        self.active = active
        content.view.isHidden = !active
        if active { content.resume() } else { content.pause() }
    }
}

extension Node {
    /// The content of this node, made the first time it is shown.
    func revealedContent() -> any ViewContent {
        if let content {
            content.show()
            return content
        }
        guard let renderer else {
            fatalError("Oxispan: \(kind) is not in a running app")
        }
        let content = renderer.content(for: self)
        self.content = content
        content.show()
        return content
    }
}
