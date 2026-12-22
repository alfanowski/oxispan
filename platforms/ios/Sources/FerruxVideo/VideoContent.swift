import UIKit
import AVKit
import Ferrux

/// Links AVKit and registers the video cell.
public enum VideoViews {
    /// Call once, before the app starts.
    @MainActor public static func register() {
        Views.register(.video) { VideoContent(node: $0) }
    }
}

@MainActor
private final class VideoContent: UIView, ViewContent, @MainActor AVPlayerViewControllerDelegate {
    var view: UIView { self }
    var ratio: CGFloat? { 9.0 / 16.0 }

    private weak var node: Node?
    private let controller = AVPlayerViewController()
    private var player: AVPlayer?
    private var source: Source?
    private var observation: NSKeyValueObservation?
    private var endObserver: NSObjectProtocol?
    private var controllerConstraints: [NSLayoutConstraint] = []
    private var desired = false
    private var visible = false
    private var ended = false
    private var fullScreen = false
    private var pictureInPicture = false

    init(node: Node) {
        self.node = node
        super.init(frame: .zero)
        controller.delegate = self
        controller.allowsPictureInPicturePlayback = true
        controller.canStartPictureInPictureAutomaticallyFromInline = true
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError() }

    func show() {
        guard let node else { return }
        let props = node.props
        desired = props.playing
        controller.view.accessibilityLabel = props.title
        if props.source != source { setSource(props.source) }
        applyPlayback()
    }

    func pause() {
        visible = false
        // Full screen and Picture in Picture belong to the user; leaving the
        // cell is not leaving the video.
        guard !presentedExternally else { return }
        pauseForOffscreen()
    }

    func resume() {
        visible = true
        guard !presentedExternally else { return }
        attachIfPossible()
        applyPlayback()
    }

    private var presentedExternally: Bool { fullScreen || pictureInPicture }

    private func pauseForOffscreen() {
        player?.pause()
        detach()
    }

    private func presentationChanged() {
        guard visible else {
            pauseForOffscreen()
            return
        }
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
        ended = false
        observation = player.observe(\.timeControlStatus, options: [.new]) { [weak self] _, _ in
            Task { @MainActor [weak self] in self?.playbackChanged() }
        }
        endObserver = NotificationCenter.default.addObserver(
            forName: AVPlayerItem.didPlayToEndTimeNotification,
            object: item,
            queue: .main
        ) { [weak self] _ in
            Task { @MainActor [weak self] in self?.endedPlayback() }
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
        ended = false
    }

    private func attachIfPossible() {
        guard controller.parent == nil, let parent = node?.controller else { return }
        parent.addChild(controller)
        controller.view.translatesAutoresizingMaskIntoConstraints = false
        addSubview(controller.view)
        let constraints = [
            controller.view.leadingAnchor.constraint(equalTo: leadingAnchor),
            controller.view.trailingAnchor.constraint(equalTo: trailingAnchor),
            controller.view.topAnchor.constraint(equalTo: topAnchor),
            controller.view.bottomAnchor.constraint(equalTo: bottomAnchor),
        ]
        NSLayoutConstraint.activate(constraints)
        controllerConstraints = constraints
        controller.didMove(toParent: parent)
    }

    private func detach() {
        guard controller.parent != nil else { return }
        controller.willMove(toParent: nil)
        NSLayoutConstraint.deactivate(controllerConstraints)
        controllerConstraints = []
        controller.view.removeFromSuperview()
        controller.removeFromParent()
    }

    private func applyPlayback() {
        guard let player, visible || presentedExternally else { return }
        if desired {
            if ended {
                ended = false
                player.seek(to: .zero)
            }
            if player.timeControlStatus == .paused { player.play() }
        } else if player.timeControlStatus != .paused {
            player.pause()
        }
    }

    private func playbackChanged() {
        guard let player, let node, visible || presentedExternally else { return }
        let playing = player.timeControlStatus != .paused
        if playing, ended {
            ended = false
            player.seek(to: .zero)
        }
        guard playing != node.props.playing else { return }
        node.props.playing = playing
        desired = playing
        node.send(.played(node.id, playing))
    }

    private func endedPlayback() {
        ended = true
        desired = false
        guard let node, node.props.playing else { return }
        node.props.playing = false
        node.send(.played(node.id, false))
    }

    func playerViewControllerWillStartPictureInPicture(_: AVPlayerViewController) {
        pictureInPicture = true
    }

    func playerViewControllerDidStopPictureInPicture(_: AVPlayerViewController) {
        pictureInPicture = false
        presentationChanged()
    }

    func playerViewController(
        _: AVPlayerViewController,
        failedToStartPictureInPictureWithError _: any Error
    ) {
        pictureInPicture = false
        presentationChanged()
    }

    func playerViewControllerShouldAutomaticallyDismissAtPictureInPictureStart(
        _: AVPlayerViewController
    ) -> Bool {
        false
    }

    func playerViewController(
        _: AVPlayerViewController,
        restoreUserInterfaceForFullScreenExitWithCompletionHandler completionHandler: @escaping (Bool) -> Void
    ) {
        completionHandler(true)
    }

    func playerViewController(
        _: AVPlayerViewController,
        restoreUserInterfaceForPictureInPictureStopWithCompletionHandler completionHandler: @escaping (Bool) -> Void
    ) {
        completionHandler(true)
    }

    func playerViewController(
        _: AVPlayerViewController,
        willBeginFullScreenPresentationWithAnimationCoordinator coordinator: any UIViewControllerTransitionCoordinator
    ) {
        fullScreen = true
        coordinator.animate(alongsideTransition: nil) { [weak self] context in
            if context.isCancelled {
                self?.fullScreen = false
                self?.presentationChanged()
            }
        }
    }

    func playerViewController(
        _: AVPlayerViewController,
        willEndFullScreenPresentationWithAnimationCoordinator coordinator: any UIViewControllerTransitionCoordinator
    ) {
        coordinator.animate(alongsideTransition: nil) { [weak self] context in
            guard !context.isCancelled else { return }
            self?.fullScreen = false
            self?.presentationChanged()
        }
    }

    isolated deinit {
        clearPlayer()
        detach()
    }
}
