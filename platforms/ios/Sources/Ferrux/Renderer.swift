import UIKit

/// Keeps a window equal to what the app says.
@MainActor
final class Renderer: Owner {
    private let window: UIWindow?
    private let tree = Tree()
    private let registry: Registry
    private let drawings: [String: any Drawing.Type]
    /// The ask screens open now, by the node that asked for them.
    private var asks: [NodeId: AskSession] = [:]
    private var core: (any CoreSink)?
    private var saved: Data?

    init(
        window: UIWindow?,
        modules: [any Module.Type],
        drawings: [any Drawing.Type],
        kept: Data? = nil,
        sink: (any CoreSink)? = nil
    ) {
        for drawing in drawings { drawing.checkOrigin() }
        self.window = window
        registry = Registry(modules: modules)
        self.drawings = Dictionary(uniqueKeysWithValues: drawings.map { ($0.component, $0) })
        tree.renderer = self
        AskFiles.reset()
        tree.root.owner = self
        if let sink {
            core = sink
            saved = kept
        } else {
            let opened = openCore(kept: kept, drawings: drawings) { [weak self] batch in
                self?.apply(batch)
            }
            core = opened.sink
            saved = opened.saved
        }
    }

    isolated deinit {
        core?.stop()
    }

    func node(_ id: NodeId) -> Node? { tree[id] }

    func apply(_ batch: Batch) { tree.apply(batch) }

    /// Closes any ask whose node was removed, so its screen goes and it answers once.
    func forgotten(_ id: NodeId) {
        asks[id]?.cancel()
    }

    /// The view content of a word an optional module draws.
    func content(for node: Node) -> any ViewContent {
        registry.content(for: node)
    }

    /// The drawing that the app registered for `component`.
    func drawing(of component: String) -> any Drawing.Type {
        guard let drawing = drawings[component] else {
            fatalError("Ferrux: nothing draws \(component): `drawings` of the app has to return `Drawings.all`")
        }
        return drawing
    }

    func send(_ event: Event) { core?.send(event) }

    /// Asks the core for the kept bytes. A late save keeps the bytes of the one before, if any.
    func save() -> Data? {
        if let bytes = core?.save() { saved = bytes }
        return saved
    }

    /// Reports an edit under the field's own revision count.
    func textEdited(_ node: Node, _ text: String) {
        node.edits += 1
        node.props.text = text
        send(.textEdited(node.id, text, revision: node.edits))
    }

    func update(_ changes: Changes) {
        guard let window, changes.arranged.contains(tree.root.id), let node = tree.root.firstChild
        else { return }
        window.rootViewController = controller(for: node)
        window.makeKeyAndVisible()
    }

    func controller(for node: Node) -> UIViewController {
        switch node.kind {
        case .tabs: TabsController(node, renderer: self)
        case .stack: StackController(node, renderer: self)
        case .page: pageController(node, renderer: self)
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
        guard action.props.enabled else { return completion?(false) ?? () }
        let actionId = action.id
        let ask = action.child(.ask)
        // Its screen is open already.
        if let ask, asks[ask.id] != nil { return completion?(false) ?? () }
        let page = pageScreen(from: controller) ?? pageScreen(from: action.controller)
        let reconcile: @MainActor () -> Void = { [weak self, weak controller] in
            if let page { page.reconcileSheet() }
            else if let self { self.reconcileSheet(from: controller) }
        }
        let finish: @MainActor (Bool) -> Void = { performed in
            completion?(performed)
            reconcile()
        }
        let run: @MainActor () -> Void = { [weak self, weak controller] in
            guard let self, self.node(actionId) === action else { return finish(false) }
            if let ask {
                guard self.node(ask.id) === ask, self.asks[ask.id] == nil else { return finish(false) }
                self.open(ask, from: controller ?? page, source: source, page: page)
            } else if !self.fire(action) {
                return finish(false)
            }
            finish(true)
        }
        guard let question = action.child(.confirm) else { return run() }
        let alert = UIAlertController(
            title: question.props.title,
            message: question.props.detail,
            preferredStyle: source == nil ? .alert : .actionSheet
        )
        let style: UIAlertAction.Style = action.props.role == .destructive ? .destructive : .default
        alert.addAction(UIAlertAction(title: action.props.title, style: style) { [weak self, weak controller, weak alert] _ in
            guard let self else {
                afterGone(alert) { finish(false) }
                return
            }
            self.confirmed(
                action,
                ask: ask,
                alert: alert,
                from: controller,
                source: source,
                page: page,
                finish: finish
            )
        })
        alert.addAction(UIAlertAction(title: Words.cancel, style: .cancel) { [weak alert] _ in
            completion?(false)
            afterGone(alert, then: reconcile)
        })
        alert.popoverPresentationController?.sourceItem = source
        controller.present(alert, animated: true)
    }

    /// Applies the user's confirmation now, then finishes once its alert is gone.
    ///
    /// A sent action stays performed even if its node went away while the alert
    /// dismissed; an ask can only open while both its action and ask still exist.
    func confirmed(
        _ action: Node,
        ask: Node?,
        alert: UIViewController?,
        from controller: UIViewController?,
        source: (any UIPopoverPresentationControllerSourceItem)?,
        page: (any PageScreen)?,
        finish: @escaping @MainActor (Bool) -> Void
    ) {
        let ready: Bool
        if let ask {
            ready = node(action.id) === action && node(ask.id) === ask
        } else {
            ready = fire(action)
        }
        afterGone(alert) { [weak self] in
            guard let ask else { return finish(ready) }
            guard let self, ready,
                  self.node(action.id) === action,
                  self.node(ask.id) === ask,
                  self.asks[ask.id] == nil
            else { return finish(false) }
            self.open(ask, from: controller ?? page, source: source, page: page)
            finish(true)
        }
    }

    /// Performs an action that does not present anything, if its node is still there.
    private func fire(_ action: Node) -> Bool {
        guard node(action.id) === action else { return false }
        if action.kind == .action, action.props.on != nil {
            toggle(action)
        } else {
            send(.activated(action.id))
        }
        return true
    }

    /// Asks the page that owns `controller` whether a sheet can present now.
    private func pageScreen(from controller: UIViewController?) -> (any PageScreen)? {
        var current = controller
        while let candidate = current {
            if let page = candidate as? any PageScreen { return page }
            current = candidate.parent
        }
        return nil
    }

    private func reconcileSheet(from controller: UIViewController?) {
        pageScreen(from: controller)?.reconcileSheet()
    }

    /// Shows the system screen that `ask` wants, and answers on its node.
    private func open(
        _ ask: Node,
        from controller: UIViewController?,
        source: (any UIPopoverPresentationControllerSourceItem)?,
        page: (any PageScreen)?
    ) {
        let id = ask.id
        let page = page ?? pageScreen(from: controller)
        guard let request = ask.props.request, let controller, let screen = registry.screen(for: request) else {
            send(.answered(id, .refused(.unavailable)))
            page?.reconcileSheet()
            return
        }
        let session = AskSession(request, source: source) { [weak self, weak controller] answer in
            guard let self else {
                AskFiles.discard(answer)
                page?.reconcileSheet()
                return
            }
            asks[id] = nil
            send(.answered(id, answer))
            if let page { page.reconcileSheet() } else { reconcileSheet(from: controller) }
        }
        asks[id] = session
        screen(session, controller)
    }

    /// The system control for an asking action, when its handler requires
    /// one of its own, such as the Apple sign-in button.
    func askControl(for action: Node, run: @escaping @MainActor () -> Void) -> UIControl? {
        guard let ask = action.child(.ask), let request = ask.props.request,
              let control = registry.control(for: request, run: run)
        else { return nil }
        control.isEnabled = action.props.enabled
        control.accessibilityHint = action.props.tip
        control.toolTip = action.props.tip
        return control
    }

    /// Flips a toggle action and tells the core.
    func toggle(_ node: Node) {
        let on = !(node.props.on ?? false)
        node.props.on = on
        send(.toggled(node.id, on))
    }

    /// The attributes every action's `UIAction` carries, from the same props.
    func actionAttributes(_ props: Props) -> UIMenuElement.Attributes {
        var attributes: UIMenuElement.Attributes = []
        if !props.enabled { attributes.insert(.disabled) }
        if props.role == .destructive { attributes.insert(.destructive) }
        return attributes
    }

    /// The system's own form of `node`, an action or a menu.
    func element(for node: Node, in controller: UIViewController, source: @escaping () -> (any UIPopoverPresentationControllerSourceItem)?) -> UIMenuElement {
        let (props, image) = (node.props, node.props.symbol?.image)
        if node.kind == .menu {
            return UIMenu(title: props.title, image: image, children: elements(of: node, in: controller, source: source))
        }
        let element: UIAction
        if node.kind == .action, props.on != nil {
            element = UIAction(
                title: props.title,
                image: image,
                attributes: actionAttributes(props),
                state: props.on == true ? .on : .off
            ) { [weak self, weak controller, weak node] action in
                guard let self, let controller, let node else { return }
                self.perform(node, from: controller, source: source()) { [weak action, weak node] _ in
                    guard let action, let node else { return }
                    action.state = node.props.on == true ? .on : .off
                }
            }
        } else {
            element = UIAction(
                title: props.title,
                image: image,
                attributes: actionAttributes(props)
            ) { [weak self, weak controller, weak node] _ in
                guard let self, let controller, let node else { return }
                perform(node, from: controller, source: source())
            }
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

/// The few words that are the renderer's own. Each key exists in UIKitCore's
/// `Localizable.loctable`, verified in the iOS simulator runtime, so UIKit
/// translates it; anything else would stay English.
package enum Words {
    package static let cancel = localized("Cancel")
    package static let dismiss = localized("Dismiss")
    package static let refresh = localized("Refresh")

    private static func localized(_ value: String) -> String {
        Bundle(for: UIApplication.self).localizedString(forKey: value, value: value, table: nil)
    }
}

extension Node {
    /// What iOS shows for this node: the node itself when iOS has the word,
    /// otherwise the child of its `Elsewhere`, or nothing. One rule, one place.
    var presented: Node? {
        guard !kind.hasIOSComponent else { return self }
        return child(.elsewhere)?.firstChild?.presented
    }
}
