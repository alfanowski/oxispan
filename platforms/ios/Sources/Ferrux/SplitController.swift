import UIKit

/// `Split`: a page, what it opens beside it, and what stands in when nothing is open.
final class SplitController: UISplitViewController, UISplitViewControllerDelegate, UINavigationControllerDelegate, Owner {
    private let node: Node
    private unowned let renderer: Renderer
    private let primary = UINavigationController()
    private let secondary = UINavigationController()
    private var firstPage: UIViewController?
    private var detailNode: Node?
    private var detail: UIViewController?
    /// The detail page the user went back from, until the core removes it.
    private var left: NodeId?
    /// Whether the detail column is shown, so it changes only when the answer does.
    private var showsDetail: Bool?

    init(_ node: Node, renderer: Renderer) {
        (self.node, self.renderer) = (node, renderer)
        super.init(style: .doubleColumn)
        node.owner = self
        delegate = self
        primary.delegate = self
        preferredDisplayMode = .oneBesideSecondary
        setViewController(primary, for: .primary)
        setViewController(secondary, for: .secondary)
        reconcile()
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError() }

    func update(_ changes: Changes) {
        if changes.arranged.contains(node.id) {
            reconcile()
        }
    }

    /// The open detail page, unless the user went back from it already.
    private var openDetail: Node? {
        guard let detailNode, detailNode.kind == .page, left != detailNode.id else { return nil }
        return detailNode
    }

    private func reconcile() {
        let children = Array(node.children)
        if let first = children.first, first.kind == .page {
            if pageNode(firstPage) !== first {
                let page = pageController(first, renderer: renderer)
                firstPage = page
                primary.setViewControllers([page], animated: false)
            }
        } else if firstPage != nil {
            firstPage = nil
            primary.setViewControllers([], animated: false)
        }

        let nextDetail = children.dropFirst().first
        if left != nil, nextDetail?.id != left { left = nil }
        if detailNode?.id != nextDetail?.id || detailNode?.kind != nextDetail?.kind {
            detailNode = nextDetail
            detail = nextDetail.map {
                $0.kind == .page
                    ? pageController($0, renderer: renderer)
                    : EmptyController($0, renderer: renderer)
            }
        }
        let stack = detail.map { [$0] } ?? []
        if !same(secondary.viewControllers, stack) {
            secondary.setViewControllers(stack, animated: false)
        }
        // The split view handles collapse itself: showing the secondary column
        // pushes it over the primary when collapsed, and does nothing expanded.
        let wantsDetail = openDetail != nil
        if wantsDetail != showsDetail {
            showsDetail = wantsDetail
            if wantsDetail {
                show(.secondary)
            } else {
                hide(.secondary)
            }
        }
    }

    private func pageNode(_ controller: UIViewController?) -> Node? {
        (controller as? any PageScreen)?.node
    }

    private func same(_ first: [UIViewController], _ second: [UIViewController]) -> Bool {
        first.count == second.count && zip(first, second).allSatisfy { $0 === $1 }
    }

    /// Collapsed, an open detail page is on top; with nothing open, the first
    /// page is.
    func splitViewController(
        _: UISplitViewController,
        topColumnForCollapsingToProposedTopColumn _: UISplitViewController.Column
    ) -> UISplitViewController.Column {
        openDetail == nil ? .primary : .secondary
    }

    /// The user went back from the detail page in the collapsed stack: the
    /// first page is on top again, and a cancelled swipe never gets here.
    func navigationController(
        _ navigationController: UINavigationController,
        didShow shown: UIViewController,
        animated _: Bool
    ) {
        guard navigationController === primary, isCollapsed,
              let detailNode, detailNode.kind == .page, left != detailNode.id,
              let firstPage, shown === firstPage
        else { return }
        leave(detailNode.id)
    }

    private func leave(_ id: NodeId) {
        guard openDetail?.id == id, left != id else { return }
        left = id
        renderer.send(.left(id))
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
        contentUnavailableConfiguration = renderer.standInConfiguration(node, controller: self)
    }
}
