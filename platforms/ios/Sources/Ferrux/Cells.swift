import UIKit

/// Loads a picture from a source, once, for every view that shows one.
@MainActor
final class PictureLoader {
    private var source: Source?
    private var loading: Task<Void, Never>?
    private(set) var image: UIImage?

    /// Makes the picture at `source` current and returns what is ready now;
    /// `show` receives the picture when it arrives. Another source cancels
    /// the one on its way.
    func load(_ source: Source?, show: @escaping (UIImage?) -> Void) -> UIImage? {
        guard source != self.source else { return image }
        self.source = source
        loading?.cancel()
        image = nil
        switch source {
        case .asset(let name):
            image = UIImage(named: name)
        case .url(let address):
            guard let url = URL(string: address) else { return nil }
            loading = Task { [weak self] in
                guard let (data, _) = try? await URLSession.shared.data(from: url),
                      let image = await UIImage(data: data)?.byPreparingForDisplay(), !Task.isCancelled
                else { return }
                self?.arrived(image, show)
            }
        case nil:
            break
        }
        return image
    }

    private func arrived(_ image: UIImage, _ show: @escaping (UIImage?) -> Void) {
        self.image = image
        show(image)
    }
}

/// A node in a section or a list. By itself it shows a row, an action or a text.
class ItemCell: UICollectionViewListCell {
    private(set) weak var node: Node?
    private(set) weak var renderer: Renderer?
    private let pictures = PictureLoader()
    private var tooltip: UIToolTipInteraction?

    final func show(_ node: Node, renderer: Renderer) {
        (self.node, self.renderer) = (node, renderer)
        configure(node.props, node)
        applyTip(node.props.tip)
        accessibilityCustomActions = node.kind == .row ? node.children
            .filter { $0.kind == .action && $0.props.enabled }
            .map { action in
                UIAccessibilityCustomAction(name: action.props.title) { [weak self, weak action] _ in
                    guard let self, let action, let controller = self.node?.controller else { return false }
                    self.renderer?.perform(action, from: controller, source: nil)
                    return true
                }
            } : nil
    }

    private func applyTip(_ tip: String?) {
        accessibilityHint = tip
        if let tip {
            if let tooltip {
                tooltip.defaultToolTip = tip
            } else {
                let interaction = UIToolTipInteraction(defaultToolTip: tip)
                addInteraction(interaction)
                tooltip = interaction
            }
        } else if let tooltip {
            removeInteraction(tooltip)
            self.tooltip = nil
        }
    }

    func configure(_ props: Props, _ node: Node) {
        // In a section the detail is a value, beside. In a list it describes.
        var content: UIListContentConfiguration =
            node.kind == .row && node.parent?.kind == .section ? .valueCell() : .subtitleCell()
        content.text = props.title
        content.secondaryText = props.detail
        if let source = props.source {
            content.image = pictures.load(source) { [weak self] image in self?.pictureArrived(image) }
        } else {
            _ = pictures.load(nil) { _ in }
            content.image = props.symbol?.image
        }
        if node.kind == .action {
            content.textProperties.color =
                !props.enabled ? .tertiaryLabel : props.role == .destructive ? .systemRed : .tintColor
            accessibilityTraits.insert(.button)
        } else {
            content.secondaryTextProperties.color = .secondaryLabel
        }
        contentConfiguration = content
        var accessories: [UICellAccessory] = props.opens ? [.disclosureIndicator()] : []
        if let badge = props.badgeText {
            accessories.append(.label(text: badge))
        }
        self.accessories = accessories
    }

    private func pictureArrived(_ image: UIImage?) {
        guard let node, node.props.source != nil,
              var content = contentConfiguration as? UIListContentConfiguration
        else { return }
        content.image = image
        contentConfiguration = content
    }

    /// Its title, with `control` at the trailing edge.
    final func show(_ title: String, with control: UIView) {
        var content = defaultContentConfiguration()
        content.text = title
        contentConfiguration = content
        control.accessibilityLabel = title
        accessories = [.customView(configuration: .init(customView: control, placement: .trailing(displayed: .always)))]
    }
}

final class ToggleCell: ItemCell {
    private lazy var control = UISwitch(frame: .zero, primaryAction: UIAction { [weak self] action in
        guard let self, let node, let control = action.sender as? UISwitch else { return }
        node.props.on = control.isOn
        renderer?.send(.toggled(node.id, control.isOn))
    })

    override func configure(_ props: Props, _: Node) {
        if control.isOn != props.on { control.setOn(props.on, animated: window != nil) }
        show(props.title, with: control)
    }
}

final class ChoiceCell: ItemCell {
    private let button = UIButton(configuration: .plain())

    override func configure(_ props: Props, _: Node) {
        button.configuration?.title = props.selected.map { props.options[$0] } ?? "–"
        button.configuration?.indicator = .popup
        button.configuration?.contentInsets.trailing = 0
        button.showsMenuAsPrimaryAction = true
        button.menu = UIMenu(options: .singleSelection, children: props.options.enumerated().map { index, name in
            UIAction(title: name, state: index == props.selected ? .on : .off) { [weak self] _ in self?.choose(index) }
        })
        button.sizeToFit()
        show(props.title, with: button)
        button.accessibilityValue = button.configuration?.title
    }

    private func choose(_ index: Int) {
        guard let node, let renderer, index != node.props.selected else { return }
        node.props.selected = index
        renderer.send(.selected(node.id, index))
        show(node, renderer: renderer)
    }
}

final class DateCell: ItemCell {
    private lazy var picker = UIDatePicker(frame: .zero, primaryAction: UIAction { [weak self] _ in self?.pick() })

    override func configure(_ props: Props, _: Node) {
        picker.preferredDatePickerStyle = .compact
        var parts = DateComponents()
        switch props.moment {
        case .date(let year, let month, let day):
            // The protocol speaks of Gregorian days, whatever the user's calendar.
            picker.datePickerMode = .date
            (parts.year, parts.month, parts.day) = (year, month, day)
        case .time(let hour, let minute):
            // A day with no change of clocks, so that every time exists.
            picker.datePickerMode = .time
            (parts.year, parts.month, parts.day) = (2001, 1, 1)
            (parts.hour, parts.minute) = (hour, minute)
        case nil: break
        }
        if let date = Self.gregorian.date(from: parts), date != picker.date { picker.date = date }
        show(props.title, with: picker)
    }

    private static let gregorian = Calendar(identifier: .gregorian)

    private func pick() {
        guard let node else { return }
        let parts = Self.gregorian.dateComponents([.year, .month, .day, .hour, .minute], from: picker.date)
        let moment: Moment = picker.datePickerMode == .time
            ? .time(hour: parts.hour ?? 0, minute: parts.minute ?? 0)
            : .date(year: parts.year ?? 1, month: parts.month ?? 1, day: parts.day ?? 1)
        node.props.moment = moment
        renderer?.send(.picked(node.id, moment))
    }
}

final class MenuCell: ItemCell {
    private let button = UIButton(configuration: .plain())

    override func configure(_ props: Props, _ node: Node) {
        button.configuration?.image = (props.symbol ?? .more).image
        button.configuration?.contentInsets.trailing = 0
        button.showsMenuAsPrimaryAction = true
        if let renderer, let controller = node.controller {
            button.menu = UIMenu(children: renderer.elements(of: node, in: controller) { [weak button] in button })
        }
        button.sizeToFit()
        show(props.title, with: button)
    }
}

/// A cell filled by one view instead of a line of text.
class FilledCell<Content: UIView>: ItemCell {
    let content = Content()

    override init(frame: CGRect) {
        super.init(frame: frame)
        content.translatesAutoresizingMaskIntoConstraints = false
        contentView.addSubview(content)
        let bottom = content.bottomAnchor.constraint(equalTo: contentView.layoutMarginsGuide.bottomAnchor)
        // The cell measures itself with a height of its own for a moment.
        bottom.priority = .required - 1
        NSLayoutConstraint.activate([
            content.leadingAnchor.constraint(equalTo: contentView.layoutMarginsGuide.leadingAnchor),
            content.trailingAnchor.constraint(equalTo: contentView.layoutMarginsGuide.trailingAnchor),
            content.topAnchor.constraint(equalTo: contentView.layoutMarginsGuide.topAnchor),
            bottom,
        ])
        prepare()
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError() }

    /// Called once, when the cell is made.
    func prepare() {}
}

final class SliderCell: FilledCell<UIStackView> {
    private let label = UILabel()
    private let slider = UISlider()

    override func prepare() {
        content.axis = .vertical
        content.spacing = 6
        content.addArrangedSubview(label)
        content.addArrangedSubview(slider)
        label.font = .preferredFont(forTextStyle: .body)
        label.adjustsFontForContentSizeCategory = true
        label.isAccessibilityElement = false
        // The finger moves it freely; the core hears where it stops.
        slider.addAction(UIAction { [weak self] _ in self?.moved() }, for: .valueChanged)
    }

    override func configure(_ props: Props, _: Node) {
        label.text = props.title
        slider.accessibilityLabel = props.title
        slider.minimumValue = Float(props.range.lowerBound)
        slider.maximumValue = Float(props.range.upperBound)
        if !slider.isTracking { slider.setValue(Float(props.amount), animated: window != nil) }
    }

    private func moved() {
        guard let node, !slider.isTracking else { return }
        var amount = Double(slider.value)
        let range = node.props.range
        if let step = node.props.step {
            amount = range.lowerBound + ((amount - range.lowerBound) / step).rounded() * step
            slider.setValue(Float(amount), animated: true)
        }
        amount = min(max(amount, range.lowerBound), range.upperBound)
        node.props.amount = amount
        renderer?.send(.slid(node.id, amount))
    }
}

final class FieldCell: FilledCell<UITextField>, UITextFieldDelegate {
    override func prepare() {
        content.delegate = self
        content.font = .preferredFont(forTextStyle: .body)
        content.adjustsFontForContentSizeCategory = true
        content.clearButtonMode = .whileEditing
        content.returnKeyType = .done
        content.addAction(UIAction { [weak self] _ in self?.edited() }, for: .editingChanged)
    }

    override func configure(_ props: Props, _: Node) {
        content.placeholder = props.title
        content.accessibilityLabel = props.title
        apply(props.purpose)
        // Half-composed text belongs to the input method: hands off.
        if content.markedTextRange == nil, content.text != props.text { content.text = props.text }
    }

    private func edited() {
        guard let node, let text = content.text else { return }
        node.edits += 1
        node.props.text = text
        renderer?.send(.textEdited(node.id, text, revision: node.edits))
    }

    func textFieldShouldReturn(_ field: UITextField) -> Bool {
        field.resignFirstResponder()
        return true
    }

    private func apply(_ purpose: Purpose) {
        let isProse = purpose == .plain
        content.isSecureTextEntry = purpose == .password
        content.autocapitalizationType = isProse ? .sentences : .none
        content.autocorrectionType = isProse ? .default : .no
        (content.keyboardType, content.textContentType) = switch purpose {
        case .plain, .search: (.default, nil)
        case .email: (.emailAddress, .emailAddress)
        case .password: (.default, .password)
        case .oneTimeCode: (.numberPad, .oneTimeCode)
        case .number: (.decimalPad, nil)
        }
    }
}

final class ImageCell: FilledCell<UIImageView> {
    private let pictures = PictureLoader()
    private var shape: NSLayoutConstraint?
    private var shown: UIImage?
    private var presented = false

    override func prepare() {
        content.contentMode = .scaleAspectFit
        content.isAccessibilityElement = true
        content.accessibilityTraits = .image
    }

    override func configure(_ props: Props, _: Node) {
        content.accessibilityLabel = props.title
        present(pictures.load(props.source) { [weak self] image in self?.present(image) })
    }

    private func present(_ image: UIImage?) {
        if presented && image === shown { return }
        presented = true
        shown = image
        content.image = image
        shape?.isActive = false
        let ratio = image.map { $0.size.height / max($0.size.width, 1) } ?? 0.5
        let shape = content.heightAnchor.constraint(equalTo: content.widthAnchor, multiplier: ratio)
        shape.priority = .required - 1
        shape.isActive = true
        self.shape = shape
        invalidateIntrinsicContentSize()
    }
}

/// A grid or carousel cell: a picture with a title, and opens when tapped.
final class GridCell: FilledCell<UIStackView> {
    private let picture = UIImageView()
    private let label = UILabel()
    private let caption = UILabel()
    private let count = UILabel()
    private let pictures = PictureLoader()
    private var shape: NSLayoutConstraint?
    private var width: NSLayoutConstraint?
    private var shown: UIImage?
    private var presented = false

    override func prepare() {
        content.axis = .vertical
        content.alignment = .center
        content.spacing = 6
        picture.contentMode = .scaleAspectFit
        picture.preferredSymbolConfiguration = UIImage.SymbolConfiguration(textStyle: .largeTitle)
        picture.tintColor = .tintColor
        picture.setContentHuggingPriority(.required, for: .vertical)
        picture.isAccessibilityElement = false
        label.font = .preferredFont(forTextStyle: .headline)
        label.adjustsFontForContentSizeCategory = true
        label.numberOfLines = 2
        label.textAlignment = .center
        label.isAccessibilityElement = false
        caption.font = .preferredFont(forTextStyle: .footnote)
        caption.adjustsFontForContentSizeCategory = true
        caption.textColor = .secondaryLabel
        caption.numberOfLines = 2
        caption.textAlignment = .center
        caption.isAccessibilityElement = false
        count.font = .preferredFont(forTextStyle: .caption1)
        count.adjustsFontForContentSizeCategory = true
        count.textColor = .secondaryLabel
        count.isAccessibilityElement = false
        content.addArrangedSubview(picture)
        content.addArrangedSubview(label)
        content.addArrangedSubview(caption)
        content.addArrangedSubview(count)
    }

    override func configure(_ props: Props, _: Node) {
        if let source = props.source {
            showPhoto(pictures.load(source) { [weak self] image in self?.showPhoto(image) })
        } else {
            _ = pictures.load(nil) { _ in }
            shape?.isActive = false
            shape = nil
            width?.isActive = false
            width = nil
            shown = nil
            presented = false
            picture.setContentHuggingPriority(.required, for: .vertical)
            picture.setContentCompressionResistancePriority(.defaultHigh, for: .vertical)
            picture.image = props.symbol?.image
            picture.isHidden = props.symbol == nil
        }
        label.text = props.title
        caption.text = props.detail
        caption.isHidden = props.detail == nil
        let badge = props.badgeText
        count.text = badge
        count.isHidden = badge == nil
        isAccessibilityElement = true
        accessibilityLabel = [props.title, props.detail]
            .compactMap { $0 }
            .filter { !$0.isEmpty }
            .joined(separator: ", ")
        accessibilityValue = badge
        accessibilityTraits = props.opens ? .button : []
    }

    private func showPhoto(_ image: UIImage?) {
        if presented && image === shown { return }
        presented = true
        shown = image
        picture.image = image
        picture.isHidden = false
        picture.setContentHuggingPriority(.defaultLow, for: .vertical)
        picture.setContentCompressionResistancePriority(.defaultLow, for: .vertical)
        shape?.isActive = false
        width?.isActive = false
        let width = picture.widthAnchor.constraint(equalTo: content.widthAnchor)
        width.isActive = true
        let ratio = image.map { $0.size.height / max($0.size.width, 1) } ?? 0.5
        let shape = picture.heightAnchor.constraint(equalTo: picture.widthAnchor, multiplier: ratio)
        shape.priority = .required - 1
        shape.isActive = true
        self.width = width
        self.shape = shape
    }
}

/// A titled bar that fills from none to all.
final class ProgressCell: FilledCell<UIStackView> {
    private let label = UILabel()
    private let bar = UIProgressView(progressViewStyle: .default)

    override func prepare() {
        content.axis = .vertical
        content.spacing = 6
        content.addArrangedSubview(label)
        content.addArrangedSubview(bar)
        label.font = .preferredFont(forTextStyle: .body)
        label.adjustsFontForContentSizeCategory = true
        label.isAccessibilityElement = false
    }

    override func configure(_ props: Props, _: Node) {
        let fraction = Float(min(max(props.amount, 0), 1))
        label.text = props.title
        bar.accessibilityLabel = props.title
        if bar.progress != fraction { bar.setProgress(fraction, animated: window != nil) }
    }
}
