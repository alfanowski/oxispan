import XCTest
@testable import Ferrux

final class WireTests: XCTestCase {
    private let neverCleared: Set<PropKey> = [
        .title, .role, .enabled, .purpose, .text, .on, .options, .moment, .range, .refreshing,
        .tip, .period, .marked, .color, .font, .chosen, .tokens, .request, .address, .hosts,
        .persistent, .playing, .coordinate, .drawing, .component, .data,
    ]

    func testEveryPropertyKeyClearsItsFieldOrSaysTheCoreNeverDoes() throws {
        let full = fullProps()
        for key in PropKey.allCases {
            let bytes = batchBytes([clearOp(key)])
            if neverCleared.contains(key) {
                XCTAssertThrowsError(try decode(bytes), "\(key)")
                continue
            }
            let batch = try decode(bytes)
            var props = full
            apply(try XCTUnwrap(batch.ops.first), to: &props)
            XCTAssertEqual(props, cleared(full, key), "\(key)")
        }
    }

    func testAnEventRefusesANonFiniteNumber() {
        for number in [Double.nan, .infinity, -.infinity] {
            XCTAssertThrowsError(try Event.slid(1, number).bytes, "slid \(number)")
            XCTAssertThrowsError(try Event.spanned(1, number, 1).bytes, "spanned \(number)")
            XCTAssertThrowsError(try Event.reported(1, 0, [.number(number)]).bytes, "number \(number)")
            XCTAssertThrowsError(try Event.reported(1, 0, [.numbers([number])]).bytes, "numbers \(number)")
        }
    }

    private func batchBytes(_ ops: [[UInt8]]) -> [UInt8] {
        [1] + varint(1) + varint(UInt64(ops.count)) + ops.flatMap { $0 }
    }

    private func clearOp(_ key: PropKey) -> [UInt8] {
        [2] + varint(1) + [key.rawValue]
    }

    private func decode(_ bytes: [UInt8]) throws -> Batch {
        try bytes.withUnsafeBufferPointer { try Batch($0) }
    }

    private func apply(_ op: Op, to props: inout Props) {
        switch op {
        case .set(_, _, let change), .clear(_, _, let change):
            change(&props)
        case .write(_, let text, _):
            props.text = text
        case .drawing(_, let data, _):
            props.drawing = data
        case .create, .place, .remove:
            XCTFail("not a property op")
        }
    }

    private func varint(_ value: UInt64) -> [UInt8] {
        var value = value
        var out: [UInt8] = []
        while value >= 0x80 {
            out.append(UInt8(value & 0x7f) | 0x80)
            value >>= 7
        }
        out.append(UInt8(value))
        return out
    }

    private func fullProps() -> Props {
        var props = Props()
        props.title = "Title"
        props.detail = "Detail"
        props.symbol = .favorite
        props.role = .destructive
        props.enabled = false
        props.opens = true
        props.purpose = .email
        props.text = "typed"
        props.on = true
        props.options = ["One", "Two"]
        props.selected = 1
        props.moment = .date(year: 2028, month: 2, day: 29)
        props.range = -1...2
        props.step = 0.5
        props.amount = 0.5
        props.source = .url("https://example.com/a.png")
        props.badge = 7
        props.refreshing = true
        props.tip = "Tip"
        props.span = Span(from: -0.5, to: 0.5)
        props.period = Period(
            from: Day(year: 2026, month: 12, day: 31),
            to: Day(year: 2027, month: 1, day: 1)
        )
        props.marked = [Day(year: 2026, month: 12, day: 31)]
        props.color = Color(red: 0, green: 128, blue: 255)
        props.font = "Georgia"
        props.chosen = [0, 2]
        props.tokens = ["draft", "è"]
        props.request = .currentLocation
        props.address = "https://example.com/notes"
        props.hosts = ["example.com"]
        props.persistent = true
        props.playing = true
        props.coordinate = Coordinate(latitude: 45.0703, longitude: 7.6869)!
        props.drawing = Data([0, 1, 2, 3])
        props.component = "SeatingPlan"
        props.data = .list([.flag(true), .text("a")])
        return props
    }

    private func cleared(_ full: Props, _ key: PropKey) -> Props {
        var props = full
        reset(&props, key)
        return props
    }

    /// Returns one field to what `Props()` says before the property is set.
    private func reset(_ props: inout Props, _ key: PropKey) {
        let blank = Props()
        switch key {
        case .title: props.title = blank.title
        case .detail: props.detail = blank.detail
        case .symbol: props.symbol = blank.symbol
        case .role: props.role = blank.role
        case .enabled: props.enabled = blank.enabled
        case .opens: props.opens = blank.opens
        case .purpose: props.purpose = blank.purpose
        case .text: props.text = blank.text
        case .on: props.on = blank.on
        case .options: props.options = blank.options
        case .selected: props.selected = blank.selected
        case .moment: props.moment = blank.moment
        case .range:
            props.range = blank.range
            props.step = blank.step
        case .amount: props.amount = blank.amount
        case .source: props.source = blank.source
        case .badge: props.badge = blank.badge
        case .refreshing: props.refreshing = blank.refreshing
        case .tip: props.tip = blank.tip
        case .span: props.span = blank.span
        case .period: props.period = blank.period
        case .marked: props.marked = blank.marked
        case .color: props.color = blank.color
        case .font: props.font = blank.font
        case .chosen: props.chosen = blank.chosen
        case .tokens: props.tokens = blank.tokens
        case .request: props.request = blank.request
        case .address: props.address = blank.address
        case .hosts: props.hosts = blank.hosts
        case .persistent: props.persistent = blank.persistent
        case .playing: props.playing = blank.playing
        case .coordinate: props.coordinate = blank.coordinate
        case .drawing: props.drawing = blank.drawing
        case .component: props.component = blank.component
        case .data: props.data = blank.data
        }
    }
}
