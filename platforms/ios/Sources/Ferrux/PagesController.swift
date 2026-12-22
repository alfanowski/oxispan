import UIKit

/// `Pages`: sibling pages in one place, with its page control.
final class PagesController: UIViewController, UIPageViewControllerDataSource, UIPageViewControllerDelegate, Owner {
    private let node: Node
    private unowned let renderer: Renderer
    private let pager = UIPageViewController(transitionStyle: .scroll, navigationOrientation: .horizontal)
    private let dots = UIPageControl()
    private var pages: [(node: Node, controller: PageController)] = []
    /// The page the pager shows now, which may be one the core has not heard of yet.
    private var shown = 0

    init(_ node: Node, renderer: Renderer) {
        (self.node, self.renderer) = (node, renderer)
        super.init(nibName: nil, bundle: nil)
        node.owner = self
        pages = node.children.compactMap {
            $0.kind == .page ? ($0, PageController($0, renderer: renderer)) : nil
        }
        pager.dataSource = self
        pager.delegate = self
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError() }

    override func viewDidLoad() {
        super.viewDidLoad()
        addChild(pager)
        pager.view.translatesAutoresizingMaskIntoConstraints = false
        view.addSubview(pager.view)
        pager.didMove(toParent: self)
        dots.translatesAutoresizingMaskIntoConstraints = false
        dots.addAction(UIAction { [weak self] _ in self?.dotChanged() }, for: .valueChanged)
        view.addSubview(dots)
        NSLayoutConstraint.activate([
            pager.view.topAnchor.constraint(equalTo: view.topAnchor),
            pager.view.leadingAnchor.constraint(equalTo: view.leadingAnchor),
            pager.view.trailingAnchor.constraint(equalTo: view.trailingAnchor),
            pager.view.bottomAnchor.constraint(equalTo: view.bottomAnchor),
            dots.centerXAnchor.constraint(equalTo: view.centerXAnchor),
            dots.bottomAnchor.constraint(equalTo: view.safeAreaLayoutGuide.bottomAnchor, constant: -8),
        ])
        dots.numberOfPages = pages.count
        dots.hidesForSinglePage = true
        let index = selected
        shown = index
        dots.currentPage = index
        if pages.indices.contains(index) {
            pager.setViewControllers([pages[index].controller], direction: .forward, animated: false)
        }
    }

    private var selected: Int {
        guard !pages.isEmpty else { return 0 }
        return min(max(node.props.selected ?? 0, 0), pages.count - 1)
    }

    func update(_ changes: Changes) {
        if changes.arranged.contains(node.id) {
            reconcilePages()
        }
        if changes.said.contains(node.id) || changes.arranged.contains(node.id) {
            let wanted = selected
            if wanted != shown {
                present(wanted, animated: viewIfLoaded?.window != nil)
            }
        }
    }

    private func reconcilePages() {
        let old = Dictionary(uniqueKeysWithValues: pages.map { ($0.node.id, $0.controller) })
        pages = node.children.compactMap { child in
            guard child.kind == .page else { return nil }
            return (child, old[child.id] ?? PageController(child, renderer: renderer))
        }
        dots.numberOfPages = pages.count
        let wanted = selected
        let current = pager.viewControllers?.first
        let target = pages.indices.contains(wanted) ? pages[wanted].controller : nil
        if wanted != shown || (target != nil && current !== target) {
            present(wanted, animated: viewIfLoaded?.window != nil)
        }
    }

    private func present(_ index: Int, animated: Bool, completion: (() -> Void)? = nil) {
        guard pages.indices.contains(index) else {
            dots.numberOfPages = 0
            return
        }
        let direction: UIPageViewController.NavigationDirection = index >= shown ? .forward : .reverse
        shown = index
        dots.currentPage = index
        pager.setViewControllers([pages[index].controller], direction: direction, animated: animated) { _ in
            completion?()
        }
    }

    private func dotChanged() {
        let index = min(max(dots.currentPage, 0), max(pages.count - 1, 0))
        guard index != node.props.selected, pages.indices.contains(index) else { return }
        present(index, animated: true) { [weak self] in
            guard let self else { return }
            node.props.selected = index
            announce(index)
            renderer.send(.selected(node.id, index))
        }
    }

    private func announce(_ index: Int) {
        let titles = node.props.options
        let name = titles.indices.contains(index) ? titles[index] : pages[index].node.props.title
        guard !name.isEmpty else { return }
        UIAccessibility.post(notification: .announcement, argument: "\(name), \(index + 1) / \(pages.count)")
    }

    private func index(of controller: UIViewController) -> Int? {
        pages.firstIndex { $0.controller === controller }
    }

    func pageViewController(
        _: UIPageViewController,
        viewControllerBefore controller: UIViewController
    ) -> UIViewController? {
        guard let index = index(of: controller), index > 0 else { return nil }
        return pages[index - 1].controller
    }

    func pageViewController(
        _: UIPageViewController,
        viewControllerAfter controller: UIViewController
    ) -> UIViewController? {
        guard let index = index(of: controller), index + 1 < pages.count else { return nil }
        return pages[index + 1].controller
    }

    /// A swipe reports its page once it has settled, and a cancelled one says
    /// nothing.
    func pageViewController(
        _: UIPageViewController,
        didFinishAnimating _: Bool,
        previousViewControllers _: [UIViewController],
        transitionCompleted completed: Bool
    ) {
        guard completed, let current = pager.viewControllers?.first, let index = index(of: current),
              index != node.props.selected
        else { return }
        shown = index
        dots.currentPage = index
        node.props.selected = index
        announce(index)
        renderer.send(.selected(node.id, index))
    }
}
