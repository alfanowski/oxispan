import UIKit

/// `Page`: one screen of content, as a collection view of the nodes under it.
final class PageController: UICollectionViewController, PageScreen {
    let node: Node
    private unowned let renderer: Renderer
    private let chrome: PageChrome
    private var items: UICollectionViewDiffableDataSource<NodeId, NodeId>!
    private var sections: [Node] = []
    /// Which sections have a header and a footer on the screen.
    private var labels: [NodeId: Labels] = [:]
    private weak var fontPickerNode: Node?

    init(_ node: Node, renderer: Renderer) {
        (self.node, self.renderer) = (node, renderer)
        chrome = PageChrome(node, renderer: renderer)
        super.init(collectionViewLayout: UICollectionViewLayout())
        node.owner = self
        chrome.attach(self)
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError() }

    override func viewDidLoad() {
        super.viewDidLoad()
        collectionView.selfSizingInvalidation = .enabledIncludingConstraints
        collectionView.keyboardDismissMode = .interactive
        collectionView.collectionViewLayout = UICollectionViewCompositionalLayout { [weak self] index, environment in
            self?.layout(ofSection: index, in: environment)
        }
        registerCells()
        arrangeContent(animated: false)
        view.keyboardLayoutGuide.followsUndockedKeyboard = true
        syncRefresh()
        chrome.reconcileNotice()
    }

    override func viewDidAppear(_ animated: Bool) {
        super.viewDidAppear(animated)
        chrome.reconcileSheet()
        syncRefresh()
        chrome.reconcileNotice()
    }

    func reconcileSheet() {
        chrome.reconcileSheet()
    }

    func update(_ changes: Changes) {
        let touched = chrome.update(changes)
        guard isViewLoaded else { return }
        if touched.contains(where: { needsArranging($0, changes) }) || standIn(among: touched) {
            arrangeContent(animated: view.window != nil, changed: changes.said.union(changes.arranged))
        } else {
            refresh(changes.said.union(changes.arranged))
        }
        chrome.reconcileSheet()
        syncRefresh()
        chrome.reconcileNotice()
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
            return
        }
        if collectionView.refreshControl == nil {
            let control = UIRefreshControl()
            control.addAction(UIAction { [weak self] _ in self?.pullToRefresh() }, for: .valueChanged)
            collectionView.refreshControl = control
        }
        guard let control = collectionView.refreshControl else { return }
        if refreshable.contains(where: { $0.props.refreshing == true }) {
            if !control.isRefreshing { control.beginRefreshing() }
        } else if control.isRefreshing {
            control.endRefreshing()
        }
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
        for section in sections {
            snapshot.appendItems(section.children.compactMap { $0.presented?.id }, toSection: section.id)
        }
        snapshot.reconfigureItems(shownItems(among: changed, in: before))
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
        let shown = shownItems(among: changed, in: snapshot)
        guard !shown.isEmpty else { return }
        snapshot.reconfigureItems(shown)
        items.apply(snapshot, animatingDifferences: false)
    }

    /// The items on screen that `changed` touches, including through children.
    private func shownItems(
        among changed: Set<NodeId>,
        in snapshot: NSDiffableDataSourceSnapshot<NodeId, NodeId>
    ) -> [NodeId] {
        Array(Set(changed.compactMap(itemHolding).filter { snapshot.indexOfItem($0) != nil }))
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
        let editor = cells(EditorCell.self)
        let stepper = cells(StepperCell.self), calendar = cells(CalendarCell.self), color = cells(ColorCell.self)
        let fontPicker = cells(FontPickerCell.self), filters = cells(FiltersCell.self), tokens = cells(TokensCell.self)
        let toggleAction = cells(ToggleActionCell.self), paste = cells(PasteCell.self), custom = cells(CustomCell.self)
        let optional = cells(OptionalCell.self)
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
        return switch node.kind {
        case .row: node.props.opens
        case .action: node.props.enabled && node.props.on == nil
        case .fontPicker: true
        default: false
        }
    }

    override func collectionView(_ view: UICollectionView, shouldHighlightItemAt path: IndexPath) -> Bool {
        collectionView(view, shouldSelectItemAt: path)
    }

    override func collectionView(_ view: UICollectionView, didSelectItemAt path: IndexPath) {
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

    /// A row's actions in a grid or a carousel, where there is no swipe.
    override func collectionView(
        _: UICollectionView,
        contextMenuConfigurationForItemsAt indexPaths: [IndexPath],
        point _: CGPoint
    ) -> UIContextMenuConfiguration? {
        guard indexPaths.count == 1, let path = indexPaths.first,
              let row = items.itemIdentifier(for: path).flatMap(renderer.node),
              row.kind == .row, row.parent?.kind == .grid || row.parent?.kind == .carousel
        else { return nil }
        let actions = row.children.filter { $0.kind == .action && $0.props.enabled }
        guard !actions.isEmpty else { return nil }
        return UIContextMenuConfiguration(identifier: nil, previewProvider: nil) { [weak self] _ in
            guard let self else { return nil }
            return UIMenu(children: actions.map { renderer.element(for: $0, in: self, source: { nil }) })
        }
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

extension PageController: UIFontPickerViewControllerDelegate {
    func fontPickerViewControllerDidPickFont(_ viewController: UIFontPickerViewController) {
        let node = fontPickerNode
        fontPickerNode = nil
        if let node,
           let family = viewController.selectedFontDescriptor?.fontAttributes[.family] as? String,
           !family.isEmpty
        {
            node.props.font = family
            renderer.send(.fontPicked(node.id, family))
            refresh([node.id])
        }
        viewController.dismiss(animated: true) { [weak self] in self?.reconcileSheet() }
    }

    func fontPickerViewControllerDidCancel(_ viewController: UIFontPickerViewController) {
        fontPickerNode = nil
        viewController.dismiss(animated: true) { [weak self] in self?.reconcileSheet() }
    }
}

/// `Sheet`: a page presented over another.
final class SheetController: UINavigationController, UIAdaptivePresentationControllerDelegate {
    let node: Node
    private let onLeave: () -> Void

    init(_ node: Node, renderer: Renderer, onLeave: @escaping () -> Void) {
        (self.node, self.onLeave) = (node, onLeave)
        super.init(nibName: nil, bundle: nil)
        guard let page = node.child(.page) else { fatalError("Oxispan: a sheet has no page") }
        let controller = pageController(page, renderer: renderer)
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
