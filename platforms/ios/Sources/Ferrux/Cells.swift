import UIKit

/// Loads a picture from a source, once, for every view that shows one.
@MainActor
final class PictureLoader {
    private var source: Source?
    private var loading: Task<Void, Never>?

    /// Makes `source` current, calling `show` with what is ready now and again
    /// when the picture arrives. The same source does nothing.
    func load(_ source: Source?, show: @escaping (UIImage?) -> Void) {
        guard source != self.source else { return }
        self.source = source
        loading?.cancel()
        switch source {
        case .asset(let name):
            show(UIImage(named: name))
        case .url(let address):
            show(nil)
            guard let url = URL(string: address) else { return }
            loading = Task {
                guard let (data, _) = try? await URLSession.shared.data(from: url),
                      let image = await UIImage(data: data)?.byPreparingForDisplay(), !Task.isCancelled
                else { return }
                show(image)
            }
        case nil:
            show(nil)
        }
    }
}

/// A picture that loads its source and keeps its own aspect ratio.
final class PictureView: UIImageView {
    private let pictures = PictureLoader()
    private var shape: NSLayoutConstraint?

    override init(frame: CGRect) {
        super.init(frame: frame)
        contentMode = .scaleAspectFit
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError() }

    /// Shows the picture at `source`, or a half-height placeholder while it
    /// comes.
    func showPhoto(_ source: Source?, changed: @escaping () -> Void = {}) {
        guard let source else {
            pictures.load(nil) { _ in }
            present(nil, ratio: 0.5, hidden: false, changed: changed)
            return
        }
        pictures.load(source) { [weak self] image in
            guard let self else { return }
            let ratio = image.map { $0.size.height / max($0.size.width, 1) } ?? 0.5
            present(image, ratio: ratio, hidden: false, changed: changed)
        }
    }

    /// Shows `symbol`, or nothing, while there is no picture.
    func showSymbol(_ symbol: Symbol?, changed: @escaping () -> Void = {}) {
        pictures.load(nil) { _ in }
        present(symbol?.image, ratio: nil, hidden: symbol == nil, changed: changed)
    }

    private func present(_ image: UIImage?, ratio: Double?, hidden: Bool, changed: () -> Void) {
        self.image = image
        isHidden = hidden
        shape?.isActive = false
        shape = nil
        if let ratio {
            let shape = heightAnchor.constraint(equalTo: widthAnchor, multiplier: ratio)
            shape.priority = .required - 1
            shape.isActive = true
            self.shape = shape
        }
        changed()
    }
}

/// A blank view that takes the spare width in a horizontal stack.
@MainActor
private func spacer() -> UIView {
    let view = UIView()
    view.setContentHuggingPriority(.defaultLow, for: .horizontal)
    view.setContentCompressionResistancePriority(.defaultLow, for: .horizontal)
    return view
}

/// A node in a section or a list. By itself it shows a row, an action or a text.
class ItemCell: UICollectionViewListCell {
    private(set) weak var node: Node?
    private(set) weak var renderer: Renderer?
    private let pictures = PictureLoader()
    private let tooltip = UIToolTipInteraction()

    override init(frame: CGRect) {
        super.init(frame: frame)
        addInteraction(tooltip)
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError() }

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
        tooltip.defaultToolTip = tip
    }

    func configure(_ props: Props, _ node: Node) {
        // In a section the detail is a value, beside. In a list it describes.
        var content: UIListContentConfiguration =
            node.kind == .row && node.parent?.kind == .section ? .valueCell() : .subtitleCell()
        content.text = props.title
        content.secondaryText = props.detail
        if node.kind == .action {
            if let renderer, let control = renderer.askControl(for: node, run: { [weak self] in
                guard let self, let node = self.node, let renderer = self.renderer, let controller = node.controller else { return }
                renderer.perform(node, from: controller, source: nil)
            }) {
                show(props.title, with: control)
                return
            }
            content.textProperties.color =
                !props.enabled ? .tertiaryLabel : props.role == .destructive ? .systemRed : .tintColor
            accessibilityTraits.insert(.button)
        } else {
            content.secondaryTextProperties.color = .secondaryLabel
        }
        if let source = props.source {
            let side = UIFontMetrics(forTextStyle: .body).scaledValue(for: 44, compatibleWith: traitCollection)
            content.imageProperties.maximumSize = CGSize(width: side, height: side)
            content.imageProperties.reservedLayoutSize = CGSize(width: side, height: side)
            content.imageProperties.cornerRadius = 6
            content.image = (contentConfiguration as? UIListContentConfiguration)?.image
            contentConfiguration = content
            pictures.load(source) { [weak self] image in self?.pictureArrived(image) }
        } else {
            pictures.load(nil) { _ in }
            content.image = props.symbol?.image
            contentConfiguration = content
        }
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
        let on = props.on ?? false
        if control.isOn != on { control.setOn(on, animated: window != nil) }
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
        slider.addAction(UIAction { [weak self] _ in self?.changed() }, for: .valueChanged)
        slider.addAction(UIAction { [weak self] _ in self?.released() }, for: [.touchUpInside, .touchUpOutside, .touchCancel])
    }

    override func configure(_ props: Props, _: Node) {
        label.text = props.title
        slider.accessibilityLabel = props.title
        slider.minimumValue = Float(props.range.lowerBound)
        slider.maximumValue = Float(props.range.upperBound)
        if !slider.isTracking { slider.setValue(Float(props.amount), animated: window != nil) }
    }

    private func changed() {
        // While a finger is down the value is still moving; VoiceOver changes
        // it without touching, so only a non-tracking change reports here.
        guard !slider.isTracking else { return }
        report()
    }

    private func released() {
        report()
    }

    private func report() {
        guard let node else { return }
        var amount = Double(slider.value)
        let range = node.props.range
        if let step = node.props.step {
            amount = range.lowerBound + ((amount - range.lowerBound) / step).rounded() * step
        }
        amount = min(max(amount, range.lowerBound), range.upperBound)
        if Float(amount) != slider.value { slider.setValue(Float(amount), animated: true) }
        guard amount != node.props.amount else { return }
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
        guard let node, let renderer, let text = content.text else { return }
        renderer.textEdited(node, text)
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

final class ImageCell: FilledCell<PictureView> {
    override func prepare() {
        content.isAccessibilityElement = true
        content.accessibilityTraits = .image
    }

    override func configure(_ props: Props, _: Node) {
        content.accessibilityLabel = props.title
        content.showPhoto(props.source) { [weak self] in self?.invalidateIntrinsicContentSize() }
    }
}

/// A grid or carousel cell: a picture with a title, and opens when tapped.
final class GridCell: FilledCell<UIStackView> {
    private let picture = PictureView(frame: .zero)
    private let label = UILabel()
    private let caption = UILabel()
    private let count = UILabel()
    private var width: NSLayoutConstraint?

    override func prepare() {
        content.axis = .vertical
        content.alignment = .center
        content.spacing = 6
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
            picture.showPhoto(source) { [weak self] in self?.fitPhoto() }
        } else {
            picture.showSymbol(props.symbol) { [weak self] in self?.fitSymbol() }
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

    private func fitPhoto() {
        picture.setContentHuggingPriority(.defaultLow, for: .vertical)
        picture.setContentCompressionResistancePriority(.defaultLow, for: .vertical)
        width?.isActive = false
        let width = picture.widthAnchor.constraint(equalTo: content.widthAnchor)
        width.isActive = true
        self.width = width
    }

    private func fitSymbol() {
        width?.isActive = false
        width = nil
        picture.setContentHuggingPriority(.required, for: .vertical)
        picture.setContentCompressionResistancePriority(.defaultHigh, for: .vertical)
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

/// A cell whose content comes from a framework an app links only when it uses
/// it. The content belongs to the node; the cell only hosts its view.
final class OptionalCell: FilledCell<ContentHost> {
    override func configure(_: Props, _ node: Node) {
        content.show(node.revealedContent(), boxed: true)
    }

    override func prepareForReuse() {
        super.prepareForReuse()
        content.clear()
    }
}

final class EditorView: UIView, UITextViewDelegate {
    let textView = UITextView()
    private let placeholder = UILabel()
    var onEdit: ((String) -> Void)?
    var onResize: (() -> Void)?

    override init(frame: CGRect) {
        super.init(frame: frame)
        textView.translatesAutoresizingMaskIntoConstraints = false
        textView.isScrollEnabled = false
        textView.backgroundColor = .clear
        textView.font = .preferredFont(forTextStyle: .body)
        textView.adjustsFontForContentSizeCategory = true
        textView.textContainerInset = .zero
        textView.textContainer.lineFragmentPadding = 0
        textView.delegate = self
        placeholder.translatesAutoresizingMaskIntoConstraints = false
        placeholder.font = textView.font
        placeholder.adjustsFontForContentSizeCategory = true
        placeholder.textColor = .placeholderText
        placeholder.isAccessibilityElement = false
        addSubview(textView)
        addSubview(placeholder)
        NSLayoutConstraint.activate([
            textView.topAnchor.constraint(equalTo: topAnchor),
            textView.leadingAnchor.constraint(equalTo: leadingAnchor),
            textView.trailingAnchor.constraint(equalTo: trailingAnchor),
            textView.bottomAnchor.constraint(equalTo: bottomAnchor),
            placeholder.topAnchor.constraint(equalTo: textView.topAnchor),
            placeholder.leadingAnchor.constraint(equalTo: textView.leadingAnchor),
            placeholder.trailingAnchor.constraint(lessThanOrEqualTo: textView.trailingAnchor),
            textView.heightAnchor.constraint(greaterThanOrEqualTo: placeholder.heightAnchor),
        ])
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError() }

    func show(_ props: Props) {
        textView.accessibilityLabel = props.title
        placeholder.text = props.title
        placeholder.isHidden = !props.text.isEmpty
        // Half-composed text belongs to the input method: hands off.
        if textView.markedTextRange == nil, textView.text != props.text {
            textView.text = props.text
            textView.invalidateIntrinsicContentSize()
            onResize?()
        }
    }

    func textViewDidChange(_ textView: UITextView) {
        placeholder.isHidden = !(textView.text ?? "").isEmpty
        textView.invalidateIntrinsicContentSize()
        onResize?()
        onEdit?(textView.text ?? "")
    }
}

final class EditorCell: FilledCell<EditorView> {
    override func prepare() {
        content.onResize = { [weak self] in self?.contentView.invalidateIntrinsicContentSize() }
        content.onEdit = { [weak self] text in
            guard let self, let node, let renderer else { return }
            renderer.textEdited(node, text)
        }
    }

    override func configure(_ props: Props, _: Node) {
        content.show(props)
    }
}

final class StepperCell: FilledCell<UIStackView> {
    private let label = UILabel()
    private let value = UILabel()
    private let stepper = UIStepper()

    override func prepare() {
        content.axis = .horizontal
        content.alignment = .center
        content.spacing = 8
        label.font = .preferredFont(forTextStyle: .body)
        label.adjustsFontForContentSizeCategory = true
        label.setContentHuggingPriority(.defaultLow, for: .horizontal)
        value.font = .preferredFont(forTextStyle: .body)
        value.adjustsFontForContentSizeCategory = true
        value.textAlignment = .right
        value.isAccessibilityElement = false
        content.addArrangedSubview(label)
        content.addArrangedSubview(spacer())
        content.addArrangedSubview(value)
        content.addArrangedSubview(stepper)
        stepper.addAction(UIAction { [weak self] _ in self?.changed() }, for: .valueChanged)
    }

    override func configure(_ props: Props, _: Node) {
        label.text = props.title
        stepper.accessibilityLabel = props.title
        stepper.minimumValue = props.range.lowerBound
        stepper.maximumValue = props.range.upperBound
        stepper.stepValue = props.step ?? 1
        if stepper.value != props.amount { stepper.value = props.amount }
        showValue(props.amount)
    }

    private func showValue(_ amount: Double) {
        let text = "\(Int(amount.rounded()))"
        value.text = text
        stepper.accessibilityValue = text
    }

    private func changed() {
        guard let node, let renderer else { return }
        let range = node.props.range
        let step = node.props.step ?? 1
        var amount = range.lowerBound + ((stepper.value - range.lowerBound) / step).rounded() * step
        amount = min(max(amount, range.lowerBound), range.upperBound)
        stepper.value = amount
        node.props.amount = amount
        showValue(amount)
        renderer.send(.slid(node.id, amount))
    }
}

final class CalendarCell: FilledCell<UICalendarView>, UICalendarViewDelegate, UICalendarSelectionSingleDateDelegate {
    private var marked: Set<Day> = []
    private var selection: UICalendarSelectionSingleDate!

    override func prepare() {
        var calendar = Calendar(identifier: .gregorian)
        calendar.timeZone = .current
        content.calendar = calendar
        content.wantsDateDecorations = true
        content.delegate = self
        selection = UICalendarSelectionSingleDate(delegate: self)
        content.selectionBehavior = selection
        let height = content.heightAnchor.constraint(greaterThanOrEqualTo: content.widthAnchor, multiplier: 0.8)
        height.priority = .defaultHigh
        height.isActive = true
    }

    override func configure(_ props: Props, _: Node) {
        let shown = Set(props.marked)
        let changed = marked.symmetricDifference(shown)
        marked = shown
        if !changed.isEmpty {
            content.reloadDecorations(forDateComponents: changed.map(\.components), animated: window != nil)
        }
        if case .date(let year, let month, let day) = props.moment {
            let day = Day(year: year, month: month, day: day)
            if selection.selectedDate.flatMap(Day.init) != day {
                selection.setSelected(day.components, animated: window != nil)
                content.setVisibleDateComponents(day.components, animated: false)
            }
        } else if selection.selectedDate != nil {
            selection.setSelected(nil, animated: window != nil)
        }
    }

    func calendarView(_: UICalendarView, decorationFor dateComponents: DateComponents) -> UICalendarView.Decoration? {
        guard let day = Day(dateComponents), marked.contains(day) else { return nil }
        return .default(color: nil, size: .small)
    }

    func dateSelection(_: UICalendarSelectionSingleDate, didSelectDate dateComponents: DateComponents?) {
        guard let day = dateComponents.flatMap(Day.init), let node, let renderer else { return }
        let moment = Moment.date(year: day.year, month: day.month, day: day.day)
        node.props.moment = moment
        renderer.send(.picked(node.id, moment))
    }
}

final class ColorCell: ItemCell {
    private lazy var well: UIColorWell = {
        let well = UIColorWell()
        well.supportsAlpha = false
        well.addAction(UIAction { [weak self] _ in self?.picked() }, for: .valueChanged)
        return well
    }()

    override func configure(_ props: Props, _: Node) {
        well.selectedColor = props.color?.uiColor
        well.sizeToFit()
        show(props.title, with: well)
    }

    private func picked() {
        guard let node, let renderer, let selected = well.selectedColor, let color = Color(selected) else { return }
        node.props.color = color
        renderer.send(.colorPicked(node.id, color))
    }
}

final class FontPickerCell: ItemCell {
    override func configure(_ props: Props, _: Node) {
        var content = UIListContentConfiguration.valueCell()
        content.text = props.title
        content.secondaryText = props.font.isEmpty ? nil : props.font
        contentConfiguration = content
        accessories = [.disclosureIndicator()]
    }
}

final class FiltersCell: ItemCell {
    private let button = UIButton(configuration: .plain())

    override func configure(_ props: Props, _ node: Node) {
        button.configuration?.indicator = .popup
        button.configuration?.contentInsets.trailing = 0
        button.configuration?.title = summary(props)
        button.showsMenuAsPrimaryAction = true
        button.menu = makeMenu(props, node)
        button.sizeToFit()
        show(props.title, with: button)
        button.accessibilityValue = summary(props)
    }

    private func makeMenu(_ props: Props, _ node: Node) -> UIMenu {
        UIMenu(children: props.options.enumerated().map { index, name in
            UIAction(
                title: name,
                attributes: .keepsMenuPresented,
                state: props.chosen.contains(index) ? .on : .off
            ) { [weak self] _ in
                self?.toggle(index)
            }
        })
    }

    private func toggle(_ index: Int) {
        guard let node, let renderer else { return }
        var chosen = node.props.chosen
        if let at = chosen.firstIndex(of: index) {
            chosen.remove(at: at)
        } else {
            chosen.append(index)
            chosen.sort()
        }
        node.props.chosen = chosen
        let menu = makeMenu(node.props, node)
        button.menu = menu
        button.contextMenuInteraction?.updateVisibleMenu { _ in menu }
        button.configuration?.title = summary(node.props)
        button.accessibilityValue = summary(node.props)
        button.sizeToFit()
        renderer.send(.chosen(node.id, chosen))
    }

    private func summary(_ props: Props) -> String {
        let names = props.chosen.compactMap { props.options.indices.contains($0) ? props.options[$0] : nil }
        return names.isEmpty ? "–" : names.joined(separator: ", ")
    }
}

final class TokensCell: FilledCell<UISearchTextField>, UITextFieldDelegate {
    private var updating = false
    private weak var shownNode: Node?

    override func prepare() {
        content.font = .preferredFont(forTextStyle: .body)
        content.adjustsFontForContentSizeCategory = true
        content.allowsDeletingTokens = true
        content.allowsCopyingTokens = true
        content.returnKeyType = .done
        content.delegate = self
        content.addAction(UIAction { [weak self] _ in self?.tokensChanged() }, for: .editingChanged)
    }

    override func configure(_ props: Props, _ node: Node) {
        updating = true
        defer { updating = false }
        if shownNode !== node {
            shownNode = node
            content.text = ""
        }
        content.placeholder = props.title
        content.accessibilityLabel = props.title
        let shown = content.tokens.compactMap { $0.representedObject as? String }
        if shown != props.tokens {
            content.tokens = props.tokens.map { text in
                let token = UISearchToken(icon: nil, text: text)
                token.representedObject = text
                return token
            }
        }
    }

    func textFieldShouldReturn(_: UITextField) -> Bool {
        commitDraft()
        return false
    }

    func textFieldDidEndEditing(_: UITextField) {
        commitDraft()
    }

    private func commitDraft() {
        let text = (content.text ?? "").trimmingCharacters(in: .whitespacesAndNewlines)
        guard !text.isEmpty else { return }
        updating = true
        let token = UISearchToken(icon: nil, text: text)
        token.representedObject = text
        content.insertToken(token, at: content.tokens.count)
        content.text = ""
        updating = false
        tokensChanged()
    }

    func textFieldDidChangeSelection(_: UITextField) {
        tokensChanged()
    }

    private func tokensChanged() {
        guard !updating, let node, let renderer else { return }
        let tokens = content.tokens.compactMap { $0.representedObject as? String }
        guard tokens != node.props.tokens else { return }
        node.props.tokens = tokens
        renderer.send(.tokensEdited(node.id, tokens))
    }
}

final class ToggleActionCell: FilledCell<UIButton> {
    override func prepare() {
        content.contentHorizontalAlignment = .leading
        content.addAction(UIAction { [weak self] _ in self?.toggled() }, for: .primaryActionTriggered)
    }

    override func configure(_ props: Props, _: Node) {
        var configuration = UIButton.Configuration.plain()
        configuration.title = props.title
        configuration.image = props.symbol?.image
        configuration.imagePadding = 6
        configuration.imagePlacement = .leading
        configuration.baseForegroundColor =
            !props.enabled ? .tertiaryLabel : props.role == .destructive ? .systemRed : .tintColor
        content.configuration = configuration
        content.isEnabled = props.enabled
        content.isSelected = props.on ?? false
        content.accessibilityLabel = props.title
    }

    private func toggled() {
        guard let node, let renderer, let controller = node.controller else { return }
        renderer.perform(node, from: controller, source: self) { [weak self, weak node] _ in
            guard let self, let node, self.node === node else { return }
            show(node, renderer: renderer)
        }
    }
}

final class PasteTarget: UIResponder {
    weak var node: Node?
    weak var renderer: Renderer?

    override init() {
        super.init()
        pasteConfiguration = UIPasteConfiguration(forAccepting: NSString.self)
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError() }

    override func paste(itemProviders: [NSItemProvider]) {
        guard let node, let renderer,
              let provider = itemProviders.first(where: { $0.canLoadObject(ofClass: NSString.self) })
        else { return }
        provider.loadObject(ofClass: NSString.self) { object, _ in
            guard let text = object as? String else { return }
            Task { @MainActor in renderer.send(.pasted(node.id, text)) }
        }
    }
}

final class PasteCell: FilledCell<UIStackView> {
    private let control = UIPasteControl(configuration: {
        let configuration = UIPasteControl.Configuration()
        configuration.displayMode = .iconAndLabel
        return configuration
    }())
    private let target = PasteTarget()

    override func prepare() {
        content.axis = .horizontal
        content.alignment = .center
        content.addArrangedSubview(control)
        content.addArrangedSubview(spacer())
        control.target = target
    }

    override func configure(_: Props, _ node: Node) {
        target.node = node
        target.renderer = renderer
    }
}

extension Day {
    init?(_ components: DateComponents) {
        guard let year = components.year, let month = components.month, let day = components.day else { return nil }
        self.init(year: year, month: month, day: day)
    }

    var components: DateComponents {
        DateComponents(year: year, month: month, day: day)
    }
}

extension Color {
    /// Converts to sRGB, clamping wide-gamut components to what the wire holds.
    init?(_ color: UIColor) {
        guard let space = CGColorSpace(name: CGColorSpace.sRGB),
              let converted = color.cgColor.converted(to: space, intent: .relativeColorimetric, options: nil),
              let components = converted.components,
              components.count >= 3
        else { return nil }
        func byte(_ value: CGFloat) -> UInt8 {
            UInt8((min(max(value, 0), 1) * 255).rounded())
        }
        self.init(red: byte(components[0]), green: byte(components[1]), blue: byte(components[2]))
    }

    var uiColor: UIColor {
        UIColor(
            red: CGFloat(red) / 255,
            green: CGFloat(green) / 255,
            blue: CGFloat(blue) / 255,
            alpha: 1
        )
    }
}
