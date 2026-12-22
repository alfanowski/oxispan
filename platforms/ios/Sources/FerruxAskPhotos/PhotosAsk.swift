import Ferrux
import PhotosUI
import UIKit
import UniformTypeIdentifiers

/// Registers the system media picker.
@MainActor
public enum AskPhotos: Module {
    public static func register(in registry: Registry) {
        registry.register { request in
            guard case let .pickMedia(limit) = request else { return nil }
            return { session, controller in
                var configuration = PHPickerConfiguration()
                configuration.filter = .any(of: [.images, .videos])
                configuration.selectionLimit = Int(limit)
                let picker = PHPickerViewController(configuration: configuration)
                let coordinator = PhotosCoordinator(session: session)
                picker.delegate = coordinator
                session.present(picker, from: controller)
            }
        }
    }
}

@MainActor
private final class PhotosCoordinator: NSObject, PHPickerViewControllerDelegate {

    private let session: AskSession

    init(session: AskSession) {
        self.session = session
        super.init()
        session.hold(self)
    }
    func picker(_ picker: PHPickerViewController, didFinishPicking results: [PHPickerResult]) {
        guard !results.isEmpty else {
            session.finish(picker, .cancelled)
            return
        }
        picker.dismiss(animated: true) {
            Task { @MainActor in
                var files: [AskFile] = []
                for result in results {
                    let provider = result.itemProvider
                    let type = provider.registeredTypeIdentifiers.first ?? UTType.data.identifier
                    guard let file = await Self.load(provider, type: type) else {
                        AskFiles.discard(.files(files))
                        self.session.finish(picker, .refused(.failed))
                        return
                    }
                    files.append(file)
                }
                self.session.finish(picker, .files(files))
            }
        }
    }

    /// The copy has to be made inside the callback: the temporary file goes
    /// away when it returns.
    private static func load(_ provider: NSItemProvider, type: String) async -> AskFile? {
        let suggested = provider.suggestedName
        return await withCheckedContinuation { continuation in
            provider.loadFileRepresentation(forTypeIdentifier: type) { url, _ in
                guard let url else {
                    continuation.resume(returning: nil)
                    return
                }
                let name = suggested ?? url.lastPathComponent
                let file = try? AskFiles.copy(url, contentType: type, name: name)
                continuation.resume(returning: file)
            }
        }
    }
}

