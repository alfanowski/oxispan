import UIKit
import LinkPresentation
import Ferrux

/// Links LinkPresentation and registers the link preview cell.
public enum LinkPreviewViews {
    /// Call once, before the app starts.
    @MainActor public static func register() {
        Views.register(.linkPreview) { LinkPreviewContent() }
    }
}

/// The metadata already fetched, kept so a reused cell does not ask again.
@MainActor
private final class LinkMetadataCache {
    static let shared = LinkMetadataCache()
    private var metadata: [String: LPLinkMetadata] = [:]

    func get(_ url: URL) -> LPLinkMetadata? { metadata[url.absoluteString] }

    func put(_ value: LPLinkMetadata, for url: URL) {
        metadata[url.absoluteString] = value
    }
}

/// Carries fetched metadata from the provider's queue to the main one.
private struct MetadataBox: @unchecked Sendable {
    let metadata: LPLinkMetadata?
}

@MainActor
private final class LinkPreviewContent: UIView, ViewContent {
    var view: UIView { self }

    private let stack = UIStackView()
    private let linkView = LPLinkView(metadata: LPLinkMetadata())
    private let plain = UIButton(configuration: .plain())
    private var nodeId: NodeId?
    private var address: String?
    private var url: URL?
    private var provider: LPMetadataProvider?
    private var generation = 0
    private var paused = false

    override init(frame: CGRect) {
        super.init(frame: frame)
        stack.axis = .vertical
        stack.alignment = .fill
        stack.spacing = 0
        stack.translatesAutoresizingMaskIntoConstraints = false
        addSubview(stack)
        NSLayoutConstraint.activate([
            stack.leadingAnchor.constraint(equalTo: leadingAnchor),
            stack.trailingAnchor.constraint(equalTo: trailingAnchor),
            stack.topAnchor.constraint(equalTo: topAnchor),
            stack.bottomAnchor.constraint(equalTo: bottomAnchor),
        ])
        plain.contentHorizontalAlignment = .leading
        plain.configuration?.titleLineBreakMode = .byTruncatingMiddle
        plain.addAction(UIAction { [weak self] _ in self?.open() }, for: .touchUpInside)
        linkView.isHidden = true
        stack.addArrangedSubview(linkView)
        stack.addArrangedSubview(plain)
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError() }

    func show(_ props: Props, _ node: Node, send _: @escaping EventSink) {
        if nodeId != node.id {
            nodeId = node.id
            cancel()
            address = nil
            url = nil
        }
        guard props.address != address else { return }
        address = props.address
        url = props.address.flatMap(URL.init(string:))
        cancel()
        showPlain()
        if let url {
            if let metadata = LinkMetadataCache.shared.get(url) {
                show(metadata)
            } else if !paused {
                load(url)
            }
        }
    }

    func pause() {
        paused = true
        cancel()
    }

    func resume() {
        paused = false
        guard linkView.isHidden, let url else { return }
        if let metadata = LinkMetadataCache.shared.get(url) {
            show(metadata)
        } else {
            load(url)
        }
    }

    private func load(_ url: URL) {
        cancel()
        let token = generation
        let provider = LPMetadataProvider()
        self.provider = provider
        provider.startFetchingMetadata(for: url) { [weak self] metadata, _ in
            let box = MetadataBox(metadata: metadata)
            Task { @MainActor [weak self] in
                guard let self, self.generation == token else { return }
                self.provider = nil
                if let metadata = box.metadata {
                    LinkMetadataCache.shared.put(metadata, for: url)
                    self.show(metadata)
                } else {
                    self.showPlain()
                }
            }
        }
    }

    private func cancel() {
        generation += 1
        provider?.cancel()
        provider = nil
    }

    private func showPlain() {
        linkView.isHidden = true
        plain.isHidden = false
        plain.configuration?.title = address
        plain.accessibilityLabel = address
        invalidateIntrinsicContentSize()
    }

    private func show(_ metadata: LPLinkMetadata) {
        linkView.metadata = metadata
        linkView.isHidden = false
        plain.isHidden = true
        linkView.invalidateIntrinsicContentSize()
        invalidateIntrinsicContentSize()
        setNeedsLayout()
        superview?.setNeedsLayout()
    }

    private func open() {
        if let url { UIApplication.shared.open(url) }
    }
}
