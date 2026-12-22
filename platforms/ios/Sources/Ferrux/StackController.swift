import UIKit

/// `Stack`: pages on top of each other.
final class StackController: UINavigationController, UINavigationControllerDelegate, Owner {
    private let node: Node
    private unowned let renderer: Renderer
    /// The pages given to UIKit, from the first.
    private var shown: [UIViewController] = []
    /// Pages the user has left, until the core removes them.
    private var left: Set<NodeId> = []

    init(_ node: Node, renderer: Renderer) {
        (self.node, self.renderer) = (node, renderer)
        super.init(nibName: nil, bundle: nil)
        node.owner = self
        delegate = self
        navigationBar.prefersLargeTitles = true
        name()
        reconcile()
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError() }

    func update(_ changes: Changes) {
        if changes.said.contains(node.id) { name() }
        if changes.arranged.contains(node.id) { reconcile() }
    }

    /// What it is called as a tab.
    private func name() {
        tabBarItem.title = node.props.title
        tabBarItem.image = node.props.symbol?.image
        tabBarItem.badgeValue = node.props.badgeText
    }

    private func reconcile() {
        // UIKit loses a change made during a transition, so it waits.
        if let transitionCoordinator {
            transitionCoordinator.animate(alongsideTransition: nil) { [weak self] _ in self?.reconcile() }
            return
        }
        let pages = Array(node.children)
        left.formIntersection(pages.map(\.id))
        let wanted = pages.filter { !left.contains($0.id) }
        guard wanted.map(\.id) != shown.compactMap(pageNode).map(\.id) else { return }
        shown = wanted.map { page in
            shown.first { pageNode($0) === page } ?? pageController(page, renderer: renderer)
        }
        for (depth, page) in shown.enumerated() {
            page.navigationItem.largeTitleDisplayMode = depth == 0 ? .always : .never
        }
        setViewControllers(shown, animated: viewIfLoaded?.window != nil)
    }

    /// Called when a transition has ended, not when it starts: a back swipe
    /// that is abandoned half way never gets here with fewer pages.
    func navigationController(_: UINavigationController, didShow _: UIViewController, animated _: Bool) {
        let gone = shown.filter { !viewControllers.contains($0) }
        guard !gone.isEmpty else { return }
        shown.removeAll(where: gone.contains)
        for page in gone.reversed() {
            guard let page = pageNode(page), page.parent === node else { continue }
            left.insert(page.id)
            renderer.send(.left(page.id))
        }
    }

    private func pageNode(_ controller: UIViewController) -> Node? {
        (controller as? any PageScreen)?.node
    }
}
