import UIKit

/// What every page has around its content: title, bar actions, search, sheet
/// and notices. A page filled by one view has it too.
@MainActor
final class PageChrome: NSObject {
    let node: Node
    private unowned let renderer: Renderer
    private weak var host: UIViewController?
    private var sheet: SheetController?
    /// The sheet the user has dismissed, until the core removes it.
    private var left: NodeId?
    private var noticeController: NoticeController?
    private var searchController: UISearchController?

    init(_ node: Node, renderer: Renderer) {
        (self.node, self.renderer) = (node, renderer)
        super.init()
    }

    func attach(_ host: UIViewController) {
        self.host = host
        host.navigationItem.title = node.props.title
        arrangeActions()
        reconcileSearch()
    }

    /// Applies what changed around the content, and returns every node the
    /// batch touched so the controller can look after its own.
    @discardableResult
    func update(_ changes: Changes) -> Set<NodeId> {
        if changes.said.contains(node.id), let host { host.navigationItem.title = node.props.title }
        let touched = changes.said.union(changes.arranged)
        if touched.contains(where: isInBar) { arrangeActions() }
        if changes.arranged.contains(node.id) || node.child(.search).map({ changes.said.contains($0.id) }) == true {
            reconcileSearch()
        }
        return touched
    }

    // MARK: Actions

    private var barNodes: [Node] { node.children.filter { $0.kind == .action || $0.kind == .menu } }

    private func isInBar(_ id: NodeId) -> Bool {
        if id == node.id { return true }
        var current = renderer.node(id)
        while let candidate = current, candidate !== node {
            if candidate.parent === node { return candidate.kind == .action || candidate.kind == .menu }
            current = candidate.parent
        }
        return false
    }

    private func arrangeActions() {
        guard let host else { return }
        // The bar fills from the trailing edge, where the primary action goes.
        let ordered = barNodes.sorted { $0.props.role == .primary && $1.props.role != .primary }
        host.navigationItem.rightBarButtonItems = ordered.map { barItem($0, in: host) }
    }

    private func barItem(_ node: Node, in host: UIViewController) -> UIBarButtonItem {
        let (props, item) = (node.props, UIBarButtonItem())
        let source = { [weak item] in item }
        if let control = renderer.askControl(for: node, run: { [weak self, weak host, weak item] in
            guard let self, let host, let item else { return }
            self.renderer.perform(node, from: host, source: item)
        }) {
            item.customView = control
            item.isEnabled = props.enabled
            item.accessibilityLabel = props.title
            item.accessibilityHint = props.tip
            return item
        }
        item.title = props.title
        item.image = props.symbol?.image
        item.isEnabled = props.enabled
        item.accessibilityHint = props.tip
        if node.kind == .menu {
            item.menu = UIMenu(children: renderer.elements(of: node, in: host, source: source))
        } else if let on = props.on {
            item.isSelected = on
            item.primaryAction = UIAction(
                title: props.title,
                image: props.symbol?.image,
                attributes: renderer.actionAttributes(props)
            ) { [weak self, weak host, weak node, weak item] _ in
                guard let self, let host, let node else { return }
                self.renderer.perform(node, from: host, source: item) { [weak item, weak node] _ in
                    guard let item, let node else { return }
                    item.isSelected = node.props.on ?? false
                }
            }
        } else {
            item.primaryAction = renderer.element(for: node, in: host, source: source) as? UIAction
        }
        if node.kind == .action {
            if props.role == .destructive { item.tintColor = .systemRed }
            if props.role == .primary { item.style = .done }
        }
        return item
    }

    // MARK: Notice

    /// The notice on this page, if its subject has a value.
    func reconcileNotice() {
        guard let host, host.isViewLoaded else { return }
        let wanted = Array(node.children).last { $0.kind == .notice }
        guard wanted?.id != noticeController?.node.id else { return }
        if let noticeController {
            self.noticeController = nil
            noticeController.stop()
            let remove = {
                noticeController.willMove(toParent: nil)
                noticeController.view.removeFromSuperview()
                noticeController.removeFromParent()
            }
            if noticeController.view.alpha == 0 {
                remove()
            } else {
                UIView.animate(withDuration: 0.25, animations: { noticeController.view.alpha = 0 }) { _ in remove() }
            }
        }
        guard let wanted else { return }
        let controller = NoticeController(wanted, renderer: renderer) { [weak self] id in
            self?.renderer.send(.left(id))
        }
        host.addChild(controller)
        controller.view.translatesAutoresizingMaskIntoConstraints = false
        host.view.addSubview(controller.view)
        NSLayoutConstraint.activate([
            controller.view.leadingAnchor.constraint(equalTo: host.view.layoutMarginsGuide.leadingAnchor),
            controller.view.trailingAnchor.constraint(equalTo: host.view.layoutMarginsGuide.trailingAnchor),
            controller.view.bottomAnchor.constraint(
                equalTo: host.view.keyboardLayoutGuide.topAnchor,
                constant: -12
            ),
        ])
        controller.didMove(toParent: host)
        noticeController = controller
    }

    // MARK: Sheet

    func reconcileSheet() {
        guard let host, host.viewIfLoaded?.window != nil else { return }
        let wanted = Array(node.children).last { $0.kind == .sheet }
        if wanted?.id != left { left = nil }
        let target = wanted?.id == left ? nil : wanted

        if let sheet {
            if target === sheet.node {
                // UIKit refused a presentation, leaving nothing to wait for.
                if sheet.presentingViewController == nil, !sheet.isBeingPresented, !sheet.isBeingDismissed {
                    self.sheet = nil
                    reconcileSheet()
                }
                return
            }
            if sheet.isBeingPresented { return }
            if sheet.isBeingDismissed {
                if let transition = sheet.transitionCoordinator {
                    transition.animate(alongsideTransition: nil) { [weak self] _ in self?.reconcileSheet() }
                } else {
                    DispatchQueue.main.async { [weak self] in self?.reconcileSheet() }
                }
                return
            }
            self.sheet = nil
            if sheet.presentingViewController != nil {
                sheet.dismiss(animated: true) { [weak self] in self?.reconcileSheet() }
            } else {
                reconcileSheet()
            }
            return
        }

        guard let target, host.presentedViewController == nil else { return }
        let next = SheetController(target, renderer: renderer) { [weak self] in self?.sheetLeft(target.id) }
        sheet = next
        host.present(next, animated: true) { [weak self] in self?.reconcileSheet() }
    }

    private func sheetLeft(_ id: NodeId) {
        (sheet, left) = (nil, id)
        renderer.send(.left(id))
        reconcileSheet()
    }

    // MARK: Search

    private func reconcileSearch() {
        guard let search = node.child(.search) else {
            host?.navigationItem.searchController = nil
            searchController = nil
            return
        }
        if searchController == nil {
            let controller = UISearchController(searchResultsController: nil)
            controller.searchBar.delegate = self
            controller.delegate = self
            controller.obscuresBackgroundDuringPresentation = false
            host?.navigationItem.searchController = controller
            host?.navigationItem.hidesSearchBarWhenScrolling = false
            if #available(iOS 26.0, *) {
                host?.navigationItem.preferredSearchBarPlacement = .integrated
            }
            searchController = controller
        }
        guard let controller = searchController else { return }
        let field = controller.searchBar.searchTextField
        if field.markedTextRange == nil, controller.searchBar.text != search.props.text {
            controller.searchBar.text = search.props.text
        }
    }

    private func reportSearch(_ text: String) {
        guard let search = node.child(.search), search.props.text != text else { return }
        renderer.textEdited(search, text)
    }
}

extension PageChrome: UISearchBarDelegate, UISearchControllerDelegate {
    func searchBar(_: UISearchBar, textDidChange searchText: String) {
        reportSearch(searchText)
    }

    func searchBarCancelButtonClicked(_ searchBar: UISearchBar) {
        searchBar.text = ""
        searchController?.isActive = false
        reportSearch("")
    }

    func didDismissSearchController(_ controller: UISearchController) {
        if controller.searchBar.text?.isEmpty != false { reportSearch("") }
    }
}
