import Ferrux
import PhotosUI
import UIKit
import UniformTypeIdentifiers

/// Registers the system media picker.
@MainActor
public enum AskPhotos {
    public static func install() {
        AskRegistry.register(.pickMedia, PhotosPresenter())
    }
}

@MainActor
private final class PhotosPresenter: AskPresenting {
    func present(
        _ request: AskRequest,
        from controller: UIViewController,
        source _: (any UIPopoverPresentationControllerSourceItem)?,
        answer: @escaping @MainActor (AskAnswer) -> Void
    ) {
        let session = AskSession(request, source: nil, answer: answer)
        guard case let .pickMedia(limit) = request else {
            session.send(.refused(.unavailable))
            return
        }
        var configuration = PHPickerConfiguration()
        configuration.filter = .any(of: [.images, .videos])
        configuration.selectionLimit = Int(limit)
        let picker = PHPickerViewController(configuration: configuration)
        let coordinator = PhotosCoordinator(session: session)
        picker.delegate = coordinator
        AskHold.keep(coordinator, on: picker)
        controller.present(picker, animated: true)
    }
}

@MainActor
private final class PhotosCoordinator: NSObject, PHPickerViewControllerDelegate {
    private let session: AskSession

    init(session: AskSession) {
        self.session = session
    }

    func picker(_ picker: PHPickerViewController, didFinishPicking results: [PHPickerResult]) {
        picker.dismiss(animated: true)
        guard !results.isEmpty else {
            session.send(.cancelled)
            return
        }
        Task { @MainActor in
            var files: [AskFile] = []
            for result in results {
                let provider = result.itemProvider
                let type = provider.registeredTypeIdentifiers.first ?? UTType.data.identifier
                guard let file = await Self.load(provider, type: type) else {
                    AskFiles.discard(.files(files))
                    session.send(.refused(.failed))
                    return
                }
                files.append(file)
            }
            session.send(.files(files))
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
