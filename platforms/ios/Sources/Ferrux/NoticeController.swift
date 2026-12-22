import UIKit

/// `Notice`: something that just happened, said in passing, in a small
/// material view above the keyboard.
final class NoticeController: UIViewController, Owner {
    let node: Node
    private unowned let renderer: Renderer
    private let onLeave: (NodeId) -> Void
    private let blur = UIVisualEffectView(effect: UIBlurEffect(style: .systemChromeMaterial))
    private let label = UILabel()
    private let actionButton = UIButton(configuration: .plain())
    private let stack = UIStackView()
    private var task: Task<Void, Never>?
    private var actionTooltip: UIToolTipInteraction?
    private var fired = false
    private var announced = false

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
            renderer.perform(action, from: self, source: nil)
        }, for: .touchUpInside)
        stack.addArrangedSubview(label)
        stack.addArrangedSubview(actionButton)
        blur.contentView.addSubview(stack)
        stack.translatesAutoresizingMaskIntoConstraints = false
        let margins = blur.contentView.layoutMarginsGuide
        NSLayoutConstraint.activate([
            stack.topAnchor.constraint(equalTo: margins.topAnchor),
            stack.bottomAnchor.constraint(equalTo: margins.bottomAnchor),
            stack.leadingAnchor.constraint(equalTo: margins.leadingAnchor),
            stack.trailingAnchor.constraint(equalTo: margins.trailingAnchor),
        ])
        refresh()
        startTimer()
    }

    override func viewDidAppear(_ animated: Bool) {
        super.viewDidAppear(animated)
        announce()
    }

    func update(_ changes: Changes) {
        refresh()
    }

    func stop() {
        task?.cancel()
        task = nil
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
            if let tip = action.props.tip {
                if let actionTooltip {
                    actionTooltip.defaultToolTip = tip
                } else {
                    let interaction = UIToolTipInteraction(defaultToolTip: tip)
                    actionButton.addInteraction(interaction)
                    actionTooltip = interaction
                }
            } else if let actionTooltip {
                actionButton.removeInteraction(actionTooltip)
                self.actionTooltip = nil
            }
        }
    }

    private func startTimer() {
        task = Task { @MainActor [weak self] in
            try? await Task.sleep(for: .seconds(6))
            guard !Task.isCancelled else { return }
            self?.expire()
        }
    }

    private func expire() {
        guard !fired else { return }
        fired = true
        view.isHidden = true
        onLeave(node.id)
    }

    private func announce() {
        guard !announced else { return }
        announced = true
        let action = node.child(.action)?.props.title
        let parts = [node.props.title, action].compactMap { $0 }.filter { !$0.isEmpty }
        guard !parts.isEmpty else { return }
        UIAccessibility.post(notification: .announcement, argument: parts.joined(separator: ", "))
    }
}
