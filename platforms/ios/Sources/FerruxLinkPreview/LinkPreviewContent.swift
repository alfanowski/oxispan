import UIKit
import LinkPresentation
import Ferrux

/// Links LinkPresentation and registers the link preview cell.
public enum LinkPreviewViews {
    /// Call once, before the app starts.
    @MainActor public static func register() {
        Views.register(.linkPreview) { LinkPreviewContent(node: $0) }
    }
}

/// The metadata already fetched, bounded by NSCache, with one fetch at a time
/// for each address.
@MainActor
private final class LinkMetadataCache {
    static let shared = LinkMetadataCache()
    private struct Fetch {
        let provider: LPMetadataProvider
        var waiters: [UUID: @MainActor (LPLinkMetadata?) -> Void]
    }

    private let cache: NSCache<NSString, LPLinkMetadata> = {
        let cache = NSCache<NSString, LPLinkMetadata>()
        cache.countLimit = 64
        return cache
    }()
    private var fetching: [String: Fetch] = [:]

    func metadata(for url: URL) -> LPLinkMetadata? {
        cache.object(forKey: url.absoluteString as NSString)
    }

    /// Calls `then` with the metadata, joining a fetch already under way for
    /// the same address. Returns the token to cancel this waiter.
    func load(_ url: URL, then: @escaping @MainActor (LPLinkMetadata?) -> Void) -> UUID? {
        if let metadata = metadata(for: url) {
            then(metadata)
            return nil
        }
        let key = url.absoluteString
        let id = UUID()
        if var fetch = fetching[key] {
            fetch.waiters[id] = then
            fetching[key] = fetch
            return id
        }
        let provider = LPMetadataProvider()
        fetching[key] = Fetch(provider: provider, waiters: [id: then])
        provider.startFetchingMetadata(for: url) { [weak self] metadata, _ in
            let box = MetadataBox(metadata: metadata)
            Task { @MainActor [weak self] in
                guard let self, let fetch = self.fetching.removeValue(forKey: key) else { return }
                if let metadata = box.metadata {
                    self.cache.setObject(metadata, forKey: key as NSString)
                }
                for waiter in fetch.waiters.values { waiter(box.metadata) }
            }
        }
        return id
    }

    /// Stops waiting for one preview; cancels the fetch when nobody else waits.
    func cancel(_ id: UUID, for url: URL) {
        let key = url.absoluteString
        guard var fetch = fetching[key] else { return }
        fetch.waiters[id] = nil
        if fetch.waiters.isEmpty {
            fetching[key] = nil
            fetch.provider.cancel()
        } else {
            fetching[key] = fetch
        }
    }
}

/// Carries fetched metadata from the provider's queue to the main one.
private struct MetadataBox: @unchecked Sendable {
    let metadata: LPLinkMetadata?
}

@MainActor
private final class LinkPreviewContent: ViewContent {
    let view: UIView
    var ratio: CGFloat? { nil }

    private weak var node: Node?
    private let stack = UIStackView()
    private let linkView = LPLinkView(metadata: LPLinkMetadata())
    private let plain = UIButton(configuration: .plain())
    private var address: String?
    private var url: URL?
    private var request: (id: UUID, url: URL)?
    private var active = false

    init(node: Node) {
        self.node = node
        view = stack
        stack.axis = .vertical
        stack.alignment = .fill
        stack.spacing = 0
        plain.contentHorizontalAlignment = .leading
        plain.configuration?.titleLineBreakMode = .byTruncatingMiddle
        plain.addAction(UIAction { [weak self] _ in self?.open() }, for: .touchUpInside)
        linkView.isHidden = true
        stack.addArrangedSubview(linkView)
        stack.addArrangedSubview(plain)
    }

    func show() {
        guard let node, node.props.address != address else { return }
        cancel()
        address = node.props.address
        url = address.flatMap(URL.init(string:))
        showPlain()
        if active { update() }
    }

    func pause() {
        active = false
        cancel()
    }

    func resume() {
        active = true
        guard linkView.isHidden else { return }
        update()
    }

    private func update() {
        guard let url else {
            showPlain()
            return
        }
        if let metadata = LinkMetadataCache.shared.metadata(for: url) {
            show(metadata)
        } else {
            load(url)
        }
    }

    private func load(_ url: URL) {
        cancel()
        let id = LinkMetadataCache.shared.load(url) { [weak self] metadata in
            guard let self, self.url == url, self.active else { return }
            self.request = nil
            if let metadata {
                self.show(metadata)
            } else {
                self.showPlain()
            }
        }
        if let id { request = (id, url) }
    }

    private func cancel() {
        guard let request else { return }
        LinkMetadataCache.shared.cancel(request.id, for: request.url)
        self.request = nil
    }

    private func showPlain() {
        linkView.isHidden = true
        plain.isHidden = false
        plain.configuration?.title = address
        plain.accessibilityLabel = address
        view.invalidateIntrinsicContentSize()
    }

    private func show(_ metadata: LPLinkMetadata) {
        linkView.metadata = metadata
        linkView.isHidden = false
        plain.isHidden = true
        linkView.invalidateIntrinsicContentSize()
        view.invalidateIntrinsicContentSize()
        view.setNeedsLayout()
        view.superview?.setNeedsLayout()
    }

    private func open() {
        if let url { UIApplication.shared.open(url) }
    }
}
