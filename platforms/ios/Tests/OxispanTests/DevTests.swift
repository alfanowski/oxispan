#if DEBUG
import Darwin
import Network
import Synchronization
import UIKit
import XCTest
@testable import Oxispan

private struct NoReport: Report {
    var report: (event: UInt8, values: [WireValue]) { (0, []) }
}

private struct SeatingPlanData: Component {
    typealias Event = NoReport
    static let name = "SeatingPlan"
    static let spoken = Spoken.parts
    static let origin = Origin(bindings: 0x0123_4567_89ab_cdef, library: 0, command: "test")
    var value: WireValue { .flag(false) }
    static func read(_ value: WireValue) -> SeatingPlanData? { SeatingPlanData() }
}

private struct ChartData: Component {
    typealias Event = NoReport
    static let name = "Chart"
    static let spoken = Spoken.parts
    static let origin = Origin(bindings: 0xfedc_ba98_7654_3210, library: 0, command: "test")
    var value: WireValue { .flag(false) }
    static func read(_ value: WireValue) -> ChartData? { ChartData() }
}

@MainActor
private final class SeatingPlanDrawing: UIView, Drawing {
    typealias Shown = SeatingPlanData

    init(report: @escaping @MainActor (NoReport) -> Void) {
        super.init(frame: .zero)
    }

    required init?(coder: NSCoder) {
        fatalError("not used")
    }

    func show(_ data: SeatingPlanData) {}
    var partCount: Int { 0 }
    func part(at index: Int) -> Part { Part(label: "", frame: .zero) }
}

@MainActor
private final class ChartDrawing: UIView, Drawing {
    typealias Shown = ChartData

    init(report: @escaping @MainActor (NoReport) -> Void) {
        super.init(frame: .zero)
    }

    required init?(coder: NSCoder) {
        fatalError("not used")
    }

    func show(_ data: ChartData) {}
    var partCount: Int { 0 }
    func part(at index: Int) -> Part { Part(label: "", frame: .zero) }
}

private final class ChannelLog: Sendable {
    private struct State: Sendable {
        var writes: [Data] = []
        var closeCount = 0
        var reads: [Int] = []
    }

    private let state = Mutex(State())

    func wrote(_ data: Data) { state.withLock { $0.writes.append(data) } }
    func closed() { state.withLock { $0.closeCount += 1 } }
    func read(max: Int) { state.withLock { $0.reads.append(max) } }

    var writes: [Data] { state.withLock { $0.writes } }
    var closeCount: Int { state.withLock { $0.closeCount } }
    var reads: [Int] { state.withLock { $0.reads } }
}

private final class OnceFlag: Sendable {
    private let state = Mutex(false)

    func first() -> Bool {
        state.withLock { value in
            if value { return false }
            value = true
            return true
        }
    }
}

private final class TestChannel: DevChannel, Sendable {
    let log: ChannelLog
    private let readBody: @Sendable (Int) async throws -> Data?
    private let writeBody: @Sendable (Data) async throws -> Void
    private let closeBody: @Sendable () -> Void

    init(
        log: ChannelLog = ChannelLog(),
        read: @escaping @Sendable (Int) async throws -> Data? = { _ in nil },
        write: @escaping @Sendable (Data) async throws -> Void = { _ in },
        close: @escaping @Sendable () -> Void = {}
    ) {
        self.log = log
        self.readBody = read
        self.writeBody = write
        self.closeBody = close
    }

    func read(max: Int) async throws -> Data? {
        log.read(max: max)
        return try await readBody(max)
    }

    func write(_ data: Data) async throws {
        try await writeBody(data)
        log.wrote(data)
    }

    func close() {
        log.closed()
        closeBody()
    }
}

private final class Buffer: Sendable {
    private struct State: Sendable {
        var bytes: [UInt8]
        var at = 0
        var chunk: Int?
    }

    private let state: Mutex<State>

    init(_ data: Data, chunk: Int? = nil) {
        state = Mutex(State(bytes: Array(data), chunk: chunk))
    }

    func next(max: Int) -> Data? {
        state.withLock { state in
            guard state.at < state.bytes.count else { return nil }
            let limit = min(max, state.chunk ?? max)
            let end = min(state.bytes.count, state.at + limit)
            let chunk = Data(state.bytes[state.at..<end])
            state.at = end
            return chunk
        }
    }
}

private final class Gate: Sendable {
    private struct State: Sendable {
        var fired = false
        var waiters: [CheckedContinuation<Void, Never>] = []
    }

    private let state = Mutex(State())

    func wait() async {
        await withCheckedContinuation { (continuation: CheckedContinuation<Void, Never>) in
            let ready = state.withLock { state -> Bool in
                if state.fired { return true }
                state.waiters.append(continuation)
                return false
            }
            if ready { continuation.resume() }
        }
    }

    func fire() {
        let waiters = state.withLock { state -> [CheckedContinuation<Void, Never>] in
            guard !state.fired else { return [] }
            state.fired = true
            let pending = state.waiters
            state.waiters.removeAll()
            return pending
        }
        for waiter in waiters { waiter.resume() }
    }
}

private final class Signal: Sendable {
    private struct State: Sendable {
        var value: Bool?
        var waiter: CheckedContinuation<Bool, Never>?
    }

    private let state = Mutex(State())

    func fire(_ value: Bool) {
        let waiter = state.withLock { state -> CheckedContinuation<Bool, Never>? in
            guard state.value == nil else { return nil }
            state.value = value
            let pending = state.waiter
            state.waiter = nil
            return pending
        }
        waiter?.resume(returning: value)
    }

    func wait() async -> Bool {
        await withCheckedContinuation { continuation in
            let ready = state.withLock { state -> Bool? in
                if let value = state.value { return value }
                state.waiter = continuation
                return nil
            }
            if let ready { continuation.resume(returning: ready) }
        }
    }
}

/// Waits for `gate` to open, failing instead of hanging if the code under test never opens it.
private func waited(on gate: Gate, timeout: Duration = .seconds(2)) async -> Bool {
    let signal = Signal()
    let timer = Task {
        try? await Task.sleep(for: timeout)
        signal.fire(false)
    }
    let watcher = Task {
        await gate.wait()
        signal.fire(true)
    }
    let arrived = await signal.wait()
    timer.cancel()
    watcher.cancel()
    return arrived
}

private func startAccepted(_ connection: NWConnection) async throws {
    let states = AsyncStream<NWConnection.State> { continuation in
        connection.stateUpdateHandler = { state in
            continuation.yield(state)
            switch state {
            case .ready, .failed, .cancelled:
                continuation.finish()
            default:
                break
            }
        }
        connection.start(queue: DispatchQueue(label: "test.oxispan.dev.server"))
    }
    for await state in states {
        switch state {
        case .ready:
            return
        case .failed(let error):
            throw DevFailure("the server connection failed: \(error)")
        default:
            continue
        }
    }
    throw DevFailure("the server connection ended")
}

@MainActor
final class DevTests: XCTestCase {
    private func devVectors() throws -> [String: Data] {
        let source = URL(
            fileURLWithPath: #filePath,
            relativeTo: URL(fileURLWithPath: FileManager.default.currentDirectoryPath)
        ).standardizedFileURL
        let repo = (1...5).reduce(source) { url, _ in url.deletingLastPathComponent() }
        let path = repo.appendingPathComponent("tools/dev/vectors/dev.txt")
        let contents = try String(contentsOf: path, encoding: .utf8)
        var vectors: [String: Data] = [:]
        for line in contents.components(separatedBy: .newlines) {
            if line.isEmpty || line.hasPrefix("#") { continue }
            let parts = line.split(separator: " ", maxSplits: 1).map(String.init)
            XCTAssertEqual(parts.count, 2, "\(line)")
            vectors[parts[0]] = hex(parts[1])
        }
        return vectors
    }

    private func hex(_ text: String) -> Data {
        var bytes: [UInt8] = []
        bytes.reserveCapacity(text.count / 2)
        var index = text.startIndex
        while index < text.endIndex {
            let next = text.index(index, offsetBy: 2)
            bytes.append(UInt8(text[index..<next], radix: 16)!)
            index = next
        }
        return Data(bytes)
    }

    private func core(
        channel: TestChannel,
        answerWait: Duration = DevConfig.answerWait,
        show: @escaping @MainActor (Batch) -> Void,
        report: @escaping @MainActor (String) -> Void
    ) -> DevCore {
        DevCore(
            connect: { DevLine(channel: channel) },
            secret: Array(repeating: UInt8(0), count: 32),
            contracts: [],
            answerWait: answerWait,
            show: show,
            report: report
        )
    }

    private func openListener() async throws -> (listener: NWListener, connections: AsyncStream<NWConnection>, port: UInt16) {
        let tcp = NWProtocolTCP.Options()
        tcp.noDelay = true
        let listener = try NWListener(using: NWParameters(tls: nil, tcp: tcp), on: .any)
        let connections = AsyncStream<NWConnection> { continuation in
            listener.newConnectionHandler = { connection in
                continuation.yield(connection)
            }
        }
        let states = AsyncStream<NWListener.State> { continuation in
            listener.stateUpdateHandler = { continuation.yield($0) }
            listener.start(queue: DispatchQueue(label: "test.oxispan.dev.listener"))
        }
        var port: UInt16?
        for await state in states {
            if case .ready = state {
                port = listener.port?.rawValue
                break
            }
            if case .failed = state { break }
        }
        listener.stateUpdateHandler = nil
        return (listener, connections, try XCTUnwrap(port))
    }

    private func closedPort() throws -> UInt16 {
        let fd = socket(AF_INET, SOCK_STREAM, 0)
        guard fd >= 0 else { throw DevFailure("socket failed") }
        defer { close(fd) }
        var address = sockaddr_in()
        address.sin_family = sa_family_t(AF_INET)
        address.sin_addr = in_addr(s_addr: inet_addr("127.0.0.1"))
        address.sin_port = 0
        let bound = withUnsafePointer(to: &address) { pointer in
            pointer.withMemoryRebound(to: sockaddr.self, capacity: 1) {
                Darwin.bind(fd, $0, socklen_t(MemoryLayout<sockaddr_in>.size))
            }
        }
        guard bound == 0 else { throw DevFailure("bind failed") }
        var length = socklen_t(MemoryLayout<sockaddr_in>.size)
        let named = withUnsafeMutablePointer(to: &address) { pointer in
            pointer.withMemoryRebound(to: sockaddr.self, capacity: 1) {
                getsockname(fd, $0, &length)
            }
        }
        guard named == 0 else { throw DevFailure("getsockname failed") }
        return UInt16(bigEndian: address.sin_port)
    }

    func testDevVectorsAreTheSharedWire() throws {
        let vectors = try devVectors()
        let secret = (0..<32).map { UInt8($0) }
        let contracts = [
            DevContract(name: "SeatingPlan", fingerprint: 0x0123_4567_89ab_cdef),
            DevContract(name: "Chart", fingerprint: 0xfedc_ba98_7654_3210),
        ]
        XCTAssertEqual(
            DevWire.hello(secret: secret, version: wireVersion, contracts: contracts),
            vectors["hello"]
        )
        XCTAssertEqual(try DevWire.frame(Data("hello".utf8)), vectors["frame"])
        XCTAssertEqual(try DevWire.frame(Data([0])), vectors["accept"])
        XCTAssertEqual(
            try DevWire.frame(Data([1]) + Data("oxispan dev: refused".utf8)),
            vectors["refuse"]
        )
    }

    func testDevFramesSurviveOneByteAtATime() async throws {
        var wire = Data()
        wire.append(try DevWire.frame(Data([1, 2, 3])))
        wire.append(try DevWire.frame(Data("second".utf8)))
        let buffer = Buffer(wire, chunk: 1)
        let line = DevLine(channel: TestChannel(read: { max in buffer.next(max: max) }))
        let first = try await line.readFrame()
        let second = try await line.readFrame()
        let end = try await line.readFrame()
        XCTAssertEqual(first, Data([1, 2, 3]))
        XCTAssertEqual(second, Data("second".utf8))
        XCTAssertNil(end)
    }

    func testDevFramesCutInTheLengthAndPayloadAreBroken() async throws {
        let bytes = try DevWire.frame(Data("hello".utf8))
        for cut in 1..<bytes.count {
            let buffer = Buffer(bytes.prefix(cut))
            let line = DevLine(channel: TestChannel(read: { max in buffer.next(max: max) }))
            do {
                _ = try await line.readFrame()
                XCTFail("accepted a frame cut at \(cut)")
            } catch let failure as DevFailure {
                XCTAssertTrue(failure.sentence.contains("inside a frame"), failure.sentence)
                if cut < 4 {
                    XCTAssertTrue(failure.sentence.contains("frame length"), failure.sentence)
                } else {
                    XCTAssertTrue(failure.sentence.contains("frame of 5 bytes"), failure.sentence)
                }
            }
        }
    }

    func testADevFrameOverTheLimitIsRefusedBeforeItsPayload() async throws {
        let limit = DevConfig.frameLimit
        for length in [UInt32(0), UInt32(limit + 1), UInt32(0xffff_ffff)] {
            let header = Data([
                UInt8(length & 0xff),
                UInt8((length >> 8) & 0xff),
                UInt8((length >> 16) & 0xff),
                UInt8((length >> 24) & 0xff),
            ])
            let log = ChannelLog()
            let channel = TestChannel(log: log, read: { _ in header })
            let line = DevLine(channel: channel)
            do {
                _ = try await line.readFrame()
                XCTFail("accepted \(length)")
            } catch let failure as DevFailure {
                XCTAssertTrue(
                    failure.sentence.contains("\(length) bytes; the limit is \(limit) bytes"),
                    failure.sentence
                )
                XCTAssertEqual(log.reads, [4])
            }
        }
    }

    func testDevRefusalIsTheToolsSentence() async throws {
        let vectors = try devVectors()
        let buffer = Buffer(vectors["refuse"]!)
        let line = DevLine(channel: TestChannel(read: { max in buffer.next(max: max) }))
        do {
            try await line.readAnswer()
            XCTFail("accepted a refusal")
        } catch let failure as DevFailure {
            XCTAssertEqual(failure.sentence, "oxispan dev: refused")
        }
    }

    func testDevEmptyRefusalIsABadAnswer() async throws {
        let buffer = Buffer(try DevWire.frame(Data([1])))
        let line = DevLine(channel: TestChannel(read: { max in buffer.next(max: max) }))
        do {
            try await line.readAnswer()
            XCTFail("accepted an empty refusal")
        } catch let failure as DevFailure {
            XCTAssertEqual(failure.sentence, DevConfig.badAnswer)
        }
    }

    func testDevCleanEndGivesNilFrame() async throws {
        let vectors = try devVectors()
        var wire = vectors["accept"]!
        wire.append(vectors["frame"]!)
        let buffer = Buffer(wire)
        let line = DevLine(channel: TestChannel(read: { max in buffer.next(max: max) }))
        try await line.readAnswer()
        let frame = try await line.readFrame()
        let end = try await line.readFrame()
        XCTAssertEqual(frame, Data("hello".utf8))
        XCTAssertNil(end)
    }

    func testDevHelloCarriesEachDrawingsBindingsFingerprint() throws {
        let contracts = DevContract.all(for: [SeatingPlanDrawing.self, ChartDrawing.self])
        XCTAssertEqual(contracts, [
            DevContract(name: "SeatingPlan", fingerprint: 0x0123_4567_89ab_cdef),
            DevContract(name: "Chart", fingerprint: 0xfedc_ba98_7654_3210),
        ])
        let vectors = try devVectors()
        let secret = (0..<32).map { UInt8($0) }
        XCTAssertEqual(
            DevWire.hello(secret: secret, version: wireVersion, contracts: contracts),
            vectors["hello"]
        )
    }

    func testDevEndpointIsAbsentReachableOrUnreadable() {
        let text = "54321:000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f"
        XCTAssertEqual(
            DevEndpoint.parse(text),
            .reachable(port: 54321, secret: Array(0..<32).map { UInt8($0) })
        )
        XCTAssertEqual(DevEndpoint.parse(nil), .absent)
        for bad in [
            "",
            "0:000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f",
            "54321:000102",
            "54321:000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1g",
            "54321:000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f:",
        ] {
            XCTAssertEqual(DevEndpoint.parse(bad), .unreadable, bad)
        }
    }

    func testDevUnreadableExtraSaysSoAndDoesNotFallBack() async throws {
        var shown = 0
        var reported: [String] = []
        let arrived = Gate()
        let core = try XCTUnwrap(DevCore.open(
            drawings: [],
            environment: ["OXISPAN_DEV": "54321:000102"],
            report: { reported.append($0); arrived.fire() },
            show: { _ in shown += 1 }
        ))
        let opened = openCore(
            kept: Data([1, 2, 3]),
            drawings: [],
            environment: ["OXISPAN_DEV": "not an endpoint"],
            show: { _ in }
        )
        XCTAssertTrue(opened.sink is DevCore)
        XCTAssertNil(opened.saved)
        let told = await waited(on: arrived)
        XCTAssertTrue(told)
        XCTAssertTrue(reported[0].contains("environment variable OXISPAN_DEV"), "\(reported)")
        XCTAssertEqual(shown, 0)
        _ = core
    }

    func testDevSaveIsNil() {
        let core = DevCore(
            connect: { throw DevFailure("not used") },
            secret: [],
            contracts: [],
            show: { _ in },
            report: { _ in }
        )
        XCTAssertNil(core.save())
    }

    func testDevStopDuringConnectSendsNoHelloAndClosesTheSocket() async throws {
        let log = ChannelLog()
        let closed = Gate()
        let channel = TestChannel(log: log, close: { closed.fire() })
        let started = Gate()
        let release = Gate()
        var reported: [String] = []
        var core: DevCore? = DevCore(
            connect: {
                started.fire()
                await release.wait()
                return DevLine(channel: channel)
            },
            secret: Array(repeating: UInt8(0), count: 32),
            contracts: [],
            show: { _ in },
            report: { reported.append($0) }
        )
        await started.wait()
        core = nil
        XCTAssertNil(core)
        release.fire()
        let shut = await waited(on: closed)
        XCTAssertTrue(shut)
        XCTAssertTrue(log.writes.isEmpty)
        XCTAssertTrue(reported.isEmpty, "\(reported)")
    }

    func testDevNothingIsShownAfterStopWhileABatchIsInFlight() async throws {
        let accept = try DevWire.frame(Data([0]))
        let batch = try DevWire.frame(Data([1, 1, 0]))
        let first = Buffer(accept)
        let second = Buffer(batch)
        let announced = OnceFlag()
        let waiting = Gate()
        let release = Gate()
        let finished = Gate()
        let closes = Mutex(0)
        let log = ChannelLog()
        let channel = TestChannel(
            log: log,
            read: { max in
                if let chunk = first.next(max: max) { return chunk }
                if announced.first() {
                    waiting.fire()
                    await release.wait()
                }
                return second.next(max: max)
            },
            close: {
                let count = closes.withLock { value -> Int in
                    value += 1
                    return value
                }
                if count == 2 { finished.fire() }
            }
        )
        var shown = 0
        var reported: [String] = []
        var core: DevCore? = self.core(
            channel: channel,
            show: { _ in shown += 1 },
            report: { reported.append($0) }
        )
        let reached = await waited(on: waiting)
        XCTAssertTrue(reached)
        core = nil
        XCTAssertNil(core)
        release.fire()
        let done = await waited(on: finished)
        XCTAssertTrue(done)
        XCTAssertEqual(shown, 0)
        XCTAssertTrue(reported.isEmpty, "\(reported)")
    }

    func testDroppingDevCoreClosesItsChannel() async throws {
        let announced = Gate()
        let release = Gate()
        let log = ChannelLog()
        let channel = TestChannel(
            log: log,
            read: { _ in
                announced.fire()
                await release.wait()
                return nil
            }
        )
        var reported: [String] = []
        var core: DevCore? = self.core(
            channel: channel,
            show: { _ in },
            report: { reported.append($0) }
        )
        await announced.wait()
        core = nil
        XCTAssertNil(core)
        XCTAssertGreaterThanOrEqual(log.closeCount, 1)
        XCTAssertTrue(reported.isEmpty, "\(reported)")
        release.fire()
    }

    func testDevBatchAfterTheAnswerWaitStillArrives() async throws {
        let accept = try DevWire.frame(Data([0]))
        let batch = try DevWire.frame(Data([1, 1, 0]))
        let first = Buffer(accept)
        let second = Buffer(batch)
        let announced = OnceFlag()
        let waiting = Gate()
        let release = Gate()
        let shown = Gate()
        let log = ChannelLog()
        let channel = TestChannel(
            log: log,
            read: { max in
                if let chunk = first.next(max: max) { return chunk }
                if announced.first() {
                    waiting.fire()
                    await release.wait()
                }
                return second.next(max: max)
            }
        )
        var reported: [String] = []
        let core = self.core(
            channel: channel,
            show: { _ in shown.fire() },
            report: { reported.append($0) }
        )
        let accepted = await waited(on: waiting)
        XCTAssertTrue(accepted)
        release.fire()
        let displayed = await waited(on: shown)
        XCTAssertTrue(displayed)
        XCTAssertTrue(reported.isEmpty, "\(reported)")
        _ = core
    }

    func testDevCleanEndLogsTheSentenceAndClosesTheSocket() async throws {
        let accept = try DevWire.frame(Data([0]))
        let batch = try DevWire.frame(Data([1, 1, 0]))
        var wire = accept
        wire.append(batch)
        let buffer = Buffer(wire)
        let log = ChannelLog()
        let channel = TestChannel(log: log, read: { max in buffer.next(max: max) })
        let told = Gate()
        var shown = 0
        var reported: [String] = []
        let core = self.core(
            channel: channel,
            show: { _ in shown += 1 },
            report: { reported.append($0); told.fire() }
        )
        let arrived = await waited(on: told)
        XCTAssertTrue(arrived)
        XCTAssertEqual(shown, 1)
        XCTAssertTrue(reported[0].contains("tool stopped"), "\(reported)")
        XCTAssertGreaterThanOrEqual(log.closeCount, 1)
        _ = core
    }

    func testDevRefusalLogsTheSentenceAndClosesTheSocket() async throws {
        let vectors = try devVectors()
        let buffer = Buffer(vectors["refuse"]!)
        let log = ChannelLog()
        let channel = TestChannel(log: log, read: { max in buffer.next(max: max) })
        let told = Gate()
        var shown = 0
        var reported: [String] = []
        let core = self.core(
            channel: channel,
            show: { _ in shown += 1 },
            report: { reported.append($0); told.fire() }
        )
        let arrived = await waited(on: told)
        XCTAssertTrue(arrived)
        XCTAssertEqual(reported, ["oxispan dev: refused"])
        XCTAssertEqual(shown, 0)
        XCTAssertGreaterThanOrEqual(log.closeCount, 1)
        _ = core
    }

    func testDevSilentAnswerTimesOutAndClosesTheSocket() async throws {
        XCTAssertEqual(DevConfig.answerWait, .seconds(10))
        let log = ChannelLog()
        let channel = TestChannel(
            log: log,
            read: { _ in
                try await Task.sleep(for: .seconds(60))
                return nil
            }
        )
        let told = Gate()
        var reported: [String] = []
        let core = self.core(
            channel: channel,
            answerWait: .milliseconds(100),
            show: { _ in },
            report: { reported.append($0); told.fire() }
        )
        let arrived = await waited(on: told)
        XCTAssertTrue(arrived)
        XCTAssertTrue(reported[0].contains("did not answer"), "\(reported)")
        XCTAssertGreaterThanOrEqual(log.closeCount, 1)
        _ = core
    }

    func testDevEveryFailureClosesTheSocket() async throws {
        let vectors = try devVectors()

        // A frame length over the limit.
        do {
            var wire = vectors["accept"]!
            wire.append(Data([0xff, 0xff, 0xff, 0xff]))
            let buffer = Buffer(wire)
            let log = ChannelLog()
            let channel = TestChannel(log: log, read: { max in buffer.next(max: max) })
            let told = Gate()
            var reported: [String] = []
            let core = self.core(
                channel: channel,
                show: { _ in },
                report: { reported.append($0); told.fire() }
            )
            let arrived = await waited(on: told)
            XCTAssertTrue(arrived)
            XCTAssertTrue(reported[0].contains("limit is"), "\(reported)")
            XCTAssertGreaterThanOrEqual(log.closeCount, 1)
            _ = core
        }

        // A batch that cannot be read.
        do {
            var wire = vectors["accept"]!
            wire.append(try DevWire.frame(Data([9])))
            let buffer = Buffer(wire)
            let log = ChannelLog()
            let channel = TestChannel(log: log, read: { max in buffer.next(max: max) })
            let told = Gate()
            var reported: [String] = []
            let core = self.core(
                channel: channel,
                show: { _ in },
                report: { reported.append($0); told.fire() }
            )
            let arrived = await waited(on: told)
            XCTAssertTrue(arrived)
            XCTAssertTrue(reported[0].contains("batch that cannot be read"), "\(reported)")
            XCTAssertGreaterThanOrEqual(log.closeCount, 1)
            _ = core
        }

        // A write of an event fails.
        do {
            let accept = vectors["accept"]!
            let first = Buffer(accept)
            let waiting = Gate()
            let release = Gate()
            let announced = OnceFlag()
            let failed = Gate()
            let told = Gate()
            let log = ChannelLog()
            let writes = Mutex(0)
            let channel = TestChannel(
                log: log,
                read: { max in
                    if let chunk = first.next(max: max) { return chunk }
                    if announced.first() {
                        waiting.fire()
                        // As the socket does: only the failed write, which cancels the reading, ends it.
                        await withTaskCancellationHandler { await release.wait() } onCancel: { release.fire() }
                    }
                    return nil
                },
                write: { _ in
                    let count = writes.withLock { value -> Int in
                        value += 1
                        return value
                    }
                    if count > 1 {
                        failed.fire()
                        throw DevFailure("oxispan dev: send failed")
                    }
                }
            )
            var reported: [String] = []
            let core = self.core(
                channel: channel,
                show: { _ in },
                report: { reported.append($0); told.fire() }
            )
            let accepted = await waited(on: waiting)
            XCTAssertTrue(accepted)
            core.send(.activated(1))
            let tried = await waited(on: failed)
            XCTAssertTrue(tried)
            let arrived = await waited(on: told)
            XCTAssertTrue(arrived)
            XCTAssertTrue(reported[0].contains("send failed"), "\(reported)")
            XCTAssertGreaterThanOrEqual(log.closeCount, 1)
            _ = core
        }
    }

    func testDevSocketRefusesAClosedPort() async throws {
        let port = try closedPort()
        do {
            _ = try await DevSocket.connect(port: port, timeout: .seconds(1))
            XCTFail("connected to port \(port)")
        } catch let failure as DevFailure {
            XCTAssertTrue(
                failure.sentence.contains("cannot reach the tool on 127.0.0.1:\(port)"),
                failure.sentence
            )
        } catch {
            XCTFail("\(error)")
        }
    }

    func testDevCleanEndOnTheRealSocketIsNil() async throws {
        let (listener, connections, port) = try await openListener()
        defer { listener.cancel() }
        let secret = Array(repeating: UInt8(0), count: 32)
        let expectedHello = DevWire.hello(secret: secret, version: wireVersion, contracts: [])
        let server = Task.detached { () throws -> Void in
            var iterator = connections.makeAsyncIterator()
            guard let connection = await iterator.next() else {
                throw DevFailure("no connection")
            }
            defer { connection.cancel() }
            try await startAccepted(connection)
            let socket = DevSocket(connection: connection)
            let line = DevLine(channel: socket)
            var hello = Data()
            while hello.count < expectedHello.count {
                guard let chunk = try await socket.read(max: expectedHello.count - hello.count) else {
                    throw DevFailure("the hello ended early")
                }
                hello.append(chunk)
            }
            guard hello == expectedHello else { throw DevFailure("the hello differs") }
            try await line.writeFrame(Data([0]))
        }
        let socket = try await DevSocket.connect(port: port, timeout: .seconds(3))
        let line = DevLine(channel: socket)
        try await line.sendHello(secret: secret, version: wireVersion, contracts: [])
        try await line.readAnswer()
        let end = try await line.readFrame()
        XCTAssertNil(end)
        try await server.value
    }

    func testDevSocketCancellationIsNotAFailure() async throws {
        let (listener, connections, port) = try await openListener()
        defer { listener.cancel() }
        let done = Gate()
        let server = Task.detached { () -> Void in
            var iterator = connections.makeAsyncIterator()
            guard let connection = await iterator.next() else { return }
            defer { connection.cancel() }
            try? await startAccepted(connection)
            await done.wait()
        }
        let socket = try await DevSocket.connect(port: port, timeout: .seconds(3))
        defer { socket.close() }

        let reading = Task { try await socket.read(max: 1) }
        reading.cancel()
        do {
            _ = try await reading.value
            XCTFail("the cancelled read succeeded")
        } catch is CancellationError {
        } catch {
            XCTFail("the cancelled read threw \(error)")
        }

        let started = Gate()
        let writing = Task {
            await started.wait()
            try await socket.write(Data([1]))
        }
        writing.cancel()
        started.fire()
        do {
            try await writing.value
            XCTFail("the cancelled write succeeded")
        } catch is CancellationError {
        } catch {
            XCTFail("the cancelled write threw \(error)")
        }

        done.fire()
        await server.value
    }

    func testDevThousandEventsLeaveInOrderOverARealSocket() async throws {
        let (listener, connections, port) = try await openListener()
        defer { listener.cancel() }

        let secret = Array(0..<32).map { UInt8($0) }
        let expectedHello = DevWire.hello(secret: secret, version: wireVersion, contracts: [])
        let server = Task.detached { () throws -> [Data] in
            var iterator = connections.makeAsyncIterator()
            guard let connection = await iterator.next() else {
                throw DevFailure("no connection")
            }
            defer { connection.cancel() }
            try await startAccepted(connection)
            let channel = DevSocket(connection: connection)
            let line = DevLine(channel: channel)
            var hello = Data()
            while hello.count < expectedHello.count {
                guard let chunk = try await channel.read(max: expectedHello.count - hello.count) else {
                    throw DevFailure("the hello ended early")
                }
                hello.append(chunk)
            }
            guard hello == expectedHello else { throw DevFailure("the hello differs") }
            try await line.writeFrame(Data([0]))
            try await line.writeFrame(Data([1, 1, 0]))
            var frames: [Data] = []
            frames.reserveCapacity(1000)
            for _ in 0..<1000 {
                guard let frame = try await line.readFrame() else {
                    throw DevFailure("a frame ended early")
                }
                frames.append(frame)
            }
            return frames
        }

        let (shownStream, shownContinuation) = AsyncStream.makeStream(of: Void.self)
        var reported: [String] = []
        let core = DevCore(
            connect: {
                let socket = try await DevSocket.connect(port: port, timeout: .seconds(3))
                return DevLine(channel: socket)
            },
            secret: secret,
            contracts: [],
            show: { _ in shownContinuation.yield() },
            report: { reported.append($0) }
        )
        var shown = shownStream.makeAsyncIterator()
        _ = await shown.next()
        XCTAssertTrue(reported.isEmpty, "\(reported)")

        var expected: [Data] = []
        expected.reserveCapacity(1000)
        for index in 0..<1000 {
            let event = Event.textEdited(
                1,
                "event-\(index)-" + String(repeating: "x", count: 1024),
                revision: UInt64(index)
            )
            expected.append(Data(try event.bytes))
            core.send(event)
        }
        let frames = try await server.value
        XCTAssertEqual(frames.count, 1000)
        for index in 0..<1000 {
            XCTAssertEqual(frames[index], expected[index], "frame \(index)")
        }
        XCTAssertTrue(reported.isEmpty, "\(reported)")
        _ = core
    }
}
#endif
