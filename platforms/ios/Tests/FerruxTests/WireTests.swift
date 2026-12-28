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

    // Edges the vector file does not name, kept only where it has no line.

    func testBadFlagsInDataAndRequestsAreRefused() {
        let badFlags: [(String, [UInt8])] = [
            ("data", setOp(.data, [0, 2])),
            ("share text", setOp(.request, [0, 2])),
            ("pick file", setOp(.request, [4, 2])),
        ]
        for (name, op) in badFlags {
            XCTAssertThrowsError(try decode(batchBytes([op])), name)
        }
    }

    func testInvalidDaysAndTimesOutsideTheVectorAreRefused() {
        let overflowYear = varint(65536) + [1, 1]
        for (key, payload) in [
            (PropKey.moment, [0] + overflowYear),
            (PropKey.period, overflowYear + day(2026, 1, 1)),
            (PropKey.marked, varint(1) + overflowYear),
            (PropKey.marked, varint(1) + day(2100, 2, 29)),
        ] {
            XCTAssertThrowsError(try decode(batchBytes([setOp(key, payload)])), "\(key) \(payload)")
        }
        for time: [UInt8] in [[24, 0], [23, 60]] {
            let event = [10] + text("Dinner") + day(2026, 12, 24) + time
                + day(2026, 12, 24) + [21, 0] + [0]
            XCTAssertThrowsError(try decode(batchBytes([setOp(.request, event)])), "event \(time)")
        }
    }

    func testIndicesBeyondThirtyTwoBitsOutsideTheVectorAreRefused() {
        let tooBig = varint(UInt64(UInt32.max) + 1)
        for (name, op) in [
            ("chosen", setOp(.chosen, varint(1) + tooBig)),
            ("media", setOp(.request, [2] + tooBig)),
        ] {
            XCTAssertThrowsError(try decode(batchBytes([op])), name)
        }
    }

    func testIndicesAtTheirMissingMaximumAreRead() throws {
        let max = varint(UInt64(UInt32.max))
        var props = Props()
        for op in try decode(batchBytes([
            setOp(.selected, max),
            setOp(.chosen, varint(1) + max),
            setOp(.request, [2] + max),
        ])).ops {
            apply(op, to: &props)
        }
        XCTAssertEqual(props.selected, Int(UInt32.max))
        XCTAssertEqual(props.chosen, [Int(UInt32.max)])
        XCTAssertEqual(props.request, .pickMedia(limit: UInt32.max))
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

    private func day(_ year: Int, _ month: Int, _ day: Int) -> [UInt8] {
        varint(UInt64(year)) + [UInt8(month), UInt8(day)]
    }
}
