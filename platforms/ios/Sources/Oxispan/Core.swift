import COxispan
import Foundation

/// Where the renderer sends what the user did, and asks for the kept bytes.
@MainActor
protocol CoreSink: AnyObject {
    func send(_ event: Event)
    /// The bytes of the kept values, or `nil` when the core is gone or late.
    func save() -> Data?
}

/// Opens the one sink the renderer talks to: the development connection when a debug app was
/// started with its environment, otherwise the app's own core. `saved` is the scene's kept
/// baseline; development keeps none, so a nil save leaves the scene's previous activity alone.
/// Only a debug build reads the process environment.
@MainActor
func openCore(
    kept: Data?,
    drawings: [any Drawing.Type],
    environment: [String: String]? = nil,
    show: @escaping @MainActor (Batch) -> Void
) -> (sink: any CoreSink, saved: Data?) {
    #if DEBUG
    if let dev = DevCore.open(
        drawings: drawings,
        environment: environment ?? ProcessInfo.processInfo.environment,
        show: show
    ) {
        return (dev, nil)
    }
    #endif
    return (Core(kept: kept, show: show), kept)
}

/// The app's Rust side, on its own thread.
@MainActor
final class Core: CoreSink {
    private let runtime: OpaquePointer
    private let receiver: Receiver

    /// Starts the app. `kept` is copied before this returns; `nil` or empty starts fresh.
    /// `show` receives each batch, on the main thread.
    init(kept: Data?, show: @escaping @MainActor (Batch) -> Void) {
        receiver = Receiver(show: show)
        // Balanced by the last call, the one with no bytes.
        let context = Unmanaged.passRetained(receiver).toOpaque()
        if let kept, !kept.isEmpty {
            runtime = kept.withUnsafeBytes { bytes in
                oxispan_start(
                    context,
                    receiveBatch,
                    bytes.bindMemory(to: UInt8.self).baseAddress,
                    bytes.count
                )
            }
        } else {
            runtime = oxispan_start(context, receiveBatch, nil, 0)
        }
    }

    isolated deinit {
        oxispan_stop(runtime)
    }

    func send(_ event: Event) {
        do {
            let bytes = try event.bytes
            oxispan_dispatch(runtime, bytes, bytes.count)
        } catch {
            fatalError("Oxispan: the app sent an event that cannot be written: \(error)")
        }
    }

    func save() -> Data? {
        var saved: Data?
        withUnsafeMutablePointer(to: &saved) { slot in
            oxispan_save(runtime, UnsafeMutableRawPointer(slot)) { context, bytes, length in
                guard let context else { return }
                context.assumingMemoryBound(to: Data?.self).pointee = Data(bytes: bytes, count: length)
            }
        }
        return saved
    }
}

// Rust calls this on the core thread; a free function keeps it out of the main actor.
private func receiveBatch(
    _ context: UnsafeMutableRawPointer,
    _ bytes: UnsafePointer<UInt8>?,
    _ length: Int
) {
    let receiver = Unmanaged<Receiver>.fromOpaque(context)
    if let bytes {
        receiver.takeUnretainedValue().receive(UnsafeBufferPointer(start: bytes, count: length))
    } else {
        receiver.release()
    }
}

/// Reads batches on the core thread, so that the main one only applies them.
private final class Receiver: Sendable {
    private let show: @MainActor (Batch) -> Void

    init(show: @escaping @MainActor (Batch) -> Void) { self.show = show }

    func receive(_ bytes: UnsafeBufferPointer<UInt8>) {
        do {
            let batch = try Batch(bytes)
            DispatchQueue.main.async { [show] in show(batch) }
        } catch {
            fatalError("Oxispan: the core sent a batch that cannot be read: \(error)")
        }
    }
}
