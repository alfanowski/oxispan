import UIKit
import UniformTypeIdentifiers

/// The system screens that need only UIKit, always linked into the core target.
@MainActor
func uikitAsk(_ request: AskRequest) -> AskScreen? {
    switch request {
    case let .share(text, address, files):
        return { session, controller in
            shareScreen(text: text, address: address, files: files, session, from: controller)
        }
    case .takePhoto:
        return { session, controller in takePhotoScreen(session, from: controller) }
    case let .pickFile(multiple):
        return { session, controller in pickFileScreen(multiple: multiple, session, from: controller) }
    case let .editVideo(file):
        return { session, controller in editVideoScreen(file, session, from: controller) }
    case let .define(term):
        return { session, controller in defineScreen(term, session, from: controller) }
    default:
        return nil
    }
}

@MainActor
private func shareScreen(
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
    sheet.completionWithItemsHandler = { [weak sheet, session] _, completed, _, _ in
        Task { @MainActor in
            guard let sheet else { session.send(completed ? .nothing : .cancelled); return }
            session.finish(sheet, completed ? .nothing : .cancelled)
        }
    }
    session.present(sheet, from: controller)
}

@MainActor
private func takePhotoScreen(_ session: AskSession, from controller: UIViewController) {
    guard AskUsage.allowed("NSCameraUsageDescription") else {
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
    session.present(picker, from: controller)
}

@MainActor
private func pickFileScreen(multiple: Bool, _ session: AskSession, from controller: UIViewController) {
    let picker = UIDocumentPickerViewController(forOpeningContentTypes: [.item], asCopy: true)
    picker.allowsMultipleSelection = multiple
    let coordinator = FileCoordinator(session: session)
    picker.delegate = coordinator
    session.present(picker, from: controller)
}

@MainActor
private func editVideoScreen(_ file: AskFile, _ session: AskSession, from controller: UIViewController) {
    guard UIVideoEditorController.canEditVideo(atPath: file.path) else {
        session.send(.refused(.unavailable))
        return
    }
    let editor = UIVideoEditorController()
    editor.videoPath = file.path
    let coordinator = VideoEditorCoordinator(session: session, original: file)
    editor.delegate = coordinator
    session.present(editor, from: controller)
}

@MainActor
private func defineScreen(_ term: String, _ session: AskSession, from controller: UIViewController) {
    guard UIReferenceLibraryViewController.dictionaryHasDefinition(forTerm: term) else {
        session.send(.refused(.unavailable))
        return
    }
    let reference = UIReferenceLibraryViewController(term: term)
    let nav = UINavigationController(rootViewController: reference)
    reference.navigationItem.rightBarButtonItem = UIBarButtonItem(
        systemItem: .close,
        primaryAction: UIAction { [weak nav, session] _ in
            guard let nav else { session.send(.nothing); return }
            session.finish(nav, .nothing)
        }
    )
    session.present(nav, from: controller)
}

@MainActor
private final class PhotoCoordinator: NSObject, UIImagePickerControllerDelegate, UINavigationControllerDelegate {

    private let session: AskSession

    init(session: AskSession) {
        self.session = session
        super.init()
        session.hold(self)
    }
    func imagePickerController(
        _ picker: UIImagePickerController,
        didFinishPickingMediaWithInfo info: [UIImagePickerController.InfoKey: Any]
    ) {
        guard let image = info[.originalImage] as? UIImage else {
            session.finish(picker, .refused(.failed))
            return
        }
        Task { @MainActor in
            let file = await Task.detached { () -> AskFile? in
                guard let data = image.jpegData(compressionQuality: 0.9) else { return nil }
                return try? AskFiles.write(data, contentType: "public.jpeg", name: "photo.jpg")
            }.value
            session.finish(picker, file.map(AskAnswer.file) ?? .refused(.failed))
        }
    }

    func imagePickerControllerDidCancel(_ picker: UIImagePickerController) {
        session.finish(picker, .cancelled)
    }
}


@MainActor
private final class FileCoordinator: NSObject, UIDocumentPickerDelegate {

    private let session: AskSession

    init(session: AskSession) {
        self.session = session
        super.init()
        session.hold(self)
    }
    func documentPicker(_ controller: UIDocumentPickerViewController, didPickDocumentsAt urls: [URL]) {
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
            session.finish(controller, files.map(AskAnswer.files) ?? .refused(.failed))
        }
    }

    func documentPickerWasCancelled(_ controller: UIDocumentPickerViewController) {
        session.finish(controller, .cancelled)
    }
}


@MainActor
private final class VideoEditorCoordinator: NSObject, UIVideoEditorControllerDelegate, UINavigationControllerDelegate {
    private let session: AskSession
    private let original: AskFile

    init(session: AskSession, original: AskFile) {
        self.session = session
        self.original = original
        super.init()
        session.hold(self)
    }

    func videoEditorController(_ editor: UIVideoEditorController, didSaveEditedVideoToPath editedVideoPath: String) {
        let original = original
        Task { @MainActor in
            let file = await Task.detached {
                try? AskFiles.copy(
                    URL(fileURLWithPath: editedVideoPath),
                    contentType: original.contentType,
                    name: "edited-\(original.name)"
                )
            }.value
            session.finish(editor, file.map(AskAnswer.file) ?? .refused(.failed))
        }
    }

    func videoEditorController(_ editor: UIVideoEditorController, didFailWithError _: any Error) {
        session.finish(editor, .refused(.failed))
    }

    func videoEditorControllerDidCancel(_ editor: UIVideoEditorController) {
        session.finish(editor, .cancelled)
    }
}

