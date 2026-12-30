import Accessibility

// What the bindings of a custom component are made of. See docs/spec/custom-components.md.

/// Draws a custom component. It is a view that knows its own height, given its width.
///
/// The bindings of each component declare the protocol to adopt: `SeatingPlanDrawing` for a
/// `SeatingPlan`, adopted by a `SeatingPlanView`.
@MainActor
public protocol Drawing: UIView {
    associatedtype Shown: Component

    /// `report` tells the core what the user did, once it is finished. After the component has
    /// left the page it does nothing.
    init(report: @escaping @MainActor (Shown.Event) -> Void)

    /// Shows `data` from now on. Called before the view is first laid out, then for each change.
    func show(_ data: Shown)

    /// How many things there are to read aloud.
    var partCount: Int { get }

    /// One of them. The contract says what about it.
    func part(at index: Int) -> Part

    /// What VoiceOver plays as sound, for a component that is a chart.
    var audioGraph: AXChartDescriptor? { get }
}

extension Drawing {
    public var audioGraph: AXChartDescriptor? { nil }

    static var component: String { Shown.name }

    /// Stops the app if its Swift and its Rust would not understand each other.
    static func checkOrigin() {
        let origin = Shown.origin
        guard origin.bindings == origin.library else {
            fatalError(
                "Oxispan: the bindings of \(component) are not those of the Rust library: run `\(origin.command)`, then build again"
            )
        }
    }
}

/// One thing that a screen reader can reach.
public struct Part {
    /// What it is.
    public var label: String
    /// How it is now, if that changes.
    public var value: String?
    /// Where it is, in the coordinates of the drawing.
    public var frame: CGRect
    /// Whether it is the chosen one.
    public var isChosen: Bool
    /// What a double tap does, if it does something.
    public var activate: (@MainActor () -> Void)?

    public init(
        label: String, value: String? = nil, frame: CGRect, isChosen: Bool = false,
        activate: (@MainActor () -> Void)? = nil
    ) {
        (self.label, self.value, self.frame) = (label, value, frame)
        (self.isChosen, self.activate) = (isChosen, activate)
    }
}

/// How a component is read aloud.
public enum Spoken: Sendable {
    /// As several things, each found by touch.
    case parts
    /// As one thing with many values, which a swipe up or down goes through.
    case values
}

/// What a component shows.
public protocol Component: Datum {
    associatedtype Event: Report
    static var name: String { get }
    static var spoken: Spoken { get }
    static var origin: Origin { get }
}

/// Which contract each side of a component was made from, as a fingerprint.
///
/// C does not notice that a function has got other parameters: it reads whatever is there. So the
/// two are compared before anything of the component is used.
public struct Origin: Sendable {
    let bindings, library: UInt64
    /// What writes the bindings again.
    let command: String

    public init(bindings: UInt64, library: UInt64, command: String) {
        (self.bindings, self.library, self.command) = (bindings, library, command)
    }
}

/// What a component tells the core.
public protocol Report {
    var report: (event: UInt8, values: [WireValue]) { get }
}

/// What crosses for a custom component. It says what it is.
public enum WireValue: Equatable, Sendable {
    case flag(Bool)
    case number(Double)
    case text(String)
    case numbers([Double])
    case list([WireValue])

    /// How many lists can be inside one another, as in `crates/protocol/src/value.rs`.
    static let deepest = 16

    /// The fields of a record, if they are as many as it has.
    public func fields(_ count: Int) -> [WireValue]? {
        guard case .list(let fields) = self, fields.count == count else { return nil }
        return fields
    }
}

/// Something that can cross.
public protocol Datum: Equatable, Sendable {
    /// What `value` holds, if it has this shape.
    static func read(_ value: WireValue) -> Self?
    static func readAll(_ value: WireValue) -> [Self]?
    static func value(of all: [Self]) -> WireValue
    var value: WireValue { get }
}

extension Datum {
    public static func readAll(_ value: WireValue) -> [Self]? {
        guard case .list(let values) = value else { return nil }
        let read = values.compactMap(Self.read)
        return read.count == values.count ? read : nil
    }

    public static func value(of all: [Self]) -> WireValue { .list(all.map(\.value)) }
}

extension Bool: Datum {
    public static func read(_ value: WireValue) -> Bool? {
        guard case .flag(let flag) = value else { return nil }
        return flag
    }

    public var value: WireValue { .flag(self) }
}

/// Many of them cross packed, and are handed over without a copy.
extension Double: Datum {
    public static func read(_ value: WireValue) -> Double? {
        guard case .number(let number) = value else { return nil }
        return number
    }

    public static func readAll(_ value: WireValue) -> [Double]? {
        guard case .numbers(let numbers) = value else { return nil }
        return numbers
    }

    public static func value(of all: [Double]) -> WireValue { .numbers(all) }

    public var value: WireValue { .number(self) }
}

extension Int: Datum {
    public static func read(_ value: WireValue) -> Int? { Double.read(value).flatMap(Int.init(exactly:)) }

    public var value: WireValue { .number(Double(self)) }
}

extension String: Datum {
    public static func read(_ value: WireValue) -> String? {
        guard case .text(let text) = value else { return nil }
        return text
    }

    public var value: WireValue { .text(self) }
}

extension Array: Datum where Element: Datum {
    public static func read(_ value: WireValue) -> [Element]? { Element.readAll(value) }

    public var value: WireValue { Element.value(of: self) }
}

extension Optional: Datum where Wrapped: Datum {
    public static func read(_ value: WireValue) -> Wrapped?? {
        guard case .list(let values) = value, values.count < 2 else { return nil }
        guard let first = values.first else { return .some(nil) }
        return Wrapped.read(first).map(Optional.some)
    }

    public var value: WireValue { .list(map { [$0.value] } ?? []) }
}
