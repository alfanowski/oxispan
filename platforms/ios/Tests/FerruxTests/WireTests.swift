import XCTest
@testable import Ferrux

final class WireTests: XCTestCase {
    private let neverCleared: Set<PropKey> = [
        .title, .role, .enabled, .purpose, .text, .on, .options, .moment, .range, .component, .data,
    ]

    func testEveryPropertyKeySetsItsField() throws {
        let expected = fullProps()
        for key in PropKey.allCases {
            let batch = try decode(batchBytes([setOp(key, payload(for: key))]))
            XCTAssertEqual(batch.ops.count, 1, "\(key)")
            var props = expected
            reset(&props, key)
            apply(try XCTUnwrap(batch.ops.first), to: &props)
            XCTAssertEqual(props, expected, "\(key)")
        }
    }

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

    func testSourceClearsBackToNone() throws {
        var props = Props()
        props.source = .asset("cover")
        let batch = try decode(batchBytes([clearOp(.source)]))
        apply(try XCTUnwrap(batch.ops.first), to: &props)
        XCTAssertNil(props.source)
    }

    func testUnknownPropertyKeyIsRefused() {
        XCTAssertThrowsError(try decode(batchBytes([[2, 1, 99]])))
        XCTAssertThrowsError(try decode(batchBytes([[1, 1, 99]])))
    }

    func testFlagsOutsideZeroAndOneAreRefused() {
        for key in [PropKey.enabled, .opens, .on, .refreshing, .persistent, .playing] {
            assertRejected(setOp(key, [2]), "\(key)")
        }
        assertRejected(setOp(.source, [2] + text("cover")), "source")
        assertRejected(setOp(.moment, [2]), "moment")
        assertRejected(setOp(.data, [0, 2]), "value")
        assertRejected(setOp(.request, [4, 2]), "pick file")
        assertRejected(setOp(.request, [0, 2]), "share text")
    }

    func testDaysAndTimesThatDoNotExistAreRefused() {
        let invalidDates = [
            day(2027, 2, 29),
            day(2100, 2, 29),
            day(2026, 13, 1),
            day(2026, 4, 31),
            day(2026, 1, 0),
            varint(65536) + [1, 1],
        ]
        for date in invalidDates {
            assertRejected(setOp(.moment, [0] + date), "date \(date)")
            assertRejected(setOp(.period, date + day(2026, 1, 1)), "period \(date)")
            assertRejected(setOp(.marked, varint(1) + date), "marked \(date)")
        }
        let validLeap = try? decode(batchBytes([setOp(.moment, [0] + day(2028, 2, 29))]))
        var props = Props()
        if let op = validLeap?.ops.first { apply(op, to: &props) }
        XCTAssertEqual(props.moment, .date(year: 2028, month: 2, day: 29))

        for time: [UInt8] in [[24, 0], [23, 60]] {
            assertRejected(setOp(.moment, [1] + time), "time \(time)")
            let event = [10] + text("Dinner") + day(2026, 12, 24) + time
                + day(2026, 12, 24) + [21, 0] + [0]
            assertRejected(setOp(.request, event), "event time \(time)")
        }
    }

    func testIndicesBeyondThirtyTwoBitsAreRefused() {
        let tooBig = varint(UInt64(UInt32.max) + 1)
        assertRejected(setOp(.selected, tooBig), "selected")
        assertRejected(setOp(.badge, tooBig), "badge")
        assertRejected(setOp(.chosen, varint(1) + tooBig), "chosen")
        assertRejected(setOp(.request, [2] + tooBig), "pick media")

        var props = Props()
        for op in try! decode(batchBytes([
            setOp(.selected, varint(UInt64(UInt32.max))),
            setOp(.badge, varint(UInt64(UInt32.max))),
            setOp(.chosen, varint(2) + varint(0) + varint(UInt64(UInt32.max))),
        ])).ops {
            apply(op, to: &props)
        }
        XCTAssertEqual(props.selected, Int(UInt32.max))
        XCTAssertEqual(props.badge, Int(UInt32.max))
        XCTAssertEqual(props.chosen, [0, Int(UInt32.max)])
    }

    func testAnEventRefusesANonFiniteNumber() {
        for number in [Double.nan, .infinity, -.infinity] {
            XCTAssertThrowsError(try Event.slid(1, number).bytes, "slid \(number)")
            XCTAssertThrowsError(try Event.spanned(1, number, 1).bytes, "spanned \(number)")
            XCTAssertThrowsError(try Event.reported(1, 0, [.number(number)]).bytes, "number \(number)")
            XCTAssertThrowsError(try Event.reported(1, 0, [.numbers([number])]).bytes, "numbers \(number)")
        }
    }

    private func assertRejected(_ op: [UInt8], _ message: String) {
        XCTAssertThrowsError(try decode(batchBytes([op])), message)
    }

    private func batchBytes(_ ops: [[UInt8]]) -> [UInt8] {
        [1] + varint(1) + varint(UInt64(ops.count)) + ops.flatMap { $0 }
    }

    private func setOp(_ key: PropKey, _ payload: [UInt8]) -> [UInt8] {
        [1] + varint(1) + [key.rawValue] + payload
    }

    private func clearOp(_ key: PropKey) -> [UInt8] {
        [2] + varint(1) + [key.rawValue]
    }

    private func decode(_ bytes: [UInt8]) throws -> Batch {
        try bytes.withUnsafeBufferPointer { try Batch($0) }
    }

    private func apply(_ op: Op, to props: inout Props) {
        switch op {
        case .set(_, let change):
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

    private func text(_ value: String) -> [UInt8] {
        varint(UInt64(value.utf8.count)) + Array(value.utf8)
    }

    private func number(_ value: Double) -> [UInt8] {
        let bits = value.bitPattern.littleEndian
        return withUnsafeBytes(of: bits) { Array($0) }
    }

    private func flag(_ value: Bool) -> [UInt8] {
        [value ? 1 : 0]
    }

    private func day(_ year: Int, _ month: Int, _ day: Int) -> [UInt8] {
        varint(UInt64(year)) + [UInt8(month), UInt8(day)]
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

    private func payload(for key: PropKey) -> [UInt8] {
        let props = fullProps()
        switch key {
        case .title: return text(props.title)
        case .detail: return text(props.detail ?? "")
        case .symbol: return [props.symbol!.rawValue]
        case .role: return [props.role.rawValue]
        case .enabled: return flag(props.enabled)
        case .opens: return flag(props.opens)
        case .purpose: return [props.purpose.rawValue]
        case .text: return text(props.text) + varint(0)
        case .on: return flag(props.on!)
        case .options:
            return varint(UInt64(props.options.count)) + props.options.flatMap(text)
        case .selected: return varint(UInt64(props.selected!))
        case .moment:
            return [0] + day(2028, 2, 29)
        case .range:
            return number(props.range.lowerBound) + number(props.range.upperBound)
                + flag(true) + number(props.step!)
        case .amount: return number(props.amount)
        case .source: return flag(true) + text("https://example.com/a.png")
        case .badge: return varint(UInt64(props.badge!))
        case .refreshing: return flag(props.refreshing!)
        case .tip: return text(props.tip ?? "")
        case .span:
            return number(props.span!.from) + number(props.span!.to)
        case .period:
            let period = props.period!
            return day(period.from.year, period.from.month, period.from.day)
                + day(period.to.year, period.to.month, period.to.day)
        case .marked:
            return varint(UInt64(props.marked.count))
                + props.marked.flatMap { day($0.year, $0.month, $0.day) }
        case .color:
            let color = props.color!
            return [color.red, color.green, color.blue]
        case .font: return text(props.font)
        case .chosen:
            return varint(UInt64(props.chosen.count))
                + props.chosen.flatMap { varint(UInt64($0)) }
        case .tokens:
            return varint(UInt64(props.tokens.count)) + props.tokens.flatMap(text)
        case .request: return [15]
        case .address: return text(props.address ?? "")
        case .hosts:
            return varint(UInt64(props.hosts.count)) + props.hosts.flatMap(text)
        case .persistent: return flag(props.persistent)
        case .playing: return flag(props.playing)
        case .coordinate:
            let coordinate = props.coordinate!
            return number(coordinate.latitude) + number(coordinate.longitude)
        case .drawing:
            return varint(UInt64(props.drawing!.count)) + Array(props.drawing!) + varint(0)
        case .component: return text(props.component)
        case .data:
            return [4] + varint(2) + [0, 1, 2] + text("a")
        }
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
