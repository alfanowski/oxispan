import UIKit

/// `Notice`: something that just happened, said in passing, in a small
/// material view above the keyboard.
final class NoticeController: UIViewController, Owner {
    /// How long a notice not being read stays on screen.
    private static let lifetime: Duration = .seconds(6)

    let node: Node
    private unowned let renderer: Renderer
    private let onLeave: (NodeId) -> Void
    private let blur = UIVisualEffectView(effect: UIBlurEffect(style: .systemChromeMaterial))
    private let label = UILabel()
    private let actionButton = UIButton(configuration: .plain())
    private let closeButton = UIButton(configuration: .plain())
    private let stack = UIStackView()
    private let clock = ContinuousClock()
    private var remaining = NoticeController.lifetime
    private var running: Task<Void, Never>?
    private var runningSince: ContinuousClock.Instant?
    private var dismissed = false
    private var content = ""
    private var announced = ""

    init(_ node: Node, renderer: Renderer, onLeave: @escaping (NodeId) -> Void) {
        (self.node, self.renderer, self.onLeave) = (node, renderer, onLeave)
        super.init(nibName: nil, bundle: nil)
        node.owner = self
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError() }

    override func loadView() {
        view = blur
    }

    override func viewDidLoad() {
        super.viewDidLoad()
        blur.clipsToBounds = true
        blur.layer.cornerRadius = 14
        blur.layer.cornerCurve = .continuous
        blur.contentView.directionalLayoutMargins = NSDirectionalEdgeInsets(
            top: 12, leading: 16, bottom: 12, trailing: 12
        )
        stack.axis = .horizontal
        stack.alignment = .center
        stack.spacing = 12
        label.font = .preferredFont(forTextStyle: .body)
        label.adjustsFontForContentSizeCategory = true
        label.numberOfLines = 0
        label.textColor = .label
        label.setContentCompressionResistancePriority(.defaultLow, for: .horizontal)
        actionButton.configuration = .plain()
        actionButton.setContentHuggingPriority(.required, for: .horizontal)
        actionButton.setContentCompressionResistancePriority(.required, for: .horizontal)
        actionButton.addAction(UIAction { [weak self] _ in
            guard let self, let action = node.child(.action), action.props.enabled else { return }
            self.renderer.perform(action, from: self, source: nil) { [weak self] performed in
                if performed { self?.dismiss() }
            }
        }, for: .touchUpInside)
        closeButton.configuration = .plain()
        closeButton.configuration?.image = UIImage(systemName: "xmark")
        closeButton.accessibilityLabel = Words.dismiss
        closeButton.setContentHuggingPriority(.required, for: .horizontal)
        closeButton.setContentCompressionResistancePriority(.required, for: .horizontal)
        closeButton.addAction(UIAction { [weak self] _ in self?.dismiss() }, for: .touchUpInside)
        stack.addArrangedSubview(label)
        stack.addArrangedSubview(actionButton)
        stack.addArrangedSubview(closeButton)
        blur.contentView.addSubview(stack)
        stack.translatesAutoresizingMaskIntoConstraints = false
        let margins = blur.contentView.layoutMarginsGuide
        NSLayoutConstraint.activate([
            stack.topAnchor.constraint(equalTo: margins.topAnchor),
            stack.bottomAnchor.constraint(equalTo: margins.bottomAnchor),
            stack.leadingAnchor.constraint(equalTo: margins.leadingAnchor),
            stack.trailingAnchor.constraint(equalTo: margins.trailingAnchor),
        ])
        let center = NotificationCenter.default
        center.addObserver(self, selector: #selector(resignedActive), name: UIApplication.willResignActiveNotification, object: nil)
        center.addObserver(self, selector: #selector(becameActive), name: UIApplication.didBecomeActiveNotification, object: nil)
        center.addObserver(self, selector: #selector(accessibilityChanged), name: UIAccessibility.voiceOverStatusDidChangeNotification, object: nil)
        center.addObserver(self, selector: #selector(accessibilityChanged), name: UIAccessibility.switchControlStatusDidChangeNotification, object: nil)
        refresh()
    }

    override func viewDidAppear(_ animated: Bool) {
        super.viewDidAppear(animated)
        announce()
        syncTimer()
    }

    override func viewDidDisappear(_ animated: Bool) {
        super.viewDidDisappear(animated)
        pauseTimer()
    }

    func update(_ changes: Changes) {
        guard isViewLoaded else { return }
        let before = content
        refresh()
        guard content != before else { return }
        pauseTimer()
        remaining = Self.lifetime
        syncTimer()
        if UIApplication.shared.applicationState == .active, viewIfLoaded?.window != nil {
            announce()
        }
    }

    func stop() {
        running?.cancel()
        running = nil
        runningSince = nil
        NotificationCenter.default.removeObserver(self)
    }

    /// Escape with VoiceOver, or the Escape key with full keyboard access.
    override func accessibilityPerformEscape() -> Bool {
        guard !dismissed else { return false }
        dismiss()
        return true
    }

    private func refresh() {
        guard isViewLoaded else { return }
        label.text = node.props.title
        let action = node.child(.action)
        actionButton.isHidden = action == nil
        if let action {
            actionButton.configuration?.title = action.props.title
            actionButton.configuration?.baseForegroundColor = action.props.role == .destructive ? .systemRed : .tintColor
            actionButton.isEnabled = action.props.enabled
            actionButton.accessibilityLabel = action.props.title
            actionButton.accessibilityHint = action.props.tip
            actionButton.toolTip = action.props.tip
        } else {
            actionButton.toolTip = nil
        }
        let actionTitle = action?.props.title
        content = [node.props.title, actionTitle]
            .compactMap { $0 }
            .filter { !$0.isEmpty }
            .joined(separator: ", ")
    }

    private func announce() {
        guard !content.isEmpty, announced != content else { return }
        announced = content
        UIAccessibility.post(notification: .announcement, argument: content)
    }

    private func syncTimer() {
        guard !dismissed else { return }
        let onScreen = viewIfLoaded?.window != nil && UIApplication.shared.applicationState == .active
        let needsTime = UIAccessibility.isVoiceOverRunning || UIAccessibility.isSwitchControlRunning
        guard onScreen, !needsTime else {
            pauseTimer()
            return
        }
        guard running == nil else { return }
        guard remaining > .zero else {
            dismiss()
            return
        }
        let left = remaining
        runningSince = clock.now
        running = Task { @MainActor [weak self] in
            try? await Task.sleep(for: left)
            guard let self, !Task.isCancelled else { return }
            self.expire()
        }
    }

    private func pauseTimer() {
        guard let running else { return }
        running.cancel()
        self.running = nil
        if let runningSince {
            let elapsed = clock.now - runningSince
            remaining = remaining > elapsed ? remaining - elapsed : .zero
        }
        runningSince = nil
    }

    private func expire() {
        running = nil
        runningSince = nil
        remaining = .zero
        dismiss()
    }

    private func dismiss() {
        guard !dismissed else { return }
        dismissed = true
        stop()
        view.isHidden = true
        onLeave(node.id)
    }

    @objc private func resignedActive() {
        pauseTimer()
    }

    @objc private func becameActive() {
        syncTimer()
        if viewIfLoaded?.window != nil { announce() }
    }

    @objc private func accessibilityChanged() {
        syncTimer()
    }
}
