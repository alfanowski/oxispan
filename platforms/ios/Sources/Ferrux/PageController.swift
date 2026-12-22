import UIKit

/// `Page`: one screen of content, as a collection view of the nodes under it,
/// or a single view that takes the whole page.
final class PageController: UIViewController, UICollectionViewDelegate, Owner {
    let node: Node
    private unowned let renderer: Renderer
    private var items: UICollectionViewDiffableDataSource<NodeId, NodeId>!
    private var list: UICollectionView!
    private var contentHost: ContentHost?
    private var sections: [Node] = []
    /// Which sections have a header and a footer on the screen.
    private var labels: [NodeId: Labels] = [:]
    private var sheet: SheetController?
    private var isChangingSheet = false
    /// The sheet the user has dismissed, until the core removes it.
    private var left: NodeId?
    private var searchController: UISearchController?
    private weak var fontPickerNode: Node?

    init(_ node: Node, renderer: Renderer) {
        (self.node, self.renderer) = (node, renderer)
        super.init(nibName: nil, bundle: nil)
        node.owner = self
        navigationItem.title = node.props.title
        arrangeActions()
        reconcileSearch()
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError() }

    /// The view word that fills this page, if there is one.
    private var fullContent: Node? {
        node.children.first {
            switch $0.kind {
            case .web, .video, .map, .drawing: true
            default: false
            }
        }
    }

    override func viewDidLoad() {
        super.viewDidLoad()
        if fullContent != nil {
            let host = ContentHost(frame: .zero)
            host.translatesAutoresizingMaskIntoConstraints = false
            view.addSubview(host)
            NSLayoutConstraint.activate([
                host.leadingAnchor.constraint(equalTo: view.leadingAnchor),
                host.trailingAnchor.constraint(equalTo: view.trailingAnchor),
                host.topAnchor.constraint(equalTo: view.topAnchor),
                host.bottomAnchor.constraint(equalTo: view.bottomAnchor),
            ])
            contentHost = host
            showFullContent()
            return
        }
        let layout = UICollectionViewCompositionalLayout { [weak self] index, environment in
            self?.layout(ofSection: index, in: environment)
        }
        let collection = UICollectionView(frame: .zero, collectionViewLayout: layout)
        collection.backgroundColor = .systemGroupedBackground
        collection.keyboardDismissMode = .interactive
        collection.delegate = self
        collection.translatesAutoresizingMaskIntoConstraints = false
        view.addSubview(collection)
        NSLayoutConstraint.activate([
            collection.leadingAnchor.constraint(equalTo: view.leadingAnchor),
            collection.trailingAnchor.constraint(equalTo: view.trailingAnchor),
            collection.topAnchor.constraint(equalTo: view.topAnchor),
            collection.bottomAnchor.constraint(equalTo: view.bottomAnchor),
        ])
        list = collection
        registerCells()
        arrangeContent(animated: false)
    }

    override func viewWillAppear(_ animated: Bool) {
        super.viewWillAppear(animated)
        guard fullContent != nil else { return }
        showFullContent()
        if contentHost?.window != nil { fullContent?.content?.resume() }
    }

    override func viewWillDisappear(_ animated: Bool) {
        super.viewWillDisappear(animated)
        fullContent?.content?.pause()
    }

    override func didReceiveMemoryWarning() {
        super.didReceiveMemoryWarning()
        dropOffscreenContent()
    }

    override func viewDidAppear(_ animated: Bool) {
        super.viewDidAppear(animated)
        reconcileSheet()
    }

    func update(_ changes: Changes) {
        if changes.said.contains(node.id) { navigationItem.title = node.props.title }
        // Before the view is loaded there is nothing to keep up to date but the
        // bar: the content is read when it is first shown.
        let touched = changes.said.union(changes.arranged)
        if touched.contains(where: isInBar) { arrangeActions() }
        if changes.arranged.contains(node.id) || node.child(.search).map({ changes.said.contains($0.id) }) == true {
            reconcileSearch()
        }
        guard isViewLoaded else { return }
        if let content = fullContent {
            if changes.arranged.contains(content.id)
                || touched.contains(where: { isUnder($0, content) })
            {
                showFullContent()
            }
        } else if touched.contains(where: { needsArranging($0, changes) })
            || standIn(among: touched)
        {
            arrangeContent(animated: view.window != nil, changed: changes.said)
        } else {
            refresh(changes.said.union(changes.arranged))
        }
        reconcileSheet()
    }

    private func showFullContent() {
        guard let content = fullContent else { return }
        contentHost?.show(content.revealedContent(), boxed: false)
    }

    /// Whether `id` is `root` or under it.
    private func isUnder(_ id: NodeId, _ root: Node) -> Bool {
        var current = renderer.node(id)
        while let candidate = current {
            if candidate === root { return true }
            current = candidate.parent
        }
        return false
    }

    private func dropOffscreenContent() {
        func drop(_ current: Node) {
            for child in current.children { drop(child) }
            guard let content = current.content, content.view.window == nil else { return }
            content.pause()
            if let host = content.view.superview as? ContentHost {
                host.clear()
            } else {
                content.view.removeFromSuperview()
            }
            current.content = nil
        }
        drop(node)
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
        // The bar fills from the trailing edge, where the primary action goes.
        let ordered = barNodes.sorted { $0.props.role == .primary && $1.props.role != .primary }
        navigationItem.rightBarButtonItems = ordered.map(barItem)
    }

    private func barItem(_ node: Node) -> UIBarButtonItem {
        let (props, item) = (node.props, UIBarButtonItem())
        let source = { [weak item] in item }
        item.title = props.title
        item.image = props.symbol?.image
        item.isEnabled = props.enabled
        if node.kind == .menu {
            item.menu = UIMenu(children: renderer.elements(of: node, in: self, source: source))
        } else if let on = props.on {
            item.isSelected = on
            item.primaryAction = UIAction(
                title: props.title,
                image: props.symbol?.image,
                attributes: props.enabled ? [] : [.disabled]
            ) { [weak self, weak node, weak item] _ in
                guard let self, let node else { return }
                self.renderer.perform(node, from: self, source: item) { [weak item, weak node] in
                    guard let item, let node else { return }
                    item.isSelected = node.props.on ?? false
                }
            }
            if props.role == .destructive { item.tintColor = .systemRed }
            if props.role == .primary { item.style = .done }
        } else {
            item.primaryAction = renderer.element(for: node, in: self, source: source) as? UIAction
            if props.role == .destructive { item.tintColor = .systemRed }
            if props.role == .primary { item.style = .done }
        }
        return item
    }

    // MARK: Content

    /// Whether `id` moves items around, or adds or takes away a header or a footer.
    private func needsArranging(_ id: NodeId, _ changes: Changes) -> Bool {
        if changes.arranged.contains(id) { return id == node.id || sections.contains { $0.id == id } }
        return sections.contains { $0.id == id && labels[id] != Labels($0) }
    }

    private func standIn(among ids: Set<NodeId>) -> Bool {
        guard contentUnavailableConfiguration != nil else { return false }
        return ids.contains { renderer.node($0).map { $0.isStandIn || $0.parent?.isStandIn == true } ?? false }
    }

    private func arrangeContent(animated: Bool, changed: Set<NodeId> = []) {
        sections = node.children.filter { $0.kind == .section || $0.kind == .list }

        // A list with nothing to show takes the whole page, if it is alone in it.
        if sections.count == 1, let alone = sections[0].children.first(where: \.isStandIn) {
            contentUnavailableConfiguration = standIn(alone)
            items.apply(NSDiffableDataSourceSnapshot(), animatingDifferences: false)
            return
        }
        contentUnavailableConfiguration = nil
        let labelsBefore = labels
        labels = Dictionary(uniqueKeysWithValues: sections.map { ($0.id, Labels($0)) })

        let before = items.snapshot()
        var snapshot = NSDiffableDataSourceSnapshot<NodeId, NodeId>()
        snapshot.appendSections(sections.map(\.id))
        for section in sections {
            snapshot.appendItems(section.children.compactMap { $0.presented?.id }, toSection: section.id)
        }
        snapshot.reconfigureItems(snapshot.itemIdentifiers.filter { changed.contains($0) && before.indexOfItem($0) != nil })
        snapshot.reloadSections(sections.map(\.id).filter { before.indexOfSection($0) != nil && labelsBefore[$0] != labels[$0] })
        items.apply(snapshot, animatingDifferences: animated)
        relabel(changed)
    }

    /// Says the new title and detail of a section without touching its items,
    /// one of which may be under the user's finger.
    private func relabel(_ changed: Set<NodeId>) {
        for (index, section) in sections.enumerated() where changed.contains(section.id) {
            for (kind, text) in [
                (UICollectionView.elementKindSectionHeader, section.props.title),
                (UICollectionView.elementKindSectionFooter, section.props.detail),
            ] {
                let view = list.supplementaryView(forElementKind: kind, at: IndexPath(item: 0, section: index))
                guard let cell = view as? UICollectionViewListCell,
                      var content = cell.contentConfiguration as? UIListContentConfiguration, content.text != text
                else { continue }
                content.text = text
                cell.contentConfiguration = content
            }
        }
    }

    private func refresh(_ changed: Set<NodeId>) {
        relabel(changed)
        var snapshot = items.snapshot()
        let shown = changed.compactMap(itemHolding).filter { snapshot.indexOfItem($0) != nil }
        guard !shown.isEmpty else { return }
        snapshot.reconfigureItems(Array(Set(shown)))
        items.apply(snapshot, animatingDifferences: false)
    }

    /// The item that shows `id`: itself, or what it belongs to.
    private func itemHolding(_ id: NodeId) -> NodeId? {
        var current = renderer.node(id)
        while let candidate = current, let parent = candidate.parent {
            if sections.contains(where: { $0 === parent }) { return candidate.presented?.id }
            current = parent
        }
        return nil
    }

    private func standIn(_ node: Node) -> UIContentUnavailableConfiguration {
        guard node.kind != .loading else { return .loading() }
        var content = UIContentUnavailableConfiguration.empty()
        content.text = node.props.title
        content.secondaryText = node.props.detail
        if node.kind == .failed { content.image = UIImage(systemName: "exclamationmark.triangle") }
        if let action = node.child(.action) {
            content.button = .borderless()
            content.button.title = action.props.title
            content.button.image = action.props.symbol?.image
            content.button.imagePadding = 6
            content.buttonProperties.isEnabled = action.props.enabled
            content.buttonProperties.primaryAction = renderer.element(for: action, in: self) { nil } as? UIAction
        }
        return content
    }

    private func layout(ofSection index: Int, in environment: any NSCollectionLayoutEnvironment) -> NSCollectionLayoutSection? {
        guard sections.indices.contains(index) else { return nil }
        var list = UICollectionLayoutListConfiguration(appearance: .insetGrouped)
        list.headerMode = sections[index].props.title.isEmpty ? .none : .supplementary
        list.footerMode = sections[index].props.detail == nil ? .none : .supplementary
        return .list(using: list, layoutEnvironment: environment)
    }

    private func registerCells() {
        func cells<Cell: ItemCell>(_: Cell.Type) -> UICollectionView.CellRegistration<Cell, Node> {
            UICollectionView.CellRegistration { [weak self] cell, _, node in
                guard let self else { return }
                cell.show(node, renderer: renderer)
            }
        }
        let plain = cells(ItemCell.self), toggle = cells(ToggleCell.self), choice = cells(ChoiceCell.self)
        let date = cells(DateCell.self), slider = cells(SliderCell.self), field = cells(FieldCell.self)
        let image = cells(ImageCell.self), menu = cells(MenuCell.self), editor = cells(EditorCell.self)
        let stepper = cells(StepperCell.self), calendar = cells(CalendarCell.self), color = cells(ColorCell.self)
        let fontPicker = cells(FontPickerCell.self), filters = cells(FiltersCell.self), tokens = cells(TokensCell.self)
        let toggleAction = cells(ToggleActionCell.self), paste = cells(PasteCell.self), custom = cells(CustomCell.self)
        let optional = UICollectionView.CellRegistration<OptionalCell, Node> { [weak self] cell, _, node in
            guard let self else { return }
            cell.show(node, renderer: renderer)
        }
        let standIn = UICollectionView.CellRegistration<UICollectionViewListCell, Node> { [weak self] cell, _, node in
            cell.contentConfiguration = self?.standIn(node)
        }

        items = UICollectionViewDiffableDataSource(collectionView: list) { [weak self] view, path, id in
            guard let node = self?.renderer.node(id) else { return UICollectionViewListCell() }
            @MainActor func cell<Cell>(_ registration: UICollectionView.CellRegistration<Cell, Node>) -> UICollectionViewCell {
                view.dequeueConfiguredReusableCell(using: registration, for: path, item: node)
            }
            return switch node.kind {
            case .toggle: cell(toggle)
            case .choice: cell(choice)
            case .datePicker: cell(date)
            case .slider: cell(slider)
            case .field: cell(field)
            case .image: cell(image)
            case .menu: cell(menu)
            case .web, .video, .map, .linkPreview, .drawing: cell(optional)
            case .editor: cell(editor)
            case .stepper: cell(stepper)
            case .calendar: cell(calendar)
            case .colorPicker: cell(color)
            case .fontPicker: cell(fontPicker)
            case .filters: cell(filters)
            case .tokens: cell(tokens)
            case .action where node.props.on != nil: cell(toggleAction)
            case .paste: cell(paste)
            case .custom: cell(custom)
            case .loading, .empty, .failed: cell(standIn)
            default: cell(plain)
            }
        }

        let label = { [weak self] (text: @escaping (Node) -> String?, isHeader: Bool) in
            UICollectionView.SupplementaryRegistration<UICollectionViewListCell>(
                elementKind: isHeader ? UICollectionView.elementKindSectionHeader : UICollectionView.elementKindSectionFooter
            ) { cell, _, path in
                var content = isHeader ? cell.defaultContentConfiguration() : UIListContentConfiguration.footer()
                content.text = self.flatMap { text($0.sections[path.section]) }
                cell.contentConfiguration = content
            }
        }
        let (header, footer) = (label({ $0.props.title }, true), label({ $0.props.detail }, false))
        items.supplementaryViewProvider = { view, kind, path in
            view.dequeueConfiguredReusableSupplementary(
                using: kind == UICollectionView.elementKindSectionHeader ? header : footer, for: path
            )
        }
    }

    // MARK: Touches

    func collectionView(_: UICollectionView, shouldSelectItemAt path: IndexPath) -> Bool {
        guard let node = items.itemIdentifier(for: path).flatMap(renderer.node) else { return false }
        return switch node.kind {
        case .row: node.props.opens
        case .action: node.props.enabled && node.props.on == nil
        case .fontPicker: true
        default: false
        }
    }

    func collectionView(_ view: UICollectionView, shouldHighlightItemAt path: IndexPath) -> Bool {
        collectionView(view, shouldSelectItemAt: path)
    }

    func collectionView(_ view: UICollectionView, didSelectItemAt path: IndexPath) {
        guard let node = items.itemIdentifier(for: path).flatMap(renderer.node) else { return }
        if node.kind == .fontPicker {
            pickFont(node)
            view.deselectItem(at: path, animated: true)
            return
        }
        renderer.perform(node, from: self, source: view.cellForItem(at: path))
        // A row stays selected while its page opens: UIKit clears it on the way back.
        if node.kind == .action { view.deselectItem(at: path, animated: true) }
    }

    // MARK: Sheet

    private func reconcileSheet() {
        guard viewIfLoaded?.window != nil, !isChangingSheet else { return }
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
            present(next, animated: true, completion: done)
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
            navigationItem.searchController = nil
            searchController = nil
            return
        }
        if searchController == nil {
            let controller = UISearchController(searchResultsController: nil)
            controller.searchBar.delegate = self
            controller.delegate = self
            controller.obscuresBackgroundDuringPresentation = false
            navigationItem.searchController = controller
            navigationItem.hidesSearchBarWhenScrolling = false
            if #available(iOS 26.0, *) {
                navigationItem.preferredSearchBarPlacement = .integrated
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

    // MARK: Font picker

    private func pickFont(_ node: Node) {
        let configuration = UIFontPickerViewController.Configuration()
        configuration.includeFaces = false
        let picker = UIFontPickerViewController(configuration: configuration)
        if !node.props.font.isEmpty {
            picker.selectedFontDescriptor = UIFontDescriptor(fontAttributes: [.family: node.props.font])
        }
        picker.delegate = self
        fontPickerNode = node
        present(picker, animated: true)
    }
}

extension PageController: UISearchBarDelegate, UISearchControllerDelegate {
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

extension PageController: UIFontPickerViewControllerDelegate {
    func fontPickerViewControllerDidPickFont(_ viewController: UIFontPickerViewController) {
        defer {
            fontPickerNode = nil
            viewController.dismiss(animated: true)
        }
        guard let node = fontPickerNode,
              let family = viewController.selectedFontDescriptor?.fontAttributes[.family] as? String,
              !family.isEmpty
        else { return }
        node.props.font = family
        renderer.send(.fontPicked(node.id, family))
        refresh([node.id])
    }

    func fontPickerViewControllerDidCancel(_ viewController: UIFontPickerViewController) {
        fontPickerNode = nil
        viewController.dismiss(animated: true)
    }
}

/// `Sheet`: a page presented over another.
final class SheetController: UINavigationController, UIAdaptivePresentationControllerDelegate {
    let node: Node
    private let onLeave: () -> Void

    init(_ node: Node, renderer: Renderer, onLeave: @escaping () -> Void) {
        (self.node, self.onLeave) = (node, onLeave)
        super.init(nibName: nil, bundle: nil)
        guard let page = node.child(.page) else { fatalError("Ferrux: a sheet has no page") }
        let controller = PageController(page, renderer: renderer)
        controller.navigationItem.leftBarButtonItem = UIBarButtonItem(
            systemItem: .close,
            primaryAction: UIAction { [weak self] _ in self?.dismiss(animated: true, completion: onLeave) }
        )
        viewControllers = [controller]
        presentationController?.delegate = self
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError() }

    /// Only after a dismissal by hand, and only once it is over.
    func presentationControllerDidDismiss(_: UIPresentationController) { onLeave() }
}

/// What a section shows around its items.
private struct Labels: Equatable {
    let header, footer: Bool

    @MainActor
    init(_ section: Node) {
        header = !section.props.title.isEmpty
        footer = section.props.detail != nil
    }
}

extension Node {
    /// Whether it takes the place of a list's rows.
    var isStandIn: Bool { kind == .loading || kind == .empty || kind == .failed }
}
