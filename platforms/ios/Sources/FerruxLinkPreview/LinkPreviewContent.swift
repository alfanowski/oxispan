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

/// The metadata already fetched, bounded by NSCache, with one task for each
/// address. A task fills the cache even when the view that asked is gone.
@MainActor
private final class LinkMetadataCache {
    static let shared = LinkMetadataCache()

    private let cache: NSCache<NSString, LPLinkMetadata> = {
        let cache = NSCache<NSString, LPLinkMetadata>()
        cache.countLimit = 64
        return cache
    }()
    private var tasks: [String: Task<MetadataBox, Never>] = [:]

    func metadata(for url: URL) -> LPLinkMetadata? {
        cache.object(forKey: url.absoluteString as NSString)
    }

    func task(for url: URL) -> Task<MetadataBox, Never> {
        let key = url.absoluteString
        if let task = tasks[key] { return task }
        let task = Task { [weak self] in
            let box = await Self.fetch(url)
            if let metadata = box.metadata {
                self?.cache.setObject(metadata, forKey: key as NSString)
            }
            self?.tasks[key] = nil
            return box
        }
        tasks[key] = task
        return task
    }

    private static func fetch(_ url: URL) async -> MetadataBox {
        await withCheckedContinuation { continuation in
            let provider = Provider()
            let resume = Resume(continuation)
            provider.provider.startFetchingMetadata(for: url) { metadata, _ in
                _ = provider
                resume.resume(MetadataBox(metadata: metadata))
            }
        }
    }
}

/// Carries fetched metadata from the provider's queue to the main one.
private struct MetadataBox: @unchecked Sendable {
    let metadata: LPLinkMetadata?
}

/// Keeps the provider alive until its completion runs.
private final class Provider: @unchecked Sendable {
    let provider = LPMetadataProvider()
}

/// Resumes a checked continuation from the provider's queue, once.
private final class Resume: @unchecked Sendable {
    private var continuation: CheckedContinuation<MetadataBox, Never>?

    init(_ continuation: CheckedContinuation<MetadataBox, Never>) {
        self.continuation = continuation
    }

    func resume(_ box: MetadataBox) {
        continuation?.resume(returning: box)
        continuation = nil
    }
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
        address = node.props.address
        url = address.flatMap(URL.init(string:))
        showPlain()
        guard let url else { return }
        if let metadata = LinkMetadataCache.shared.metadata(for: url) {
            show(metadata)
        } else {
            load(url)
        }
    }

    private func load(_ url: URL) {
        let task = LinkMetadataCache.shared.task(for: url)
        Task { [weak self] in
            let box = await task.value
            guard let self, self.url == url else { return }
            if let metadata = box.metadata {
                self.show(metadata)
            } else {
                self.showPlain()
            }
        }
    }

    private func showPlain() {
        linkView.isHidden = true
        plain.isHidden = false
        plain.configuration?.title = address
        plain.accessibilityLabel = address
    }

    private func show(_ metadata: LPLinkMetadata) {
        linkView.metadata = metadata
        linkView.isHidden = false
        plain.isHidden = true
    }

    private func open() {
        if let url { UIApplication.shared.open(url) }
    }
}
