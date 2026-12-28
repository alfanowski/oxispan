import UIKit

/// A page controller, whatever holds its content.
@MainActor
protocol PageScreen: UIViewController, Owner {
    var node: Node { get }
    func reconcileSheet()
}

/// The controller for a page: a collection, or the one view that fills it.
@MainActor
func pageController(_ page: Node, renderer: Renderer) -> any PageScreen {
    if let content = page.pageFiller {
        ContentController(page, content: content, renderer: renderer)
    } else {
        PageController(page, renderer: renderer)
    }
}

/// `Page` filled by one view word, edge to edge under the bars.
final class ContentController: UIViewController, PageScreen {
    let node: Node
    private unowned let renderer: Renderer
    private let content: Node
    private let chrome: PageChrome
    private let host = ContentHost()

    init(_ node: Node, content: Node, renderer: Renderer) {
        (self.node, self.content, self.renderer) = (node, content, renderer)
        chrome = PageChrome(node, renderer: renderer)
        super.init(nibName: nil, bundle: nil)
        node.owner = self
        chrome.attach(self)
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError() }

    override func viewDidLoad() {
        super.viewDidLoad()
        view.keyboardLayoutGuide.followsUndockedKeyboard = true
        view.pin(host)
        show()
        chrome.reconcileNotice()
    }

    override func viewDidAppear(_ animated: Bool) {
        super.viewDidAppear(animated)
        chrome.reconcileSheet()
        chrome.reconcileNotice()
    }

    func update(_ changes: Changes) {
        let touched = chrome.update(changes)
        guard isViewLoaded else { return }
        if changes.arranged.contains(content.id) || touched.contains(where: { isUnder($0, content) }) {
            show()
        }
        chrome.reconcileSheet()
        chrome.reconcileNotice()
    }

    func reconcileSheet() {
        chrome.reconcileSheet()
    }

    private func show() {
        host.show(content.revealedContent(), boxed: false)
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
}

extension Node {
    /// The view word that fills this page, as this system presents it.
    var pageFiller: Node? {
        guard let child = children.first(where: { $0.kind.fillsPage }),
              let presented = child.presented,
              presented.kind.fillsPage
        else { return nil }
        return presented
    }
}

extension Kind {
    /// Whether this word fills a page when it is alone in it.
    var fillsPage: Bool {
        switch self {
        case .web, .video, .map, .drawing: true
        default: false
        }
    }
}
