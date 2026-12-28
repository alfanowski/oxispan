import UIKit

/// `Notice`: something that just happened, said in passing, in a small
/// material view above the keyboard.
final class NoticeController: UIViewController, Owner {
    /// How long a notice not being read stays on screen.
    private static let lifetime: Duration = .seconds(6)

    let node: Node
    private unowned let renderer: Renderer
    private let onLeave: (NodeId) -> Void
    private let blur: UIVisualEffectView = {
        let effect: UIVisualEffect = if #available(iOS 26.0, *) {
            UIGlassEffect(style: .regular)
        } else {
            UIBlurEffect(style: .systemChromeMaterial)
        }
        return UIVisualEffectView(effect: effect)
    }()
    private let label = UILabel()
    private let actionButton = UIButton(configuration: .plain())
    private let closeButton = UIButton(configuration: .plain())
    private let stack = UIStackView()
    private var running: Task<Void, Never>?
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
        view.alpha = 0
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
        center.addObserver(self, selector: #selector(syncTimer), name: UIApplication.willResignActiveNotification, object: nil)
        center.addObserver(self, selector: #selector(syncTimer), name: UIApplication.didBecomeActiveNotification, object: nil)
        center.addObserver(self, selector: #selector(syncTimer), name: UIAccessibility.voiceOverStatusDidChangeNotification, object: nil)
        center.addObserver(self, selector: #selector(syncTimer), name: UIAccessibility.switchControlStatusDidChangeNotification, object: nil)
        refresh()
    }

    override func viewDidAppear(_ animated: Bool) {
        super.viewDidAppear(animated)
        announce()
        syncTimer()
        UIView.animate(withDuration: 0.25) { self.view.alpha = 1 }
    }

    override func viewDidDisappear(_ animated: Bool) {
        super.viewDidDisappear(animated)
        syncTimer()
    }

    func update(_ changes: Changes) {
        guard isViewLoaded else { return }
        let before = content
        refresh()
        guard content != before else { return }
        syncTimer()
        if UIApplication.shared.applicationState == .active, viewIfLoaded?.window != nil {
            announce()
        }
    }

    func stop() {
        running?.cancel()
        running = nil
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

    /// Starts the wait while the notice is on screen, the app is active and no
    /// assistive technology reads it; otherwise cancels it.
    @objc private func syncTimer() {
        running?.cancel()
        running = nil
        guard !dismissed else { return }
        let onScreen = viewIfLoaded?.window != nil && UIApplication.shared.applicationState == .active
        let needsTime = UIAccessibility.isVoiceOverRunning || UIAccessibility.isSwitchControlRunning
        guard onScreen, !needsTime else { return }
        running = Task { @MainActor [weak self] in
            try? await Task.sleep(for: Self.lifetime)
            guard let self, !Task.isCancelled else { return }
            self.dismiss()
        }
    }

    private func dismiss() {
        guard !dismissed else { return }
        dismissed = true
        stop()
        UIView.animate(withDuration: 0.25, animations: {
            self.view.alpha = 0
        }, completion: { _ in
            self.view.isHidden = true
            self.onLeave(self.node.id)
        })
    }
}
