import UIKit
import UniformTypeIdentifiers

/// The system screens that need only UIKit, always linked into the core target.
@MainActor
final class UIKitAsk: AskPresenting {
    func screen(for request: AskRequest) -> AskScreen? {
        switch request {
        case let .share(text, address, files):
            return { session, controller in
                Self.share(text: text, address: address, files: files, session, from: controller)
            }
        case .takePhoto:
            return { session, controller in Self.takePhoto(session, from: controller) }
        case let .pickFile(multiple):
            return { session, controller in Self.pickFile(multiple: multiple, session, from: controller) }
        case let .editVideo(file):
            return { session, controller in Self.editVideo(file, session, from: controller) }
        case let .define(term):
            return { session, controller in Self.define(term, session, from: controller) }
        default:
            return nil
        }
    }

    private static func share(
        text: String?,
        address: String?,
        files: [AskFile],
        _ session: AskSession,
        from controller: UIViewController
    ) {
        var items: [Any] = []
        if let text { items.append(text) }
        if let address, let url = URL(string: address) { items.append(url) }
        items.append(contentsOf: files.map(\.url))
        guard !items.isEmpty else { session.send(.refused(.failed)); return }
        let sheet = UIActivityViewController(activityItems: items, applicationActivities: nil)
        let popover = sheet.popoverPresentationController
        if let source = session.source {
            popover?.sourceItem = source
        } else {
            popover?.sourceView = controller.view
            popover?.sourceRect = CGRect(
                x: controller.view.bounds.midX, y: controller.view.bounds.midY, width: 0, height: 0
            )
            popover?.permittedArrowDirections = []
        }
        let session = session
        sheet.completionWithItemsHandler = { _, completed, _, _ in
            Task { @MainActor in session.send(completed ? .nothing : .cancelled) }
        }
        session.present(sheet, from: controller)
    }

    private static func takePhoto(_ session: AskSession, from controller: UIViewController) {
        guard AskUsage.allowed("NSCameraUsageDescription", for: session.request) else {
            session.send(.refused(.unavailable))
            return
        }
        guard UIImagePickerController.isSourceTypeAvailable(.camera) else {
            session.send(.refused(.unavailable))
            return
        }
        let picker = UIImagePickerController()
        picker.sourceType = .camera
        let coordinator = PhotoCoordinator(session: session)
        picker.delegate = coordinator
        session.hold(coordinator)
        session.present(picker, from: controller)
    }

    private static func pickFile(multiple: Bool, _ session: AskSession, from controller: UIViewController) {
        let picker = UIDocumentPickerViewController(forOpeningContentTypes: [.item], asCopy: true)
        picker.allowsMultipleSelection = multiple
        let coordinator = FileCoordinator(session: session)
        picker.delegate = coordinator
        session.hold(coordinator)
        session.present(picker, from: controller)
    }

    private static func editVideo(_ file: AskFile, _ session: AskSession, from controller: UIViewController) {
        guard UIVideoEditorController.canEditVideo(atPath: file.path) else {
            session.send(.refused(.unavailable))
            return
        }
        let editor = UIVideoEditorController()
        editor.videoPath = file.path
        let coordinator = VideoEditorCoordinator(session: session, original: file)
        editor.delegate = coordinator
        session.hold(coordinator)
        session.present(editor, from: controller)
    }

    private static func define(_ term: String, _ session: AskSession, from controller: UIViewController) {
        guard UIReferenceLibraryViewController.dictionaryHasDefinition(forTerm: term) else {
            session.send(.refused(.unavailable))
            return
        }
        let reference = UIReferenceLibraryViewController(term: term)
        reference.navigationItem.rightBarButtonItem = UIBarButtonItem(
            systemItem: .close,
            primaryAction: UIAction { [weak reference, session] _ in
                reference?.dismiss(animated: true) { session.send(.nothing) }
            }
        )
        let nav = UINavigationController(rootViewController: reference)
        session.present(nav, from: controller)
    }
}

@MainActor
private final class PhotoCoordinator: NSObject, UIImagePickerControllerDelegate, UINavigationControllerDelegate {
    private let session: AskSession

    init(session: AskSession) {
        self.session = session
    }

    func imagePickerController(
        _ picker: UIImagePickerController,
        didFinishPickingMediaWithInfo info: [UIImagePickerController.InfoKey: Any]
    ) {
        guard let image = info[.originalImage] as? UIImage else {
            picker.dismiss(animated: true)
            session.send(.refused(.failed))
            return
        }
        Task { @MainActor [session] in
            let file = await Task.detached { () -> AskFile? in
                guard let data = image.jpegData(compressionQuality: 0.9) else { return nil }
                return try? AskFiles.write(
                    data,
                    contentType: "public.jpeg",
                    name: "photo-\(UUID().uuidString).jpg"
                )
            }.value
            picker.dismiss(animated: true)
            session.send(file.map(AskAnswer.file) ?? .refused(.failed))
        }
    }

    func imagePickerControllerDidCancel(_ picker: UIImagePickerController) {
        picker.dismiss(animated: true)
        session.send(.cancelled)
    }
}

@MainActor
private final class FileCoordinator: NSObject, UIDocumentPickerDelegate {
    private let session: AskSession

    init(session: AskSession) {
        self.session = session
    }

    func documentPicker(_ controller: UIDocumentPickerViewController, didPickDocumentsAt urls: [URL]) {
        let session = session
        Task { @MainActor in
            let files = await Task.detached { () -> [AskFile]? in
                var files: [AskFile] = []
                do {
                    for url in urls {
                        let scoped = url.startAccessingSecurityScopedResource()
                        defer { if scoped { url.stopAccessingSecurityScopedResource() } }
                        let contentType = (try? url.resourceValues(forKeys: [.contentTypeKey]).contentType?.identifier)
                            ?? "public.data"
                        files.append(try AskFiles.move(url, contentType: contentType))
                    }
                    return files
                } catch {
                    AskFiles.discard(.files(files))
                    return nil
                }
            }.value
            controller.dismiss(animated: true)
            session.send(files.map(AskAnswer.files) ?? .refused(.failed))
        }
    }

    func documentPickerWasCancelled(_ controller: UIDocumentPickerViewController) {
        controller.dismiss(animated: true)
        session.send(.cancelled)
    }
}

@MainActor
private final class VideoEditorCoordinator: NSObject, UIVideoEditorControllerDelegate, UINavigationControllerDelegate {
    private let session: AskSession
    private let original: AskFile

    init(session: AskSession, original: AskFile) {
        self.session = session
        self.original = original
    }

    func videoEditorController(_ editor: UIVideoEditorController, didSaveEditedVideoToPath editedVideoPath: String) {
        let (session, original) = (session, original)
        Task { @MainActor in
            let file = await Task.detached {
                try? AskFiles.copy(
                    URL(fileURLWithPath: editedVideoPath),
                    contentType: original.contentType,
                    name: "edited-\(original.name)"
                )
            }.value
            editor.dismiss(animated: true)
            session.send(file.map(AskAnswer.file) ?? .refused(.failed))
        }
    }

    func videoEditorController(_ editor: UIVideoEditorController, didFailWithError _: any Error) {
        editor.dismiss(animated: true)
        session.send(.refused(.failed))
    }

    func videoEditorControllerDidCancel(_ editor: UIVideoEditorController) {
        editor.dismiss(animated: true)
        session.send(.cancelled)
    }
}
