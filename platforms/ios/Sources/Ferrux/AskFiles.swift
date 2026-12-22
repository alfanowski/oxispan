import Foundation
import os

/// The copies Ferrux makes for answers that carry files.
///
/// They live in one directory of Ferrux's own inside the temporary directory.
/// The app owns a file once it receives it; anything else is removed when the
/// answer cannot be delivered, and the directory starts empty on every launch.
public enum AskFiles {
    private static let logger = Logger(subsystem: "dev.ferrux", category: "ask")
    private nonisolated(unsafe) static var cleared = false

    public static var directory: URL {
        FileManager.default.temporaryDirectory.appendingPathComponent("ferrux", isDirectory: true)
    }

    /// Empties the directory once at launch, removing undelivered files and
    /// crash leftovers from the run before.
    @MainActor
    public static func reset() {
        guard !cleared else { return }
        cleared = true
        let manager = FileManager.default
        do {
            if manager.fileExists(atPath: directory.path) {
                try manager.removeItem(at: directory)
            }
            try manager.createDirectory(at: directory, withIntermediateDirectories: true)
        } catch {
            logger.error("Ferrux: could not clear \(directory.path, privacy: .public): \(error, privacy: .public)")
        }
    }

    /// Copies `source` into the directory, with its original name kept aside.
    public static func copy(_ source: URL, contentType: String, name: String? = nil) throws -> AskFile {
        let manager = FileManager.default
        try manager.createDirectory(at: directory, withIntermediateDirectories: true)
        let original = (name ?? source.lastPathComponent).trimmingCharacters(in: .whitespacesAndNewlines)
        let kept = original.isEmpty ? "file" : original
        let ext = source.pathExtension
        let stored = UUID().uuidString + (ext.isEmpty ? "" : "." + ext)
        let destination = directory.appendingPathComponent(stored)
        do {
            try manager.copyItem(at: source, to: destination)
        } catch {
            try? manager.removeItem(at: destination)
            throw error
        }
        return AskFile(path: destination.path, contentType: contentType, name: kept)
    }

    /// Writes `data` as a new copy in the directory.
    public static func write(_ data: Data, contentType: String, name: String) throws -> AskFile {
        let manager = FileManager.default
        try manager.createDirectory(at: directory, withIntermediateDirectories: true)
        let kept = name.trimmingCharacters(in: .whitespacesAndNewlines)
        let original = kept.isEmpty ? "file" : kept
        let ext = (original as NSString).pathExtension
        let stored = UUID().uuidString + (ext.isEmpty ? "" : "." + ext)
        let destination = directory.appendingPathComponent(stored)
        do {
            try data.write(to: destination, options: .atomic)
        } catch {
            try? manager.removeItem(at: destination)
            throw error
        }
        return AskFile(path: destination.path, contentType: contentType, name: original)
    }

    /// Removes one copy.
    public static func remove(_ file: AskFile) {
        let manager = FileManager.default
        do {
            if manager.fileExists(atPath: file.path) {
                try manager.removeItem(atPath: file.path)
            }
        } catch {
            logger.error("Ferrux: could not delete \(file.path, privacy: .public): \(error, privacy: .public)")
        }
    }

    /// Removes the copies an answer carries.
    public static func discard(_ answer: AskAnswer) {
        if case let .files(files) = answer {
            for file in files { remove(file) }
        }
    }
}
