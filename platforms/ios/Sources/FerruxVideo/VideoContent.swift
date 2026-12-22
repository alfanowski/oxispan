import UIKit
import AVKit
import Ferrux

/// Links AVKit and registers the video cell.
public enum VideoViews {
    /// Call once, before the app starts.
    @MainActor public static func register() {
        Views.register(.video) { VideoContent() }
    }
}

@MainActor
private final class VideoContent: UIView, ViewContent {
    var view: UIView { self }

    private let controller = AVPlayerViewController()
    private var player: AVPlayer?
    private var observation: NSKeyValueObservation?
    private var endObserver: NSObjectProtocol?
    private weak var node: Node?
    private var nodeId: NodeId?
    private var send: EventSink?
    private var source: Source?
    private var parentController: UIViewController?
    private var attached = false
    private var paused = false
    private var desired = false

    override init(frame: CGRect) {
        super.init(frame: frame)
        controller.allowsPictureInPicturePlayback = true
        controller.canStartPictureInPictureAutomaticallyFromInline = true
        let ratio = heightAnchor.constraint(equalTo: widthAnchor, multiplier: 9.0 / 16.0)
        ratio.priority = .required - 1
        ratio.isActive = true
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError() }

    func show(_ props: Props, _ node: Node, send: @escaping EventSink) {
        self.send = send
        self.node = node
        if nodeId != node.id {
            nodeId = node.id
            clearPlayer()
            source = nil
        }
        if props.source != source {
            setSource(props.source)
        }
        desired = props.playing
        controller.view.accessibilityLabel = props.title
        if !paused {
            attachIfPossible()
            applyPlayback()
        }
    }

    func pause() {
        paused = true
        player?.pause()
        detach()
    }

    func resume() {
        paused = false
        attachIfPossible()
        applyPlayback()
    }

    private func setSource(_ next: Source?) {
        clearPlayer()
        source = next
        guard let next else { return }
        let url: URL? = switch next {
        case .asset(let name): Bundle.main.url(forResource: name, withExtension: nil)
        case .url(let address): URL(string: address)
        }
        guard let url else { return }
        let item = AVPlayerItem(url: url)
        let player = AVPlayer(playerItem: item)
        self.player = player
        controller.player = player
        observation = player.observe(\.timeControlStatus, options: [.new]) { [weak self] _, _ in
            Task { @MainActor [weak self] in self?.playbackChanged() }
        }
        endObserver = NotificationCenter.default.addObserver(
            forName: AVPlayerItem.didPlayToEndTimeNotification,
            object: item,
            queue: .main
        ) { [weak self] _ in
            Task { @MainActor [weak self] in self?.ended() }
        }
    }

    private func clearPlayer() {
        observation?.invalidate()
        observation = nil
        if let endObserver {
            NotificationCenter.default.removeObserver(endObserver)
            self.endObserver = nil
        }
        player?.pause()
        controller.player = nil
        player = nil
        source = nil
    }

    private func attachIfPossible() {
        guard let node, let parent = node.controller else { return }
        if attached, parentController === parent { return }
        detach()
        parent.addChild(controller)
        addSubview(controller.view)
        controller.view.translatesAutoresizingMaskIntoConstraints = false
        NSLayoutConstraint.activate([
            controller.view.leadingAnchor.constraint(equalTo: leadingAnchor),
            controller.view.trailingAnchor.constraint(equalTo: trailingAnchor),
            controller.view.topAnchor.constraint(equalTo: topAnchor),
            controller.view.bottomAnchor.constraint(equalTo: bottomAnchor),
        ])
        controller.didMove(toParent: parent)
        attached = true
        parentController = parent
    }

    private func detach() {
        guard attached else { return }
        controller.willMove(toParent: nil)
        controller.view.removeFromSuperview()
        controller.removeFromParent()
        attached = false
        parentController = nil
    }

    private func applyPlayback() {
        guard let player else { return }
        if desired && !paused {
            if player.timeControlStatus == .paused { player.play() }
        } else if player.timeControlStatus != .paused {
            player.pause()
        }
    }

    private func playbackChanged() {
        guard let player, let node, node.id == nodeId else { return }
        let playing = player.timeControlStatus != .paused
        guard playing != node.props.playing else { return }
        node.props.playing = playing
        desired = playing
        send?(.played(node.id, playing))
    }

    private func ended() {
        desired = false
        guard let node, node.id == nodeId, node.props.playing else { return }
        node.props.playing = false
        send?(.played(node.id, false))
    }

    isolated deinit {
        clearPlayer()
        detach()
    }
}
