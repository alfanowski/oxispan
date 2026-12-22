import UIKit

/// Keeps a window equal to what the app says.
@MainActor
final class Renderer: Owner {
    private let window: UIWindow
    private let tree = Tree()
    private let registry: Registry
    private let drawings: [String: any Drawing.Type]
    /// The ask screens open now, by the node that asked for them.
    private var asks: [NodeId: AskSession] = [:]
    private var core: Core?

    init(window: UIWindow, modules: [any Module.Type], drawings: [any Drawing.Type]) {
        for drawing in drawings { drawing.checkOrigin() }
        self.window = window
        registry = Registry(modules: modules)
        self.drawings = Dictionary(uniqueKeysWithValues: drawings.map { ($0.component, $0) })
        AskFiles.reset()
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

    /// Reports an edit under the field's own revision count.
    func textEdited(_ node: Node, _ text: String) {
        node.edits += 1
        node.props.text = text
        send(.textEdited(node.id, text, revision: node.edits))
    }

    func update(_ changes: Changes) {
        guard changes.arranged.contains(tree.root.id), let node = tree.root.firstChild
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
    func perform(
        _ action: Node,
        from controller: UIViewController,
        source: (any UIPopoverPresentationControllerSourceItem)?,
        after: (() -> Void)? = nil
    ) {
        let run: @MainActor () -> Void
        if let ask = action.child(.ask), let request = ask.props.request {
            guard asks[ask.id] == nil else { return }
            run = { [weak self, weak controller] in
                guard let self else { return }
                guard let controller else {
                    self.send(.answered(ask.id, .refused(.unavailable)))
                    return
                }
                self.ask(ask, request, from: controller, source: source)
            }
        } else {
            run = { [weak self, weak action] in
                guard let self, let action else { return }
                if action.kind == .action, action.props.on != nil {
                    self.toggle(action)
                } else {
                    self.send(.activated(action.id))
                }
                after?()
            }
        }
        if let question = action.child(.confirm) {
            confirm(question, action: action, from: controller, source: source, then: run)
        } else {
            run()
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
            guard let self else {
                AskFiles.discard(answer)
                return
            }
            asks[id] = nil
            send(.answered(id, answer))
        }
        asks[id] = session
        guard let screen = registry.screen(for: request) else {
            session.send(.refused(.unavailable))
            return
        }
        screen(session, controller)
    }

    /// The system control for an asking action, when its handler requires
    /// one of its own, such as the Apple sign-in button.
    func askControl(for action: Node, run: @escaping @MainActor () -> Void) -> UIControl? {
        guard let ask = action.child(.ask), let request = ask.props.request else { return nil }
        return registry.control(for: request, run: run)
    }

    /// Flips a toggle action and tells the core.
    func toggle(_ node: Node) {
        let on = !(node.props.on ?? false)
        node.props.on = on
        send(.toggled(node.id, on))
    }

    /// The system's own form of `node`, an action or a menu.
    func element(for node: Node, in controller: UIViewController, source: @escaping () -> (any UIPopoverPresentationControllerSourceItem)?) -> UIMenuElement {
        let (props, image) = (node.props, node.props.symbol?.image)
        if node.kind == .menu {
            return UIMenu(title: props.title, image: image, children: elements(of: node, in: controller, source: source))
        }
        if node.kind == .action, props.on != nil {
            return UIAction(
                title: props.title,
                image: image,
                attributes: props.enabled ? [] : [.disabled],
                state: props.on == true ? .on : .off
            ) { [weak self, weak controller, weak node] action in
                guard let self, let controller, let node else { return }
                self.perform(node, from: controller, source: source()) { [weak action, weak node] in
                    guard let action, let node else { return }
                    action.state = node.props.on == true ? .on : .off
                }
            }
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

extension Node {
    /// What iOS shows for this node: the node itself when iOS has the word,
    /// otherwise the child of its `Elsewhere`, or nothing. One rule, one place.
    var presented: Node? {
        guard !kind.hasIOSComponent else { return self }
        return child(.elsewhere)?.firstChild?.presented
    }

    /// The controller that owns this node's screen, if any.
    var controller: UIViewController? {
        var node = parent
        while let current = node {
            if let owner = current.owner as? UIViewController { return owner }
            node = current.parent
        }
        return nil
    }
}
