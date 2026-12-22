import Accessibility
import UIKit

/// `Custom`: a title, and under it whatever the app draws.
final class CustomCell: FilledCell<UIStackView> {
    private let label = UILabel()
    private var stage: (component: String, view: any Stage)?

    override func prepare() {
        content.axis = .vertical
        content.spacing = 12
        content.addArrangedSubview(label)
        label.font = .preferredFont(forTextStyle: .headline)
        label.adjustsFontForContentSizeCategory = true
        label.numberOfLines = 0
        // The stage says it, together with what it is the title of.
        label.isAccessibilityElement = false
    }

    override func configure(_ props: Props, _: Node) {
        label.text = props.title
        if stage?.component != props.component, let renderer {
            stage?.view.removeFromSuperview()
            let view = makeStage(for: renderer.drawing(of: props.component))
            content.addArrangedSubview(view)
            stage = (props.component, view)
        }
        stage?.view.show(props.data, title: props.title)
    }

    private func makeStage<D: Drawing>(for _: D.Type) -> any Stage {
        DrawingStage<D> { [weak self] event in
            // A cell is reused, so the node is the one it shows now.
            guard let self, let node else { return }
            let (event, values) = event.report
            renderer?.send(.reported(node.id, event, values))
        }
    }
}

/// Holds a drawing, whatever it draws.
@MainActor
private protocol Stage: UIView {
    func show(_ data: WireValue, title: String)
}

/// Gives a drawing its data, and reads it aloud as its contract says.
private final class DrawingStage<D: Drawing>: UIView, Stage, @MainActor AXChart {
    private let drawing: D
    private var shown: WireValue?
    /// The value being read, for a component that is one thing with many.
    private var position = 0
    private var elements: [Int: PartElement] = [:]

    init(report: @escaping @MainActor (D.Shown.Event) -> Void) {
        drawing = D(report: report)
        super.init(frame: .zero)
        drawing.translatesAutoresizingMaskIntoConstraints = false
        addSubview(drawing)
        NSLayoutConstraint.activate([
            drawing.leadingAnchor.constraint(equalTo: leadingAnchor),
            drawing.trailingAnchor.constraint(equalTo: trailingAnchor),
            drawing.topAnchor.constraint(equalTo: topAnchor),
            drawing.bottomAnchor.constraint(equalTo: bottomAnchor),
        ])
        switch D.Shown.spoken {
        case .parts: accessibilityContainerType = .semanticGroup
        case .values: (isAccessibilityElement, accessibilityTraits) = (true, .adjustable)
        }
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError() }

    func show(_ data: WireValue, title: String) {
        accessibilityLabel = title
        // Unchanged numbers share their storage, so this costs nothing when only the title is new.
        guard data != shown else { return }
        guard let read = D.Shown.read(data) else {
            fatalError("Ferrux: this is not a \(D.Shown.name): its bindings are out of date")
        }
        shown = data
        drawing.show(read)
        elements = elements.filter { $0.key < drawing.partCount }
        position = max(0, min(position, drawing.partCount - 1))
    }

    // MARK: One thing with many values

    override var accessibilityValue: String? {
        get {
            guard D.Shown.spoken == .values, position < drawing.partCount else { return nil }
            let part = drawing.part(at: position)
            return [part.label, part.value].compactMap(\.self).joined(separator: ", ")
        }
        set {}
    }

    override func accessibilityIncrement() { position = max(0, min(position + 1, drawing.partCount - 1)) }

    override func accessibilityDecrement() { position = max(position - 1, 0) }

    var accessibilityChartDescriptor: AXChartDescriptor? {
        get {
            let graph = drawing.audioGraph
            graph?.title = accessibilityLabel
            return graph
        }
        set {}
    }

    // MARK: Several things

    // Made when a screen reader asks for them, since there can be many and most people never do.

    override func accessibilityElementCount() -> Int { D.Shown.spoken == .parts ? drawing.partCount : 0 }

    override func accessibilityElement(at index: Int) -> Any? {
        guard D.Shown.spoken == .parts, index >= 0, index < drawing.partCount else { return nil }
        if let known = elements[index] { return known }
        let element = PartElement(index: index, container: self) { [weak self] in
            guard let self, index < drawing.partCount else { return nil }
            var part = drawing.part(at: index)
            part.frame = drawing.convert(part.frame, to: self)
            return part
        }
        elements[index] = element
        return element
    }

    override func index(ofAccessibilityElement element: Any) -> Int {
        (element as? PartElement).map(\.index) ?? NSNotFound
    }
}

/// A part of a drawing. It asks each time, so it never says what is no longer true.
private final class PartElement: UIAccessibilityElement {
    let index: Int
    private let part: @MainActor () -> Part?

    init(index: Int, container: UIView, part: @escaping @MainActor () -> Part?) {
        (self.index, self.part) = (index, part)
        super.init(accessibilityContainer: container)
    }

    override var accessibilityLabel: String? {
        get { part()?.label }
        set {}
    }

    override var accessibilityValue: String? {
        get { part()?.value }
        set {}
    }

    override var accessibilityTraits: UIAccessibilityTraits {
        get {
            guard let part = part() else { return .none }
            var traits: UIAccessibilityTraits = part.activate == nil ? .staticText : .button
            if part.isChosen { traits.insert(.selected) }
            return traits
        }
        set {}
    }

    override var accessibilityFrameInContainerSpace: CGRect {
        get { part()?.frame ?? .zero }
        set {}
    }

    override func accessibilityActivate() -> Bool {
        guard let activate = part()?.activate else { return false }
        activate()
        return true
    }
}
