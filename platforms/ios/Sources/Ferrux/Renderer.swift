import UIKit

/// Keeps a window equal to what the app says.
@MainActor
final class Renderer: Owner {
    private let window: UIWindow
    private let tree = Tree()
    private let drawings: [String: any Drawing.Type]
    private var core: Core?

    init(window: UIWindow, drawings: [any Drawing.Type]) {
        for drawing in drawings { drawing.checkOrigin() }
        self.window = window
        self.drawings = Dictionary(uniqueKeysWithValues: drawings.map { ($0.component, $0) })
        tree.root.owner = self
        core = Core { [weak self] batch in self?.tree.apply(batch) }
    }

    func node(_ id: NodeId) -> Node? { tree[id] }

    /// The drawing that the app registered for `component`.
    func drawing(of component: String) -> any Drawing.Type {
        guard let drawing = drawings[component] else {
            fatalError("Ferrux: nothing draws \(component): `drawings` of the app has to return `Drawings.all`")
        }
        return drawing
    }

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
        default: fatalError("Ferrux: a \(node.kind) is not a screen")
        }
    }

    /// Does `action`, after its question if it has one.
    func perform(_ action: Node, from controller: UIViewController, source: (any UIPopoverPresentationControllerSourceItem)?) {
        let id = action.id
        guard let question = action.child(.confirm) else { return send(.activated(id)) }
        let alert = UIAlertController(
            title: question.props.title,
            message: question.props.detail,
            preferredStyle: source == nil ? .alert : .actionSheet
        )
        let style: UIAlertAction.Style = action.props.role == .destructive ? .destructive : .default
        alert.addAction(UIAlertAction(title: action.props.title, style: style) { [weak self] _ in
            self?.send(.activated(id))
        })
        alert.addAction(UIAlertAction(title: Words.cancel, style: .cancel))
        alert.popoverPresentationController?.sourceItem = source
        controller.present(alert, animated: true)
    }

    /// The system's own form of `node`, an action or a menu.
    func element(for node: Node, in controller: UIViewController, source: @escaping () -> (any UIPopoverPresentationControllerSourceItem)?) -> UIMenuElement {
        let (props, image) = (node.props, node.props.symbol?.image)
        if node.kind == .menu {
            return UIMenu(title: props.title, image: image, children: elements(of: node, in: controller, source: source))
        }
        return UIAction(
            title: props.title,
            image: image,
            attributes: [props.enabled ? [] : .disabled, props.role == .destructive ? .destructive : []]
        ) { [weak self, weak controller, weak node] _ in
            guard let self, let controller, let node else { return }
            perform(node, from: controller, source: source())
        }
    }

    func elements(of menu: Node, in controller: UIViewController, source: @escaping () -> (any UIPopoverPresentationControllerSourceItem)?) -> [UIMenuElement] {
        menu.children.map { element(for: $0, in: controller, source: source) }
    }
}

/// The few words that are the renderer's own, translated by the system.
enum Words {
    static let cancel = Bundle(for: UIApplication.self).localizedString(forKey: "Cancel", value: "Cancel", table: nil)
}
