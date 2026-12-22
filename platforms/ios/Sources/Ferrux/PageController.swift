import UIKit

/// `Page`: one screen of content, as a collection view of the nodes under it.
final class PageController: UICollectionViewController, Owner, PageScreen {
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
    }

    override func viewDidAppear(_ animated: Bool) {
        super.viewDidAppear(animated)
        chrome.reconcileSheet()
    }

    func update(_ changes: Changes) {
        let touched = chrome.update(changes)
        guard isViewLoaded else { return }
        if touched.contains(where: { needsArranging($0, changes) }) || standIn(among: touched) {
            arrangeContent(animated: view.window != nil, changed: changes.said)
        } else {
            refresh(changes.said)
        }
        chrome.reconcileSheet()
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
