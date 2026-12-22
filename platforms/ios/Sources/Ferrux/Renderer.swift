import UIKit

/// Keeps a window equal to what the app says.
@MainActor
final class Renderer: Owner {
    private let window: UIWindow
    private let tree = Tree()
    private let registry: Registry
    /// The ask screens open now, by the node that asked for them.
    private var asks: [NodeId: AskSession] = [:]
    private var core: Core?

    init(window: UIWindow, modules: [any Module.Type]) {
        self.window = window
        registry = Registry(modules: modules)
        AskFiles.reset()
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
        default: fatalError("Ferrux: a \(node.kind) is not a screen")
        }
    }

    /// Does `action`, after its question if it has one.
    func perform(_ action: Node, from controller: UIViewController, source: (any UIPopoverPresentationControllerSourceItem)?) {
        let id = action.id
        if let ask = action.child(.ask) {
            guard asks[ask.id] == nil else { return }
            if let request = ask.props.request {
                let present: @MainActor () -> Void = { [weak self, weak controller] in
                    guard let self else { return }
                    guard let controller else {
                        self.send(.answered(ask.id, .refused(.unavailable)))
                        return
                    }
                    self.ask(ask, request, from: controller, source: source)
                }
                if let question = action.child(.confirm) {
                    confirm(question, action: action, from: controller, source: source, then: present)
                } else {
                    present()
                }
                return
            }
        }
        let done: @MainActor () -> Void = { [weak self] in
            guard let self else { return }
            self.send(.activated(id))
        }
        if let question = action.child(.confirm) {
            confirm(question, action: action, from: controller, source: source, then: done)
        } else {
            done()
        }
    }

    private func confirm(
        _ question: Node,
        action: Node,
        from controller: UIViewController,
        source: (any UIPopoverPresentationControllerSourceItem)?,
        then: @escaping @MainActor () -> Void
    ) {
        let alert = UIAlertController(
            title: question.props.title,
            message: question.props.detail,
            preferredStyle: source == nil ? .alert : .actionSheet
        )
        let style: UIAlertAction.Style = action.props.role == .destructive ? .destructive : .default
        alert.addAction(UIAlertAction(title: action.props.title, style: style) { _ in then() })
        alert.addAction(UIAlertAction(title: Words.cancel, style: .cancel))
        alert.popoverPresentationController?.sourceItem = source
        controller.present(alert, animated: true)
    }

    /// Shows the system screen for `request`, answering on `ask`'s node.
    private func ask(
        _ ask: Node,
        _ request: AskRequest,
        from controller: UIViewController,
        source: (any UIPopoverPresentationControllerSourceItem)?
    ) {
        let id = ask.id
        guard asks[id] == nil else { return }
        let session = AskSession(request, source: source) { [weak self] answer in
            self?.asks[id] = nil
            self?.send(.answered(id, answer))
        }
        asks[id] = session
        guard let screen = registry.screen(for: request) else {
            session.send(.refused(.unavailable))
            return
        }
        screen(session, controller)
    }

    /// The system control for an asking action, when its presenter requires
    /// one of its own, such as the Apple sign-in button.
    func askControl(for action: Node, run: @escaping @MainActor () -> Void) -> UIControl? {
        guard let ask = action.child(.ask), let request = ask.props.request else { return nil }
        return registry.control(for: request, run: run)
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
