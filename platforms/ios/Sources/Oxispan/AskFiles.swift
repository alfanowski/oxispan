import Foundation
import os

/// The copies Oxispan makes for answers that carry files.
///
/// They live in one directory of Oxispan's own inside the temporary directory.
/// The app owns a file once it receives it; anything else is removed when the
/// answer cannot be delivered, and the directory starts empty on every launch.
package enum AskFiles {
    private static let logger = Logger(subsystem: "dev.oxispan", category: "ask")

    @MainActor private static let ready: Void = {
        let manager = FileManager.default
        do {
            if manager.fileExists(atPath: directory.path) {
                try manager.removeItem(at: directory)
            }
            try manager.createDirectory(at: directory, withIntermediateDirectories: true)
        } catch {
            logger.error("Oxispan: could not clear \(directory.path, privacy: .public): \(error, privacy: .public)")
        }
    }()

    package static var directory: URL {
        FileManager.default.temporaryDirectory.appendingPathComponent("oxispan", isDirectory: true)
    }

    /// Empties the directory once at launch, removing undelivered files and
    /// crash leftovers from the run before.
    @MainActor
    package static func reset() { _ = ready }

    /// Copies `source` into the directory, with its original name kept aside.
    package static func copy(_ source: URL, contentType: String, name: String? = nil) throws -> AskFile {
        try adopt(source, contentType: contentType, name: name, moving: false)
    }

    /// Takes a copy the system already made for us into the directory.
    package static func move(_ source: URL, contentType: String, name: String? = nil) throws -> AskFile {
        try adopt(source, contentType: contentType, name: name, moving: true)
    }

    private static func adopt(_ source: URL, contentType: String, name: String?, moving: Bool) throws -> AskFile {
        try place(
            contentType: contentType,
            name: name ?? source.lastPathComponent,
            withExtension: source.pathExtension
        ) { destination in
            if moving {
                try FileManager.default.moveItem(at: source, to: destination)
            } else {
                try FileManager.default.copyItem(at: source, to: destination)
            }
        }
    }

    /// Writes `data` as a new copy in the directory.
    package static func write(_ data: Data, contentType: String, name: String) throws -> AskFile {
        let trimmed = name.trimmingCharacters(in: .whitespacesAndNewlines)
        return try place(
            contentType: contentType,
            name: name,
            withExtension: (trimmed as NSString).pathExtension
        ) { destination in
            try data.write(to: destination, options: .atomic)
        }
    }

    /// Stores one copy under a unique name, keeping `name` as its original name.
    private static func place(
        contentType: String,
        name: String,
        withExtension pathExtension: String,
        by put: (URL) throws -> Void
    ) throws -> AskFile {
        let manager = FileManager.default
        try manager.createDirectory(at: directory, withIntermediateDirectories: true)
        let trimmed = name.trimmingCharacters(in: .whitespacesAndNewlines)
        let original = trimmed.isEmpty ? "file" : trimmed
        let stored = UUID().uuidString + (pathExtension.isEmpty ? "" : "." + pathExtension)
        let destination = directory.appendingPathComponent(stored)
        do {
            try put(destination)
        } catch {
            try? manager.removeItem(at: destination)
            throw error
        }
        return AskFile(path: destination.path, contentType: contentType, name: original)
    }

    /// Removes one copy.
    package static func remove(_ file: AskFile) {
        let manager = FileManager.default
        do {
            if manager.fileExists(atPath: file.path) {
                try manager.removeItem(atPath: file.path)
            }
        } catch {
            logger.error("Oxispan: could not delete \(file.path, privacy: .public): \(error, privacy: .public)")
        }
    }

    /// Removes the copies an answer carries.
    package static func discard(_ answer: AskAnswer) {
        switch answer {
        case .files(let files):
            for file in files { remove(file) }
        case .file(let file):
            remove(file)
        default:
            break
        }
    }
}
