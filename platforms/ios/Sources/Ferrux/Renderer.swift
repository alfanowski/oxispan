import UIKit

/// Keeps a window equal to what the app says.
@MainActor
final class Renderer: Owner {
    private let window: UIWindow
    private let tree = Tree()
    private var core: Core?

    init(window: UIWindow) {
        self.window = window
        tree.root.owner = self
        core = Core { [weak self] batch in self?.tree.apply(batch) }
    }

    func node(_ id: NodeId) -> Node? { tree[id] }

    func send(_ event: Event) { core?.send(event) }

    func update(_ changes: Changes) {
        guard changes.arranged.contains(tree.root.id), let node = tree.root.children.first(where: { _ in true })
        else { return }
        window.rootViewController = controller(for: node)
        window.makeKeyAndVisible()
    }

    func controller(for node: Node) -> UIViewController {
        switch node.kind {
        case .tabs: TabsController(node, renderer: self)
        case .stack: StackController(node, renderer: self)
        case .page: PageController(node, renderer: self)
        case .pages: PagesController(node, renderer: self)
        case .split: SplitController(node, renderer: self)
        default: fatalError("Ferrux: a \(node.kind) is not a screen")
        }
    }

    /// Does `action`, after its question if it has one.
    func perform(
        _ action: Node,
        from controller: UIViewController,
        source: (any UIPopoverPresentationControllerSourceItem)?,
        completion: ((Bool) -> Void)? = nil
    ) {
        let id = action.id
        guard let question = action.child(.confirm) else {
            send(.activated(id))
            completion?(true)
            return
        }
        let alert = UIAlertController(
            title: question.props.title,
            message: question.props.detail,
            preferredStyle: source == nil || completion != nil ? .alert : .actionSheet
        )
        let style: UIAlertAction.Style = action.props.role == .destructive ? .destructive : .default
        alert.addAction(UIAlertAction(title: action.props.title, style: style) { [weak self] _ in
            self?.send(.activated(id))
            completion?(true)
        })
        alert.addAction(UIAlertAction(title: Words.cancel, style: .cancel) { _ in
            completion?(false)
        })
        alert.popoverPresentationController?.sourceItem = source
        controller.present(alert, animated: true)
    }

    /// The system's own form of `node`, an action or a menu.
    func element(for node: Node, in controller: UIViewController, source: @escaping () -> (any UIPopoverPresentationControllerSourceItem)?) -> UIMenuElement {
        let (props, image) = (node.props, node.props.symbol?.image)
        if node.kind == .menu {
            return UIMenu(title: props.title, image: image, children: elements(of: node, in: controller, source: source))
        }
        let element = UIAction(
            title: props.title,
            image: image,
            attributes: [props.enabled ? [] : .disabled, props.role == .destructive ? .destructive : []]
        ) { [weak self, weak controller, weak node] _ in
            guard let self, let controller, let node else { return }
            perform(node, from: controller, source: source())
        }
        element.accessibilityHint = props.tip
        return element
    }

    func elements(of menu: Node, in controller: UIViewController, source: @escaping () -> (any UIPopoverPresentationControllerSourceItem)?) -> [UIMenuElement] {
        menu.children.map { element(for: $0, in: controller, source: source) }
    }

    /// What a page shows when it has no content: a stand-in, perhaps with an action.
    func standInConfiguration(_ node: Node, controller: UIViewController) -> UIContentUnavailableConfiguration {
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
            content.buttonProperties.primaryAction = element(for: action, in: controller) { nil } as? UIAction
        }
        return content
    }
}

/// The few words that are the renderer's own, translated by the system.
enum Words {
    static let cancel = Bundle(for: UIApplication.self).localizedString(forKey: "Cancel", value: "Cancel", table: nil)
    static let dismiss = Bundle(for: UIApplication.self).localizedString(forKey: "Dismiss", value: "Dismiss", table: nil)
}
