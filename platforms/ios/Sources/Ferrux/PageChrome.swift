import UIKit

/// What the two page controllers share: title, bar actions, search and sheet.
@MainActor
final class PageChrome: NSObject {
    let node: Node
    private unowned let renderer: Renderer
    private weak var host: UIViewController?
    private var sheet: SheetController?
    private var isChangingSheet = false
    /// The sheet the user has dismissed, until the core removes it.
    private var left: NodeId?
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
        reconcileSheet()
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
        item.title = props.title
        item.image = props.symbol?.image
        item.isEnabled = props.enabled
        if node.kind == .menu {
            item.menu = UIMenu(children: renderer.elements(of: node, in: host, source: source))
        } else if let on = props.on {
            item.isSelected = on
            item.primaryAction = UIAction(
                title: props.title,
                image: props.symbol?.image,
                attributes: props.enabled ? [] : [.disabled]
            ) { [weak self, weak host, weak node, weak item] _ in
                guard let self, let host, let node else { return }
                self.renderer.perform(node, from: host, source: item) { [weak item, weak node] in
                    guard let item, let node else { return }
                    item.isSelected = node.props.on ?? false
                }
            }
            if props.role == .destructive { item.tintColor = .systemRed }
            if props.role == .primary { item.style = .done }
        } else {
            item.primaryAction = renderer.element(for: node, in: host, source: source) as? UIAction
            if props.role == .destructive { item.tintColor = .systemRed }
            if props.role == .primary { item.style = .done }
        }
        return item
    }

    // MARK: Sheet

    func reconcileSheet() {
        guard let host, host.viewIfLoaded?.window != nil, !isChangingSheet else { return }
        let wanted = Array(node.children).last { $0.kind == .sheet }
        if wanted?.id != left { left = nil }
        let target = wanted?.id == left ? nil : wanted
        guard target !== sheet?.node else { return }

        isChangingSheet = true
        let done = { [weak self] in
            self?.isChangingSheet = false
            self?.reconcileSheet()
        }
        if let sheet {
            self.sheet = nil
            sheet.dismiss(animated: true, completion: done)
        } else if let target {
            let next = SheetController(target, renderer: renderer) { [weak self] in self?.sheetLeft(target.id) }
            sheet = next
            host.present(next, animated: true, completion: done)
        } else {
            isChangingSheet = false
        }
    }

    private func sheetLeft(_ id: NodeId) {
        (sheet, left) = (nil, id)
        renderer.send(.left(id))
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
