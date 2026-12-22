import UIKit

/// `Split`: a page, what it opens beside it, and what stands in when nothing is open.
final class SplitController: UISplitViewController, UISplitViewControllerDelegate, UINavigationControllerDelegate, Owner {
    private let node: Node
    private unowned let renderer: Renderer
    private let primary = UINavigationController()
    private let secondary = UINavigationController()
    private var firstPage: PageController?
    private var detailNode: Node?
    private var detail: UIViewController?
    /// The detail page the user went back from, until the core removes it.
    private var left: NodeId?
    private var reconciling = false

    init(_ node: Node, renderer: Renderer) {
        (self.node, self.renderer) = (node, renderer)
        super.init(style: .doubleColumn)
        node.owner = self
        delegate = self
        preferredDisplayMode = .oneBesideSecondary
        primary.delegate = self
        setViewController(primary, for: .primary)
        reconcile(animated: false)
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError() }

    override func viewDidLoad() {
        super.viewDidLoad()
        reconcile(animated: false)
    }

    override func viewDidAppear(_ animated: Bool) {
        super.viewDidAppear(animated)
        reconcile(animated: false)
    }

    override func viewWillTransition(
        to size: CGSize,
        with coordinator: any UIViewControllerTransitionCoordinator
    ) {
        super.viewWillTransition(to: size, with: coordinator)
        coordinator.animate(alongsideTransition: nil) { [weak self] _ in
            self?.reconcile(animated: false)
        }
    }

    func update(_ changes: Changes) {
        if changes.arranged.contains(node.id) {
            reconcile(animated: viewIfLoaded?.window != nil)
        }
    }

    private func reconcile(animated: Bool) {
        guard !reconciling else { return }
        reconciling = true
        defer { reconciling = false }

        let children = Array(node.children)
        if let firstNode = children.first, firstNode.kind == .page {
            if firstPage?.node !== firstNode {
                firstPage = PageController(firstNode, renderer: renderer)
            }
        } else {
            firstPage = nil
        }

        let nextDetail = children.dropFirst().first
        if left != nil, nextDetail?.id != left { left = nil }
        if let nextDetail {
            if detailNode?.id != nextDetail.id || detailNode?.kind != nextDetail.kind {
                detailNode = nextDetail
                detail = nextDetail.kind == .page
                    ? PageController(nextDetail, renderer: renderer)
                    : EmptyController(nextDetail, renderer: renderer)
            }
        } else {
            detailNode = nil
            detail = nil
        }

        if isCollapsed {
            if viewController(for:.secondary) != nil {
                setViewController(nil, for: .secondary)
            }
            if viewController(for:.primary) !== primary {
                setViewController(primary, for: .primary)
            }
            var detailPage: PageController?
            if let detailNode, detailNode.kind == .page, left != detailNode.id {
                detailPage = detail as? PageController
            }
            var stack: [UIViewController] = firstPage.map { [$0] } ?? []
            if let detailPage { stack.append(detailPage) }
            if !same(primary.viewControllers, stack) {
                primary.setViewControllers(stack, animated: animated && viewIfLoaded?.window != nil)
            }
        } else {
            if viewController(for:.primary) !== primary {
                setViewController(primary, for: .primary)
            }
            let firstStack: [UIViewController] = firstPage.map { [$0] } ?? []
            if !same(primary.viewControllers, firstStack) {
                primary.setViewControllers(firstStack, animated: false)
            }
            if viewController(for:.secondary) !== secondary {
                setViewController(secondary, for: .secondary)
            }
            let detailStack = detail.map { [$0] } ?? []
            if !same(secondary.viewControllers, detailStack) {
                secondary.setViewControllers(detailStack, animated: false)
            }
        }
    }

    private func same(_ first: [UIViewController], _ second: [UIViewController]) -> Bool {
        first.count == second.count && zip(first, second).allSatisfy { $0 === $1 }
    }

    func splitViewControllerDidCollapse(_: UISplitViewController) {
        reconcile(animated: false)
    }

    func splitViewControllerDidExpand(_: UISplitViewController) {
        reconcile(animated: false)
    }

    /// When the user goes back by hand while collapsed, the open value goes.
    func navigationController(
        _ navigationController: UINavigationController,
        didShow _: UIViewController,
        animated _: Bool
    ) {
        guard navigationController === primary, isCollapsed,
              let detailNode, detailNode.kind == .page,
              let page = detail as? PageController, page.node === detailNode,
              !navigationController.viewControllers.contains(where: { $0 === page }),
              left != detailNode.id
        else { return }
        left = detailNode.id
        renderer.send(.left(detailNode.id))
    }
}

/// The stand-in beside the first page when nothing is open.
private final class EmptyController: UIViewController, Owner {
    private let node: Node
    private unowned let renderer: Renderer

    init(_ node: Node, renderer: Renderer) {
        (self.node, self.renderer) = (node, renderer)
        super.init(nibName: nil, bundle: nil)
        node.owner = self
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError() }

    override func viewDidLoad() {
        super.viewDidLoad()
        refresh()
    }

    func update(_ changes: Changes) {
        refresh()
    }

    private func refresh() {
        guard isViewLoaded else { return }
        contentUnavailableConfiguration = standInConfiguration(node, renderer: renderer, controller: self)
    }
}
