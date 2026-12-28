import UIKit

/// `Tabs`: one stack per destination.
final class TabsController: UITabBarController, UITabBarControllerDelegate, Owner {
    private let node: Node
    private unowned let renderer: Renderer

    init(_ node: Node, renderer: Renderer) {
        (self.node, self.renderer) = (node, renderer)
        super.init(nibName: nil, bundle: nil)
        node.owner = self
        delegate = self
        viewControllers = node.children.map(renderer.controller)
        select()
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError() }

    // The tabs are fixed when the app starts, so only the choice can change.
    func update(_ changes: Changes) { select() }

    private func select() {
        if let index = node.props.selected, index != selectedIndex { selectedIndex = index }
    }

    func tabBarController(_ controller: UITabBarController, didSelect _: UIViewController) {
        guard selectedIndex != node.props.selected else { return }
        node.props.selected = selectedIndex
        renderer.send(.selected(node.id, selectedIndex))
    }
}
