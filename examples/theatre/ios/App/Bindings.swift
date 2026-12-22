// Written by `cargo run -p theatre --bin bindings` from the Rust declaration. Change that, not this.
import Ferrux
import FerruxChart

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
        Origin(bindings: 0x16d6c987a020391b, library: ferrux_contract_SeatingPlan(), command: "cargo run -p theatre --bin bindings")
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
        ferrux_SeatingPlan_height(UInt32(seats), UInt32(columns))
    }

    /// Where `seat` is.
    static func place(seat: Int, columns: Int) -> SeatingPlanPlace {
        var place = SeatingPlanPlace()
        ferrux_SeatingPlan_place(UInt32(seat), UInt32(columns), &place)
        return place
    }

    /// The seat under a finger, or `seats` when there is none there.
    static func touched(left: Double, top: Double, seats: Int, columns: Int) -> Int {
        Int(ferrux_SeatingPlan_touched(left, top, UInt32(seats), UInt32(columns)))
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

/// Everything that draws a component of this app: what `FerruxApp.drawings` returns.
enum Drawings {
    @MainActor static let all: [any Drawing.Type] = [
        ChartView.self,
        SeatingPlanView.self,
    ]
}
