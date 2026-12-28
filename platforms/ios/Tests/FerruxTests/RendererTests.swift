import XCTest
import UIKit
@testable import Ferrux

@MainActor
final class RendererTests: XCTestCase {
    private final class Sink: CoreSink {
        var events: [Event] = []
        func send(_ event: Event) { events.append(event) }
    }

    func testConfirmedActionStaysPerformedWhenItsNodeGoesDuringAlertDismissal() throws {
        let sink = Sink()
        let renderer = Renderer(window: nil, modules: [], drawings: [], sink: sink)
        renderer.apply(try batch(sequence: 1, ops: [
            create(1, .action),
            place(parent: 0, child: 1, after: nil),
        ]))
        let action = try XCTUnwrap(renderer.node(1))

        let coordinator = TransitionStub()
        let alert = DismissalController()
        alert.coordinator = coordinator

        var outcomes: [Bool] = []
        renderer.confirmed(action, ask: nil, alert: alert, from: nil, source: nil, page: nil) {
            outcomes.append($0)
        }
        XCTAssertEqual(sink.events.count, 1)
        guard case .activated(1) = sink.events[0] else {
            return XCTFail("the confirmed action did not send Activated")
        }

        // The core's reply to the event removes the row before the alert finishes dismissing.
        renderer.apply(try batch(sequence: 2, ops: [remove(1)]))
        XCTAssertNil(renderer.node(1))
        alert.dismissing = false
        alert.presentedBy = nil
        coordinator.finish()

        XCTAssertEqual(outcomes, [true])
    }

    private func batch(sequence: UInt64, ops: [[UInt8]]) throws -> Batch {
        let bytes = [1] + varint(sequence) + varint(UInt64(ops.count)) + ops.flatMap { $0 }
        return try bytes.withUnsafeBufferPointer { try Batch($0) }
    }

    private func create(_ id: UInt64, _ kind: Kind) -> [UInt8] {
        [0] + varint(id) + [kind.rawValue]
    }

    private func place(parent: UInt64, child: UInt64, after: UInt64?) -> [UInt8] {
        [3] + varint(parent) + varint(child) + varint(after ?? 0)
    }

    private func remove(_ id: UInt64) -> [UInt8] {
        [4] + varint(id)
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
}
