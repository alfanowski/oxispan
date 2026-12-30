#if DEBUG
import Network
import Synchronization
import UIKit
import XCTest
@testable import Ferrux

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

private actor Gate {
    private var isOpen = false
    private var waiters: [CheckedContinuation<Void, Never>] = []

    func wait() async {
        if isOpen { return }
        await withCheckedContinuation { continuation in
            waiters.append(continuation)
        }
    }

    func fire() {
        guard !isOpen else { return }
        isOpen = true
        let pending = waiters
        waiters.removeAll()
        for waiter in pending { waiter.resume() }
    }
}

private func startAccepted(_ connection: NWConnection) async throws {
    let states = AsyncStream<NWConnection.State> { continuation in
        connection.stateUpdateHandler = { state in continuation.yield(state) }
        connection.start(queue: DispatchQueue(label: "test.ferrux.dev.server"))
    }
    for await state in states {
        switch state {
        case .ready:
            connection.stateUpdateHandler = nil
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

    private func waitUntil(
        _ condition: @MainActor () -> Bool,
        timeout: Duration = .seconds(2)
    ) async throws {
        let deadline = ContinuousClock.now + timeout
        while !condition() {
            if ContinuousClock.now >= deadline {
                XCTFail("timed out")
                return
            }
            try await Task.sleep(for: .milliseconds(5))
        }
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
            try DevWire.frame(Data([1]) + Data("ferrux dev: refused".utf8)),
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
            XCTAssertEqual(failure.sentence, "ferrux dev: refused")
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
        let core = try XCTUnwrap(DevCore.open(
            drawings: [],
            environment: ["FERRUX_DEV": "54321:000102"],
            report: { reported.append($0) },
            show: { _ in shown += 1 }
        ))
        let opened = openCore(
            kept: Data([1, 2, 3]),
            drawings: [],
            environment: ["FERRUX_DEV": "not an endpoint"],
            show: { _ in }
        )
        XCTAssertTrue(opened.sink is DevCore)
        XCTAssertNil(opened.saved)
        try await waitUntil { !reported.isEmpty }
        XCTAssertTrue(reported[0].contains("cannot be read"), "\(reported)")
        XCTAssertEqual(shown, 0)
        core.stop()
        opened.sink.stop()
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
        core.stop()
    }

    func testDevStopDuringConnectSendsNoHelloAndClosesTheSocket() async throws {
        let log = ChannelLog()
        let channel = TestChannel(log: log)
        let started = Gate()
        let release = Gate()
        var reported: [String] = []
        let core = DevCore(
            connect: {
                try await withTaskCancellationHandler {
                    await started.fire()
                    await release.wait()
                    if Task.isCancelled { throw CancellationError() }
                    return DevLine(channel: channel)
                } onCancel: {
                    channel.close()
                }
            },
            secret: Array(repeating: UInt8(0), count: 32),
            contracts: [],
            show: { _ in },
            report: { reported.append($0) }
        )
        await started.wait()
        core.stop()
        await release.fire()
        try await Task.sleep(for: .milliseconds(30))
        XCTAssertTrue(log.writes.isEmpty)
        XCTAssertGreaterThanOrEqual(log.closeCount, 1)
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
        let log = ChannelLog()
        let channel = TestChannel(
            log: log,
            read: { max in
                if let chunk = first.next(max: max) { return chunk }
                if announced.first() { await waiting.fire() }
                await release.wait()
                return second.next(max: max)
            }
        )
        var shown = 0
        var reported: [String] = []
        let core = self.core(
            channel: channel,
            show: { _ in shown += 1 },
            report: { reported.append($0) }
        )
        await waiting.wait()
        core.stop()
        await release.fire()
        try await Task.sleep(for: .milliseconds(30))
        XCTAssertEqual(shown, 0)
        XCTAssertTrue(reported.isEmpty, "\(reported)")
        XCTAssertGreaterThanOrEqual(log.closeCount, 1)
    }

    func testDevCleanEndLogsTheSentenceAndClosesTheSocket() async throws {
        let accept = try DevWire.frame(Data([0]))
        let batch = try DevWire.frame(Data([1, 1, 0]))
        var wire = accept
        wire.append(batch)
        let buffer = Buffer(wire)
        let log = ChannelLog()
        let channel = TestChannel(log: log, read: { max in buffer.next(max: max) })
        var shown = 0
        var reported: [String] = []
        let core = self.core(
            channel: channel,
            show: { _ in shown += 1 },
            report: { reported.append($0) }
        )
        try await waitUntil { !reported.isEmpty }
        XCTAssertEqual(shown, 1)
        XCTAssertTrue(reported[0].contains("tool stopped"), "\(reported)")
        XCTAssertGreaterThanOrEqual(log.closeCount, 1)
        core.stop()
    }

    func testDevRefusalLogsTheSentenceAndClosesTheSocket() async throws {
        let vectors = try devVectors()
        let buffer = Buffer(vectors["refuse"]!)
        let log = ChannelLog()
        let channel = TestChannel(log: log, read: { max in buffer.next(max: max) })
        var shown = 0
        var reported: [String] = []
        let core = self.core(
            channel: channel,
            show: { _ in shown += 1 },
            report: { reported.append($0) }
        )
        try await waitUntil { !reported.isEmpty }
        XCTAssertEqual(reported, ["ferrux dev: refused"])
        XCTAssertEqual(shown, 0)
        XCTAssertGreaterThanOrEqual(log.closeCount, 1)
        core.stop()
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
        var reported: [String] = []
        let start = ContinuousClock.now
        let core = self.core(
            channel: channel,
            answerWait: .milliseconds(100),
            show: { _ in },
            report: { reported.append($0) }
        )
        try await waitUntil { !reported.isEmpty }
        let elapsed = start.duration(to: .now)
        XCTAssertLessThan(elapsed, .seconds(2))
        XCTAssertTrue(reported[0].contains("did not answer"), "\(reported)")
        XCTAssertGreaterThanOrEqual(log.closeCount, 1)
        core.stop()
    }

    func testDevEveryFailureClosesTheSocket() async throws {
        let vectors = try devVectors()

        // Refusal.
        do {
            let buffer = Buffer(vectors["refuse"]!)
            let log = ChannelLog()
            let channel = TestChannel(log: log, read: { max in buffer.next(max: max) })
            var reported: [String] = []
            let core = self.core(channel: channel, show: { _ in }, report: { reported.append($0) })
            try await waitUntil { !reported.isEmpty }
            XCTAssertGreaterThanOrEqual(log.closeCount, 1)
            core.stop()
        }

        // The end of the stream after the answer.
        do {
            let buffer = Buffer(vectors["accept"]!)
            let log = ChannelLog()
            let channel = TestChannel(log: log, read: { max in buffer.next(max: max) })
            var reported: [String] = []
            let core = self.core(channel: channel, show: { _ in }, report: { reported.append($0) })
            try await waitUntil { !reported.isEmpty }
            XCTAssertGreaterThanOrEqual(log.closeCount, 1)
            core.stop()
        }

        // A frame length over the limit.
        do {
            var wire = vectors["accept"]!
            wire.append(Data([0xff, 0xff, 0xff, 0xff]))
            let buffer = Buffer(wire)
            let log = ChannelLog()
            let channel = TestChannel(log: log, read: { max in buffer.next(max: max) })
            var reported: [String] = []
            let core = self.core(channel: channel, show: { _ in }, report: { reported.append($0) })
            try await waitUntil { !reported.isEmpty }
            XCTAssertTrue(reported[0].contains("over the limit") || reported[0].contains("limit is"), "\(reported)")
            XCTAssertGreaterThanOrEqual(log.closeCount, 1)
            core.stop()
        }

        // A batch that cannot be read.
        do {
            var wire = vectors["accept"]!
            wire.append(try DevWire.frame(Data([9])))
            let buffer = Buffer(wire)
            let log = ChannelLog()
            let channel = TestChannel(log: log, read: { max in buffer.next(max: max) })
            var reported: [String] = []
            let core = self.core(channel: channel, show: { _ in }, report: { reported.append($0) })
            try await waitUntil { !reported.isEmpty }
            XCTAssertTrue(reported[0].contains("batch that cannot be read"), "\(reported)")
            XCTAssertGreaterThanOrEqual(log.closeCount, 1)
            core.stop()
        }

        // A write of an event fails.
        do {
            let accept = vectors["accept"]!
            let first = Buffer(accept)
            let waiting = Gate()
            let release = Gate()
            let announced = OnceFlag()
            let log = ChannelLog()
            let writes = Mutex(0)
            let channel = TestChannel(
                log: log,
                read: { max in
                    if let chunk = first.next(max: max) { return chunk }
                    if announced.first() { await waiting.fire() }
                    await release.wait()
                    return nil
                },
                write: { _ in
                    let count = writes.withLock { value -> Int in
                        value += 1
                        return value
                    }
                    if count > 1 { throw DevFailure("ferrux dev: send failed") }
                }
            )
            var reported: [String] = []
            let core = self.core(channel: channel, show: { _ in }, report: { reported.append($0) })
            await waiting.wait()
            core.send(.activated(1))
            try await waitUntil { !reported.isEmpty }
            XCTAssertTrue(reported[0].contains("send failed"), "\(reported)")
            XCTAssertGreaterThanOrEqual(log.closeCount, 1)
            core.stop()
            await release.fire()
        }
    }

        func testDevThousandEventsLeaveInOrderOverARealSocket() async throws {
        let tcp = NWProtocolTCP.Options()
        tcp.noDelay = true
        let listener = try NWListener(using: NWParameters(tls: nil, tcp: tcp), on: .any)
        let connections = AsyncStream<NWConnection> { continuation in
            listener.newConnectionHandler = { connection in
                continuation.yield(connection)
            }
        }
        let states = AsyncStream<NWListener.State> { continuation in
            listener.stateUpdateHandler = { state in continuation.yield(state) }
            listener.start(queue: DispatchQueue(label: "test.ferrux.dev.listener"))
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
        let chosenPort = try XCTUnwrap(port)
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
                let socket = try await DevSocket.connect(port: chosenPort, timeout: .seconds(3))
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
        core.stop()
    }
}
#endif
