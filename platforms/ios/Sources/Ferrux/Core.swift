import CFerrux
import Foundation

/// Where the renderer sends what the user did.
@MainActor
protocol CoreSink: AnyObject {
    func send(_ event: Event)
}

/// The app's Rust side, on its own thread.
@MainActor
final class Core: CoreSink {
    private let runtime: OpaquePointer
    private let receiver: Receiver

    /// Starts the app. `show` receives each batch, on the main thread.
    init(show: @escaping @MainActor (Batch) -> Void) {
        receiver = Receiver(show: show)
        // Balanced by the last call, the one with no bytes.
        let context = Unmanaged.passRetained(receiver).toOpaque()
        // Rust calls this on the core thread: without `@Sendable` it would belong to the main actor,
        // and Swift would stop the app at the first batch.
        runtime = ferrux_start(context) { @Sendable context, bytes, length in
            let receiver = Unmanaged<Receiver>.fromOpaque(context)
            if let bytes {
                receiver.takeUnretainedValue().receive(UnsafeBufferPointer(start: bytes, count: length))
            } else {
                receiver.release()
            }
        }
    }

    isolated deinit {
        ferrux_stop(runtime)
    }

    func send(_ event: Event) {
        do {
            let bytes = try event.bytes
            ferrux_dispatch(runtime, bytes, bytes.count)
        } catch {
            fatalError("Ferrux: the app sent an event that cannot be written: \(error)")
        }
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
            fatalError("Ferrux: the core sent a batch that cannot be read: \(error)")
        }
    }
}
