// Written by `cargo run -p theatre --bin bindings` from the Rust declaration. Change that, not this.
import Oxispan

/// A theatre seen from above, to choose a seat.
public struct SeatingPlan: Component {
    /// The seats, row by row, from the stage.
    public var seats: [Seat]
    /// How many seats a row has.
    public var columns: Int
    /// The seat that the user has chosen.
    public var chosen: Optional<Int>
}

extension SeatingPlan {
    public static func read(_ value: WireValue) -> Self? {
        guard let fields = value.fields(3),
              let seats = [Seat].read(fields[0]),
              let columns = Int.read(fields[1]),
              let chosen = Optional<Int>.read(fields[2])
        else { return nil }
        return Self(seats: seats, columns: columns, chosen: chosen)
    }

    public var value: WireValue { .list([seats.value, columns.value, chosen.value]) }
}

extension SeatingPlan {
    public typealias Event = SeatingPlanEvent
    public static let name = "SeatingPlan"
    public static let spoken = Spoken.parts
    public static var origin: Origin {
        Origin(bindings: 0x16d6c987a020391b, library: oxispan_contract_SeatingPlan(), command: "cargo run -p theatre --bin bindings")
    }
}

/// What a `SeatingPlan` reports.
public enum SeatingPlanEvent: Report {
    /// A free seat was touched.
    case chosen(seat: Int)

    public var report: (event: UInt8, values: [WireValue]) {
        switch self {
        case .chosen(let seat): (0, [seat.value])
        }
    }
}

/// Draws a `SeatingPlan`. What `part(at:)` has to say:
///
/// Each seat: its name, and whether it is free. A free one can be chosen.
public protocol SeatingPlanDrawing: Drawing where Shown == SeatingPlan {}

/// The mathematics of `SeatingPlan`, in Rust. Any of it can be asked for on every frame.
enum SeatingPlanGeometry {
    /// How high a plan of `seats` seats is, when it is 1 wide.
    static func height(seats: Int, columns: Int) -> Double {
        oxispan_SeatingPlan_height(UInt32(seats), UInt32(columns))
    }

    /// Where `seat` is.
    static func place(seat: Int, columns: Int) -> SeatingPlanPlace {
        var place = SeatingPlanPlace()
        oxispan_SeatingPlan_place(UInt32(seat), UInt32(columns), &place)
        return place
    }

    /// The seat under a finger, or `seats` when there is none there.
    static func touched(left: Double, top: Double, seats: Int, columns: Int) -> Int {
        Int(oxispan_SeatingPlan_touched(left, top, UInt32(seats), UInt32(columns)))
    }
}

/// A line through values, over numbers or over days.
public struct Chart: Component {
    /// Where the values are, from the lowest. Days count from 1 January 1970.
    public var xs: [Double]
    /// The values, one for each of `xs`.
    public var ys: [Double]
    /// Whether `xs` are days.
    public var days: Bool
    /// What is being counted or measured, as in "320 words".
    public var unit: Optional<String>
    /// What the values are over, as in "Page": read aloud, never drawn.
    public var across: Optional<String>
    /// The lowest value there is room for.
    public var bottom: Double
    /// The highest value there is room for.
    public var top: Double
}

extension Chart {
    public static func read(_ value: WireValue) -> Self? {
        guard let fields = value.fields(7),
              let xs = [Double].read(fields[0]),
              let ys = [Double].read(fields[1]),
              let days = Bool.read(fields[2]),
              let unit = Optional<String>.read(fields[3]),
              let across = Optional<String>.read(fields[4]),
              let bottom = Double.read(fields[5]),
              let top = Double.read(fields[6])
        else { return nil }
        return Self(xs: xs, ys: ys, days: days, unit: unit, across: across, bottom: bottom, top: top)
    }

    public var value: WireValue { .list([xs.value, ys.value, days.value, unit.value, across.value, bottom.value, top.value]) }
}

extension Chart {
    public typealias Event = ChartEvent
    public static let name = "Chart"
    public static let spoken = Spoken.values
    public static var origin: Origin {
        Origin(bindings: 0x199715cf5601988b, library: oxispan_contract_Chart(), command: "cargo run -p theatre --bin bindings")
    }
}

/// What a `Chart` reports.
public enum ChartEvent: Report {
    /// The finger that was reading the values let go.
    case read(point: Int)

    public var report: (event: UInt8, values: [WireValue]) {
        switch self {
        case .read(let point): (0, [point.value])
        }
    }
}

/// Draws a `Chart`. What `part(at:)` has to say:
///
/// Each value with its unit, and where it is: the number or the day.
public protocol ChartDrawing: Drawing where Shown == Chart {}

/// The mathematics of `Chart`, in Rust. Any of it can be asked for on every frame.
enum ChartGeometry {
    /// The span that shows all of `xs`. It is never empty, even when they are.
    static func whole(xs: [Double]) -> ChartSpan {
        var place = ChartSpan()
        oxispan_Chart_whole(xs, UInt32(xs.count), &place)
        return place
    }

    /// The span to show after a gesture, starting from `low` to `high`.
    ///
    /// The fingers are at `at`, from 0 to 1 across. They have moved by `shift`, in widths
    /// of the chart, and spread by `zoom`, where 2 shows half as much. It never leaves the
    /// data, nor shows less than the average distance between two points.
    static func visible(xs: [Double], low: Double, high: Double, at: Double, shift: Double, zoom: Double) -> ChartSpan {
        var place = ChartSpan()
        oxispan_Chart_visible(xs, UInt32(xs.count), low, high, at, shift, zoom, &place)
        return place
    }

    /// Where `value` is between `low` and `high`, from 0 to 1.
    static func place(value: Double, low: Double, high: Double) -> Double {
        oxispan_Chart_place(value, low, high)
    }

    /// What is at `place`, from 0 to 1, between `low` and `high`.
    static func value(place: Double, low: Double, high: Double) -> Double {
        oxispan_Chart_value(place, low, high)
    }

    /// Writes the round numbers from `low` to `high`, as many as fit in `round`, and gives
    /// back how many they are.
    static func ticks(low: Double, high: Double, round: inout [Double]) -> Int {
        Int(oxispan_Chart_ticks(low, high, &round, UInt32(round.count)))
    }

    /// As `ticks`, for days: whole days, Mondays, or the first of a month or of a year.
    static func dates(low: Double, high: Double, round: inout [Double]) -> Int {
        Int(oxispan_Chart_dates(low, high, &round, UInt32(round.count)))
    }

    /// Writes the line between `low` and `high` and gives back how many points it has.
    ///
    /// Each point is two numbers, across and up, both from 0 to 1. `points` has room for
    /// eight numbers for each pixel across, and four more: when the data has more points
    /// than that, the line keeps what a pixel can show, highest and lowest included.
    static func trace(xs: [Double], ys: [Double], low: Double, high: Double, bottom: Double, top: Double, points: inout [Double]) -> Int {
        Int(oxispan_Chart_trace(xs, UInt32(xs.count), ys, UInt32(ys.count), low, high, bottom, top, &points, UInt32(points.count)))
    }

    /// Which of `xs` is closest to `x`; 0 when there are none.
    static func nearest(xs: [Double], x: Double) -> Int {
        Int(oxispan_Chart_nearest(xs, UInt32(xs.count), x))
    }
}

/// One place to sit.
public struct Seat: Datum {
    /// What is written on it, as in "B4".
    public var name: String
    /// Whether somebody has it.
    public var taken: Bool
}

extension Seat {
    public static func read(_ value: WireValue) -> Self? {
        guard let fields = value.fields(2),
              let name = String.read(fields[0]),
              let taken = Bool.read(fields[1])
        else { return nil }
        return Self(name: name, taken: taken)
    }

    public var value: WireValue { .list([name.value, taken.value]) }
}

/// Everything that draws a component of this app: what `OxispanApp.drawings` returns.
enum Drawings {
    @MainActor static let all: [any Drawing.Type] = [
        SeatingPlanView.self,
        ChartView.self,
    ]
}
