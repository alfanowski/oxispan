import UIKit

/// `Page`: one screen of content, as a collection view of the nodes under it.
final class PageController: UICollectionViewController, Owner {
    let node: Node
    private unowned let renderer: Renderer
    private var items: UICollectionViewDiffableDataSource<NodeId, NodeId>!
    private var sections: [Node] = []
    /// Which sections have a header and a footer on the screen.
    private var labels: [NodeId: Labels] = [:]
    private var sheet: SheetController?
    private var isChangingSheet = false
    /// The sheet the user has dismissed, until the core removes it.
    private var left: NodeId?
    private var refreshControl: UIRefreshControl?
    private var noticeController: NoticeController?

    init(_ node: Node, renderer: Renderer) {
        (self.node, self.renderer) = (node, renderer)
        super.init(collectionViewLayout: UICollectionViewLayout())
        node.owner = self
        navigationItem.title = node.props.title
        arrangeActions()
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError() }

    override func viewDidLoad() {
        super.viewDidLoad()
        collectionView.keyboardDismissMode = .interactive
        collectionView.collectionViewLayout = UICollectionViewCompositionalLayout { [weak self] index, environment in
            self?.layout(ofSection: index, in: environment)
        }
        registerCells()
        arrangeContent(animated: false)
        view.keyboardLayoutGuide.followsUndockedKeyboard = true
        syncRefresh()
        reconcileNotice()
    }

    override func viewDidAppear(_ animated: Bool) {
        super.viewDidAppear(animated)
        reconcileSheet()
        syncRefresh()
        reconcileNotice()
    }

    func update(_ changes: Changes) {
        if changes.said.contains(node.id) { navigationItem.title = node.props.title }
        // Before the view is loaded there is nothing to keep up to date but the
        // bar: the content is read when it is first shown.
        let touched = changes.said.union(changes.arranged)
        if touched.contains(where: isInBar) { arrangeActions() }
        guard isViewLoaded else { return }
        if touched.contains(where: { needsArranging($0, changes) }) || standIn(among: touched) {
            arrangeContent(animated: view.window != nil, changed: changes.said)
        } else {
            refresh(changes.said.union(changes.arranged))
        }
        reconcileSheet()
        syncRefresh()
        reconcileNotice()
    }

    /// The notice on this page, if its subject has a value.
    private func reconcileNotice() {
        guard isViewLoaded else { return }
        let wanted = Array(node.children).last { $0.kind == .notice }
        guard wanted?.id != noticeController?.node.id else { return }
        if let noticeController {
            noticeController.stop()
            noticeController.willMove(toParent: nil)
            noticeController.view.removeFromSuperview()
            noticeController.removeFromParent()
            self.noticeController = nil
        }
        guard let wanted else { return }
        let controller = NoticeController(wanted, renderer: renderer) { [weak self] id in
            self?.renderer.send(.left(id))
        }
        addChild(controller)
        controller.view.translatesAutoresizingMaskIntoConstraints = false
        view.addSubview(controller.view)
        NSLayoutConstraint.activate([
            controller.view.leadingAnchor.constraint(equalTo: view.layoutMarginsGuide.leadingAnchor),
            controller.view.trailingAnchor.constraint(equalTo: view.layoutMarginsGuide.trailingAnchor),
            controller.view.bottomAnchor.constraint(
                equalTo: view.keyboardLayoutGuide.topAnchor,
                constant: -12
            ),
        ])
        controller.didMove(toParent: self)
        noticeController = controller
    }

    /// The collections on this page that can be refreshed.
    private var refreshable: [Node] {
        sections.filter { $0.props.refreshing != nil }
    }

    private func pullToRefresh() {
        for target in refreshable {
            renderer.send(.refreshed(target.id))
        }
    }

    /// The core owns the spinner: it ends when `Refreshing` says so, whether
    /// the pull was reported or the refresh began from the core. A page with
    /// several refreshable collections is refreshing while any of them is.
    private func syncRefresh() {
        guard isViewLoaded else { return }
        guard !refreshable.isEmpty else {
            if let control = collectionView.refreshControl {
                control.endRefreshing()
                collectionView.refreshControl = nil
            }
            refreshControl = nil
            return
        }
        if collectionView.refreshControl == nil {
            let control = UIRefreshControl()
            control.addAction(UIAction { [weak self] _ in self?.pullToRefresh() }, for: .valueChanged)
            collectionView.refreshControl = control
            refreshControl = control
        }
        guard let control = refreshControl else { return }
        if refreshable.contains(where: { $0.props.refreshing == true }) {
            if !control.isRefreshing { control.beginRefreshing() }
        } else if control.isRefreshing {
            control.endRefreshing()
        }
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
        item.accessibilityHint = props.tip
        if node.kind == .menu {
            item.menu = UIMenu(children: renderer.elements(of: node, in: self, source: source))
        } else {
            item.primaryAction = renderer.element(for: node, in: self, source: source) as? UIAction
        }
        if props.role == .destructive { item.tintColor = .systemRed }
        if props.role == .primary { item.style = .done }
        return item
    }

    // MARK: Content

    /// Whether `id` moves items around, or adds or takes away a header or a footer.
    private func needsArranging(_ id: NodeId, _ changes: Changes) -> Bool {
        if changes.arranged.contains(id) {
            if id == node.id { return contentSections(of: node).map(\.id) != sections.map(\.id) }
            return sections.contains { $0.id == id }
        }
        return sections.contains { $0.id == id && labels[id] != Labels($0) }
    }

    private func contentSections(of page: Node) -> [Node] {
        page.children.filter { [.section, .list, .grid, .carousel].contains($0.kind) }
    }

    private func standIn(among ids: Set<NodeId>) -> Bool {
        guard contentUnavailableConfiguration != nil else { return false }
        return ids.contains { renderer.node($0).map { $0.isStandIn || $0.parent?.isStandIn == true } ?? false }
    }

    private func arrangeContent(animated: Bool, changed: Set<NodeId> = []) {
        sections = contentSections(of: node)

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
        for section in sections { snapshot.appendItems(section.children.map(\.id), toSection: section.id) }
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
                let view = collectionView.supplementaryView(forElementKind: kind, at: IndexPath(item: 0, section: index))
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
            if parent.parent === node { return candidate.id }
            current = parent
        }
        return nil
    }

    private func standIn(_ node: Node) -> UIContentUnavailableConfiguration {
        renderer.standInConfiguration(node, controller: self)
    }

    private func layout(ofSection index: Int, in environment: any NSCollectionLayoutEnvironment) -> NSCollectionLayoutSection? {
        guard sections.indices.contains(index) else { return nil }
        let section = sections[index]
        if section.kind == .grid {
            return gridLayout(in: environment)
        }
        if section.kind == .carousel {
            return carouselLayout()
        }
        var list = UICollectionLayoutListConfiguration(appearance: .insetGrouped)
        list.headerMode = section.props.title.isEmpty ? .none : .supplementary
        list.footerMode = section.props.detail == nil ? .none : .supplementary
        list.trailingSwipeActionsConfigurationProvider = { [weak self] path in
            self?.swipeConfiguration(at: path)
        }
        return .list(using: list, layoutEnvironment: environment)
    }

    /// The actions of the row at `path`, as swipe actions that restore it when
    /// a destructive one is declined. UIKit removes a `.destructive` row by
    /// itself when its completion is true, whether the core removed it or not,
    /// so every action is `.normal` and the core alone removes rows.
    private func swipeConfiguration(at path: IndexPath) -> UISwipeActionsConfiguration? {
        guard let id = items.itemIdentifier(for: path), let row = renderer.node(id) else { return nil }
        let nodes = row.children.filter { $0.kind == .action && $0.props.enabled }
        guard !nodes.isEmpty else { return nil }
        let actions = nodes.map { action -> UIContextualAction in
            let contextual = UIContextualAction(style: .normal, title: action.props.title) {
                [weak self] _, _, done in
                guard let self else {
                    done(false)
                    return
                }
                renderer.perform(action, from: self, source: nil, completion: done)
            }
            contextual.image = action.props.symbol?.image
            if action.props.role == .destructive { contextual.backgroundColor = .systemRed }
            return contextual
        }
        return UISwipeActionsConfiguration(actions: actions)
    }

    /// A grid whose column count follows the width and the text size.
    private func gridLayout(in environment: any NSCollectionLayoutEnvironment) -> NSCollectionLayoutSection {
        let width = environment.container.effectiveContentSize.width
        let minimumWidth = UIFontMetrics(forTextStyle: .body)
            .scaledValue(for: 160, compatibleWith: environment.traitCollection)
        let columns = max(1, Int(width / minimumWidth))
        let size = NSCollectionLayoutSize(
            widthDimension: .fractionalWidth(1),
            heightDimension: .estimated(140)
        )
        let item = NSCollectionLayoutItem(layoutSize: size)
        let group = NSCollectionLayoutGroup.horizontal(
            layoutSize: NSCollectionLayoutSize(
                widthDimension: .fractionalWidth(1),
                heightDimension: .estimated(140)
            ),
            repeatingSubitem: item,
            count: columns
        )
        group.interItemSpacing = .fixed(8)
        let section = NSCollectionLayoutSection(group: group)
        section.interGroupSpacing = 8
        section.contentInsets = NSDirectionalEdgeInsets(top: 8, leading: 16, bottom: 8, trailing: 16)
        return section
    }

    /// The same cells along one line, scrolling on their own.
    private func carouselLayout() -> NSCollectionLayoutSection {
        let item = NSCollectionLayoutItem(layoutSize: NSCollectionLayoutSize(
            widthDimension: .fractionalWidth(1),
            heightDimension: .estimated(160)
        ))
        let group = NSCollectionLayoutGroup.horizontal(
            layoutSize: NSCollectionLayoutSize(
                widthDimension: .fractionalWidth(0.75),
                heightDimension: .estimated(160)
            ),
            subitems: [item]
        )
        let section = NSCollectionLayoutSection(group: group)
        section.orthogonalScrollingBehavior = .continuous
        section.interGroupSpacing = 8
        section.contentInsets = NSDirectionalEdgeInsets(top: 8, leading: 16, bottom: 8, trailing: 16)
        return section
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
        let image = cells(ImageCell.self), menu = cells(MenuCell.self), grid = cells(GridCell.self)
        let progressCell = cells(ProgressCell.self)
        let standIn = UICollectionView.CellRegistration<UICollectionViewListCell, Node> { [weak self] cell, _, node in
            cell.contentConfiguration = self?.standIn(node)
        }

        items = UICollectionViewDiffableDataSource(collectionView: collectionView) { [weak self] view, path, id in
            guard let node = self?.renderer.node(id) else { return UICollectionViewListCell() }
            @MainActor func cell<Cell>(_ registration: UICollectionView.CellRegistration<Cell, Node>) -> UICollectionViewCell {
                view.dequeueConfiguredReusableCell(using: registration, for: path, item: node)
            }
            return switch node.kind {
            case .toggle: cell(toggle)
            case .choice: cell(choice)
            case .datePicker: cell(date)
            case .slider: cell(slider)
            case .progress: cell(progressCell)
            case .field: cell(field)
            case .image: cell(image)
            case .menu: cell(menu)
            case .loading, .empty, .failed: cell(standIn)
            case .row where node.parent?.kind == .grid || node.parent?.kind == .carousel:
                cell(grid)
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

    override func collectionView(_: UICollectionView, shouldSelectItemAt path: IndexPath) -> Bool {
        guard let node = items.itemIdentifier(for: path).flatMap(renderer.node) else { return false }
        return node.kind == .row ? node.props.opens : node.kind == .action && node.props.enabled
    }

    override func collectionView(_ view: UICollectionView, shouldHighlightItemAt path: IndexPath) -> Bool {
        collectionView(view, shouldSelectItemAt: path)
    }

    override func collectionView(_ view: UICollectionView, didSelectItemAt path: IndexPath) {
        guard let node = items.itemIdentifier(for: path).flatMap(renderer.node) else { return }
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
