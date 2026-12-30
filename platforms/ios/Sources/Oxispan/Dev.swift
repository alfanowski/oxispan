#if DEBUG
import Foundation
import Network
import os

/// A development connection's sentence, the same kind of value as an Android `IOException`.
struct DevFailure: Error, Equatable, Sendable {
    let sentence: String

    init(_ sentence: String) { self.sentence = sentence }

    static func sentence(for error: Error) -> String {
        if let failure = error as? DevFailure { return failure.sentence }
        return "oxispan dev: \(error)"
    }
}

enum DevConfig {
    static let secretBytes = 32
    static let frameLimit = 16 * 1024 * 1024
    static let connectTimeout: Duration = .seconds(3)

    /// How long the tool may take to answer the hello. Its main loop can first save the old core
    /// (1500 ms), stop it (500 ms), check each contract (1000 ms), write the answer (500 ms) and
    /// load the new library (under 300 ms measured): about 4.8 s for the examples' two contracts.
    /// 10 s leaves room and still lets a silent port end the reader.
    static let answerWait: Duration = .milliseconds(10_000)

    static let unreadableExtra =
        "oxispan dev: the environment variable OXISPAN_DEV cannot be read; run the tool again and start the app"
    static let closedBeforeAnswer =
        "oxispan dev: the tool closed the connection before accepting it; run the tool again and start the app"
    static let unanswered =
        "oxispan dev: the tool did not answer in time; run the tool again and start the app"
    static let toolStopped =
        "oxispan dev: the tool stopped; run the tool again and start the app"
    static let badAnswer = "oxispan dev: the tool's answer to the hello cannot be read"
    static let badRefusal = "oxispan dev: the tool's refusal is not UTF-8"
}

enum DevLog {
    private static let logger = Logger(subsystem: "dev.oxispan", category: "dev")

    @MainActor
    static func report(_ sentence: String) {
        logger.error("\(sentence, privacy: .public)")
    }
}

enum DevEndpoint: Equatable {
    case absent
    case reachable(port: UInt16, secret: [UInt8])
    case unreadable

    static let variable = "OXISPAN_DEV"

    /// Reads `<port>:<64 hex digits>`, as the tool put it in the app's environment.
    static func parse(_ text: String?) -> DevEndpoint {
        guard let text else { return .absent }
        let parts = text.split(separator: ":", omittingEmptySubsequences: false)
        guard parts.count == 2 else { return .unreadable }
        let portText = parts[0]
        guard !portText.isEmpty, portText.first != "0",
              portText.utf8.allSatisfy({ $0 >= 48 && $0 <= 57 }),
              let port = UInt16(portText), port > 0
        else { return .unreadable }
        let hex = Array(parts[1].utf8)
        guard hex.count == DevConfig.secretBytes * 2 else { return .unreadable }
        var secret = [UInt8]()
        secret.reserveCapacity(DevConfig.secretBytes)
        for index in 0..<DevConfig.secretBytes {
            guard let high = hexDigit(hex[index * 2]),
                  let low = hexDigit(hex[index * 2 + 1])
            else { return .unreadable }
            secret.append((high << 4) | low)
        }
        return .reachable(port: port, secret: secret)
    }

    private static func hexDigit(_ byte: UInt8) -> UInt8? {
        switch byte {
        case 48...57: byte - 48
        case 65...70: byte - 55
        case 97...102: byte - 87
        default: nil
        }
    }
}

struct DevContract: Equatable, Sendable {
    let name: String
    let fingerprint: UInt64

    @MainActor
    static func all(for drawings: [any Drawing.Type]) -> [DevContract] {
        drawings.map { contract($0) }
    }

    @MainActor
    private static func contract<T: Drawing>(_ type: T.Type) -> DevContract {
        DevContract(name: T.component, fingerprint: T.Shown.origin.bindings)
    }
}

enum DevWire {
    /// The hello as `tools/dev/src/hello.rs` reads it: secret, version, contracts.
    static func hello(secret: [UInt8], version: UInt8, contracts: [DevContract]) -> Data {
        precondition(secret.count == DevConfig.secretBytes, "the secret is 32 bytes")
        var out = Data()
        out.reserveCapacity(secret.count + 3 + contracts.reduce(0) { $0 + 2 + $1.name.utf8.count + 8 })
        out.append(contentsOf: secret)
        out.append(version)
        appendU16(&out, contracts.count)
        for contract in contracts {
            let name = Array(contract.name.utf8)
            appendU16(&out, name.count)
            out.append(contentsOf: name)
            appendU64(&out, contract.fingerprint)
        }
        return out
    }

    static func frame(_ payload: Data) throws -> Data {
        guard !payload.isEmpty, payload.count <= DevConfig.frameLimit else {
            throw DevFailure("a frame is 1 to \(DevConfig.frameLimit) bytes")
        }
        var out = Data(capacity: 4 + payload.count)
        appendU32(&out, UInt32(payload.count))
        out.append(payload)
        return out
    }

    static func readLength(_ header: Data) -> UInt32 {
        let bytes = [UInt8](header)
        return UInt32(bytes[0])
            | (UInt32(bytes[1]) << 8)
            | (UInt32(bytes[2]) << 16)
            | (UInt32(bytes[3]) << 24)
    }

    static func batch(from data: Data) throws -> Batch {
        try data.withUnsafeBytes { raw in
            try Batch(raw.bindMemory(to: UInt8.self))
        }
    }

    private static func appendU16(_ out: inout Data, _ value: Int) {
        precondition(value >= 0 && value <= Int(UInt16.max), "a u16")
        let value = UInt16(value)
        out.append(UInt8(value & 0xff))
        out.append(UInt8((value >> 8) & 0xff))
    }

    private static func appendU32(_ out: inout Data, _ value: UInt32) {
        out.append(UInt8(value & 0xff))
        out.append(UInt8((value >> 8) & 0xff))
        out.append(UInt8((value >> 16) & 0xff))
        out.append(UInt8((value >> 24) & 0xff))
    }

    private static func appendU64(_ out: inout Data, _ value: UInt64) {
        for shift in stride(from: 0, to: 64, by: 8) {
            out.append(UInt8((value >> UInt64(shift)) & 0xff))
        }
    }
}

/// Bytes in both directions, with no wire meaning. The Network.framework implementation is the
/// one used in the app; tests supply an in-memory one and a real server uses the same one.
protocol DevChannel: Sendable {
    /// Up to `max` bytes, or `nil` at a clean end.
    func read(max: Int) async throws -> Data?
    func write(_ data: Data) async throws
    func close()
}

/// One TCP connection to the tool. Network.framework is the shorter choice here: it gives
/// ordered sends and receives per connection without a thread per direction, and its
/// `NWConnection` is `Sendable`, so the reader and sender can share it without a lock.
final class DevSocket: DevChannel, Sendable {
    private let connection: NWConnection

    init(connection: NWConnection) {
        self.connection = connection
    }

    static func connect(port: UInt16, timeout: Duration) async throws -> DevSocket {
        guard let endpointPort = NWEndpoint.Port(rawValue: port) else {
            throw DevFailure(unreachable(port))
        }
        let tcp = NWProtocolTCP.Options()
        tcp.noDelay = true
        let parameters = NWParameters(tls: nil, tcp: tcp)
        let connection = NWConnection(
            host: "127.0.0.1",
            port: endpointPort,
            using: parameters
        )
        do {
            try await ready(connection, port: port, timeout: timeout)
            try Task.checkCancellation()
            return DevSocket(connection: connection)
        } catch {
            connection.cancel()
            throw error
        }
    }

    private static func unreachable(_ port: UInt16, _ reason: String? = nil) -> String {
        let why = reason.map { ": \($0)" } ?? ""
        return "oxispan dev: cannot reach the tool on 127.0.0.1:\(port)\(why); run the tool again and start the app"
    }

    private static func ready(_ connection: NWConnection, port: UInt16, timeout: Duration) async throws {
        let states = AsyncStream<NWConnection.State> { continuation in
            connection.stateUpdateHandler = { state in
                continuation.yield(state)
                switch state {
                case .ready, .waiting, .failed, .cancelled:
                    continuation.finish()
                default:
                    break
                }
            }
            connection.start(queue: DispatchQueue(label: "dev.oxispan.dev.socket"))
        }
        try await withTaskCancellationHandler {
            try await withThrowingTaskGroup(of: Void.self) { group in
                group.addTask {
                    for await state in states {
                        switch state {
                        case .ready:
                            return
                        case .waiting(let error), .failed(let error):
                            throw DevFailure(unreachable(port, "\(error)"))
                        case .cancelled:
                            throw CancellationError()
                        default:
                            continue
                        }
                    }
                    try Task.checkCancellation()
                    throw DevFailure(unreachable(port))
                }
                group.addTask {
                    try await Task.sleep(for: timeout)
                    throw DevFailure(unreachable(port, "the connect wait ended"))
                }
                do {
                    try await group.next()
                    group.cancelAll()
                } catch {
                    group.cancelAll()
                    connection.cancel()
                    throw error
                }
            }
        } onCancel: {
            connection.cancel()
        }
    }

    /// Runs one operation and never lets a cancelled task report it as a failure or a result.
    private func cancelled<T>(_ operation: () async throws -> T) async throws -> T {
        try Task.checkCancellation()
        do {
            let value = try await operation()
            if Task.isCancelled { throw CancellationError() }
            return value
        } catch {
            if Task.isCancelled || error is CancellationError { throw CancellationError() }
            throw error
        }
    }

    func read(max: Int) async throws -> Data? {
        while true {
            let outcome = try await cancelled {
                try await withTaskCancellationHandler {
                    try await withCheckedThrowingContinuation { (continuation: CheckedContinuation<ReadOutcome, Error>) in
                        connection.receive(
                            minimumIncompleteLength: 1,
                            maximumLength: max
                        ) { content, _, isComplete, error in
                            if let error {
                                continuation.resume(throwing: DevFailure("oxispan dev: the connection failed: \(String(describing: error))"))
                            } else if let content, !content.isEmpty {
                                continuation.resume(returning: .bytes(content))
                            } else if isComplete {
                                continuation.resume(returning: .end)
                            } else {
                                continuation.resume(returning: .again)
                            }
                        }
                    }
                } onCancel: {
                    connection.cancel()
                }
            }
            switch outcome {
            case .bytes(let data): return data
            case .end: return nil
            case .again: continue
            }
        }
    }

    func write(_ data: Data) async throws {
        try await cancelled {
            try await withTaskCancellationHandler {
                try await withCheckedThrowingContinuation { (continuation: CheckedContinuation<Void, Error>) in
                    connection.send(content: data, completion: .contentProcessed { error in
                        if let error {
                            continuation.resume(throwing: DevFailure("oxispan dev: the connection failed while sending: \(String(describing: error))"))
                        } else {
                            continuation.resume()
                        }
                    })
                }
            } onCancel: {
                connection.cancel()
            }
        }
    }

    func close() {
        connection.cancel()
    }

    private enum ReadOutcome: Sendable {
        case bytes(Data)
        case end
        case again
    }
}

/// The wire over a channel: the hello, the answer and frames.
struct DevLine: Sendable {
    let channel: any DevChannel

    func sendHello(secret: [UInt8], version: UInt8, contracts: [DevContract]) async throws {
        try await channel.write(DevWire.hello(secret: secret, version: version, contracts: contracts))
    }

    /// Accepts the tool's answer, or throws the refusal or reason.
    func readAnswer() async throws {
        guard let bytes = try await readFrame() else {
            throw DevFailure(DevConfig.closedBeforeAnswer)
        }
        let tag = bytes[bytes.startIndex]
        switch tag {
        case 0:
            if bytes.count == 1 { return }
        case 1:
            let sentenceData = Data(bytes.dropFirst())
            guard let sentence = String(data: sentenceData, encoding: .utf8) else { throw DevFailure(DevConfig.badRefusal) }
            guard !sentence.isEmpty else { throw DevFailure(DevConfig.badAnswer) }
            throw DevFailure(sentence)
        default:
            break
        }
        throw DevFailure(DevConfig.badAnswer)
    }

    /// One length-prefixed frame, or `nil` at a clean end. The length is checked before the
    /// payload is allocated.
    func readFrame() async throws -> Data? {
        guard let header = try await readExactly(
            4,
            missing: "the connection ended inside a frame length",
            cleanEnd: true
        ) else { return nil }
        let length = DevWire.readLength(header)
        guard length > 0, length <= UInt32(DevConfig.frameLimit) else {
            throw DevFailure(
                "oxispan dev: the tool sent a frame of \(length) bytes; the limit is \(DevConfig.frameLimit) bytes"
            )
        }
        return try await readExactly(
            Int(length),
            missing: "the connection ended inside a frame of \(length) bytes",
            cleanEnd: false
        )
    }

    func writeFrame(_ payload: Data) async throws {
        try await channel.write(DevWire.frame(payload))
    }

    func close() {
        channel.close()
    }

    private func readExactly(_ count: Int, missing: String, cleanEnd: Bool) async throws -> Data? {
        var out = Data()
        out.reserveCapacity(count)
        while out.count < count {
            guard let chunk = try await channel.read(max: count - out.count), !chunk.isEmpty else {
                if out.isEmpty && cleanEnd { return nil }
                throw DevFailure("oxispan dev: \(missing)")
            }
            out.append(chunk)
        }
        return out
    }
}

/// The development `CoreSink` on iOS: one structured task reads and writes, events wait in an
/// `AsyncStream`, and the task holds its owner weakly so dropping the sink closes the socket.
@MainActor
final class DevCore: CoreSink {
    private let show: @MainActor (Batch) -> Void
    private let notify: @MainActor (String) -> Void
    private var line: DevLine?
    private var outbox: AsyncStream<Data>.Continuation?
    private var runner: Task<Void, Never>?

    init(
        connect: @escaping @Sendable () async throws -> DevLine,
        secret: [UInt8],
        contracts: [DevContract],
        answerWait: Duration = DevConfig.answerWait,
        show: @escaping @MainActor (Batch) -> Void,
        report: @escaping @MainActor (String) -> Void = DevLog.report
    ) {
        self.show = show
        notify = report
        let owner: @MainActor @Sendable () -> DevCore? = { [weak self] in self }
        runner = Task.detached {
            await DevCore.run(owner: owner, connect: connect, secret: secret, contracts: contracts, answerWait: answerWait)
        }
    }

    isolated deinit {
        runner?.cancel()
        line?.close()
        outbox?.finish()
    }

    /// Picks the development sink when `OXISPAN_DEV` is present, or `nil` for the app's own core.
    static func open(
        drawings: [any Drawing.Type],
        environment: [String: String],
        report: @escaping @MainActor (String) -> Void = DevLog.report,
        show: @escaping @MainActor (Batch) -> Void
    ) -> DevCore? {
        switch DevEndpoint.parse(environment[DevEndpoint.variable]) {
        case .absent:
            return nil
        case .unreadable:
            let failure = DevFailure(DevConfig.unreadableExtra)
            return DevCore(
                connect: { throw failure },
                secret: [],
                contracts: [],
                show: show,
                report: report
            )
        case .reachable(let port, let secret):
            let contracts = DevContract.all(for: drawings)
            let connect: @Sendable () async throws -> DevLine = {
                let socket = try await DevSocket.connect(port: port, timeout: DevConfig.connectTimeout)
                return DevLine(channel: socket)
            }
            return DevCore(
                connect: connect,
                secret: secret,
                contracts: contracts,
                show: show,
                report: report
            )
        }
    }

    func send(_ event: Event) {
        guard let outbox else { return }
        do {
            outbox.yield(Data(try event.bytes))
        } catch {
            fatalError("Oxispan: the app sent an event that cannot be written: \(error)")
        }
    }

    /// In development the state lives in the tool, so there are no bytes to keep here.
    func save() -> Data? { nil }

    private func attach(_ line: DevLine) -> Bool { self.line = line; return true }
    private func accept(_ outbox: AsyncStream<Data>.Continuation) -> Bool { self.outbox = outbox; return true }
    private func done() { line = nil; outbox = nil }

    private func display(_ batch: Batch) {
        if outbox != nil { show(batch) }
    }

    private nonisolated static func run(
        owner: @escaping @MainActor @Sendable () -> DevCore?,
        connect: @escaping @Sendable () async throws -> DevLine,
        secret: [UInt8],
        contracts: [DevContract],
        answerWait: Duration
    ) async {
        var failure: String?
        do {
            let connected = try await connect()
            defer { connected.close() }
            try Task.checkCancellation()
            guard await owner()?.attach(connected) == true else { return }
            try await connected.sendHello(secret: secret, version: wireVersion, contracts: contracts)
            try Task.checkCancellation()
            try await readAnswer(from: connected, within: answerWait)
            try Task.checkCancellation()
            let (events, outbox) = AsyncStream.makeStream(of: Data.self)
            defer { outbox.finish() }
            guard await owner()?.accept(outbox) == true else { return }
            try await exchange(connected, events: events, owner: owner)
        } catch is CancellationError {
        } catch {
            if !Task.isCancelled {
                failure = DevFailure.sentence(for: error)
            }
        }
        await owner()?.done()
        if let failure {
            await owner()?.notify(failure)
        }
    }

    private nonisolated static func exchange(
        _ connected: DevLine,
        events: AsyncStream<Data>,
        owner: @escaping @MainActor @Sendable () -> DevCore?
    ) async throws {
        try await withThrowingTaskGroup(of: Void.self) { group in
            group.addTask {
                for await payload in events {
                    try await connected.writeFrame(payload)
                }
            }
            group.addTask {
                while let bytes = try await connected.readFrame() {
                    let batch: Batch
                    do {
                        batch = try DevWire.batch(from: bytes)
                    } catch {
                        throw DevFailure("oxispan dev: the tool sent a batch that cannot be read: \(error)")
                    }
                    try Task.checkCancellation()
                    await owner()?.display(batch)
                }
                throw DevFailure(DevConfig.toolStopped)
            }
            do {
                try await group.next()
                group.cancelAll()
            } catch {
                group.cancelAll()
                await owner()?.done()
                throw error
            }
        }
    }

    private nonisolated static func readAnswer(from line: DevLine, within wait: Duration) async throws {
        try await withThrowingTaskGroup(of: Void.self) { group in
            group.addTask {
                try await line.readAnswer()
            }
            group.addTask {
                try await Task.sleep(for: wait)
                throw DevFailure(DevConfig.unanswered)
            }
            do {
                try await group.next()
                group.cancelAll()
            } catch {
                group.cancelAll()
                line.close()
                throw error
            }
        }
    }
}
#endif
