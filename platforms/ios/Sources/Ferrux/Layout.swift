import UIKit

extension UIView {
    /// Pins `view` to the four edges of the receiver, or of its margins, and
    /// returns the constraints so a caller that detaches it can deactivate them.
    @discardableResult
    @MainActor
    package func pin(
        _ view: UIView,
        toMargins: Bool = false,
        bottomPriority: UILayoutPriority = .required
    ) -> [NSLayoutConstraint] {
        view.translatesAutoresizingMaskIntoConstraints = false
        addSubview(view)
        let leading = toMargins ? layoutMarginsGuide.leadingAnchor : leadingAnchor
        let trailing = toMargins ? layoutMarginsGuide.trailingAnchor : trailingAnchor
        let top = toMargins ? layoutMarginsGuide.topAnchor : topAnchor
        let bottom = view.bottomAnchor.constraint(equalTo: toMargins ? layoutMarginsGuide.bottomAnchor : bottomAnchor)
        bottom.priority = bottomPriority
        let constraints = [
            view.leadingAnchor.constraint(equalTo: leading),
            view.trailingAnchor.constraint(equalTo: trailing),
            view.topAnchor.constraint(equalTo: top),
            bottom,
        ]
        NSLayoutConstraint.activate(constraints)
        return constraints
    }
}
