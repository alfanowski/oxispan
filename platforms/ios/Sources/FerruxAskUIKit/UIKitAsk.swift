import Ferrux
import UIKit
import UniformTypeIdentifiers

/// Registers the system screens that need only UIKit.
@MainActor
public enum AskUIKit {
    public static func install() {
        let presenter = UIKitPresenter()
        for kind in [AskKind.share, .takePhoto, .pickFile, .editVideo, .define] {
            AskRegistry.register(kind, presenter)
        }
    }
}

@MainActor
private final class UIKitPresenter: AskPresenting {
    func present(
        _ request: AskRequest,
        from controller: UIViewController,
        source: (any UIPopoverPresentationControllerSourceItem)?,
        answer: @escaping @MainActor (AskAnswer) -> Void
    ) {
        let session = AskSession(request, source: source, answer: answer)
        switch request {
        case let .share(text, address, files):
            share(text: text, address: address, files: files, session, from: controller)
        case .takePhoto:
            takePhoto(session, from: controller)
        case let .pickFile(multiple):
            pickFile(multiple: multiple, session, from: controller)
        case let .editVideo(file):
            editVideo(file, session, from: controller)
        case let .define(term):
            define(term, session, from: controller)
        default:
            session.send(.refused(.unavailable))
        }
    }

    private func share(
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
        sheet.popoverPresentationController?.sourceItem = session.source
        sheet.completionWithItemsHandler = { _, completed, _, _ in
            Task { @MainActor in session.send(completed ? .nothing : .cancelled) }
        }
        controller.present(sheet, animated: true)
    }

    private func takePhoto(_ session: AskSession, from controller: UIViewController) {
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
        AskHold.keep(coordinator, on: picker)
        controller.present(picker, animated: true)
    }

    private func pickFile(multiple: Bool, _ session: AskSession, from controller: UIViewController) {
        let picker = UIDocumentPickerViewController(forOpeningContentTypes: [.item], asCopy: true)
        picker.allowsMultipleSelection = multiple
        let coordinator = FileCoordinator(session: session)
        picker.delegate = coordinator
        AskHold.keep(coordinator, on: picker)
        controller.present(picker, animated: true)
    }

    private func editVideo(_ file: AskFile, _ session: AskSession, from controller: UIViewController) {
        guard UIVideoEditorController.canEditVideo(atPath: file.path) else {
            session.send(.refused(.unavailable))
            return
        }
        let editor = UIVideoEditorController()
        editor.videoPath = file.path
        let coordinator = VideoEditorCoordinator(session: session, original: file)
        editor.delegate = coordinator
        AskHold.keep(coordinator, on: editor)
        controller.present(editor, animated: true)
    }

    private func define(_ term: String, _ session: AskSession, from controller: UIViewController) {
        guard UIReferenceLibraryViewController.dictionaryHasDefinition(forTerm: term) else {
            session.send(.refused(.unavailable))
            return
        }
        let reference = UIReferenceLibraryViewController(term: term)
        reference.navigationItem.rightBarButtonItem = UIBarButtonItem(
            systemItem: .close,
            primaryAction: UIAction { [weak reference] _ in
                reference?.dismiss(animated: true) { session.send(.nothing) }
            }
        )
        let nav = UINavigationController(rootViewController: reference)
        let coordinator = DismissCoordinator(session: session)
        AskHold.keep(coordinator, on: nav)
        controller.present(nav, animated: true)
        nav.presentationController?.delegate = coordinator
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
        guard let image = info[.originalImage] as? UIImage,
              let data = image.jpegData(compressionQuality: 0.9)
        else {
            picker.dismiss(animated: true)
            session.send(.refused(.failed))
            return
        }
        let answer: AskAnswer
        do {
            let file = try AskFiles.write(
                data,
                contentType: "public.jpeg",
                name: "photo-\(UUID().uuidString).jpg"
            )
            answer = .files([file])
        } catch {
            answer = .refused(.failed)
        }
        picker.dismiss(animated: true)
        session.send(answer)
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
        guard urls.count <= AskLimits.files else {
            controller.dismiss(animated: true)
            session.send(.refused(.failed))
            return
        }
        var files: [AskFile] = []
        do {
            for url in urls {
                let scoped = url.startAccessingSecurityScopedResource()
                defer { if scoped { url.stopAccessingSecurityScopedResource() } }
                let contentType = (try? url.resourceValues(forKeys: [.contentTypeKey]).contentType?.identifier)
                    ?? "public.data"
                files.append(try AskFiles.copy(url, contentType: contentType))
            }
            controller.dismiss(animated: true)
            session.send(.files(files))
        } catch {
            AskFiles.discard(.files(files))
            controller.dismiss(animated: true)
            session.send(.refused(.failed))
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
        let answer: AskAnswer
        do {
            let file = try AskFiles.copy(
                URL(fileURLWithPath: editedVideoPath),
                contentType: original.contentType,
                name: "edited-\(original.name)"
            )
            answer = .files([file])
        } catch {
            answer = .refused(.failed)
        }
        editor.dismiss(animated: true)
        session.send(answer)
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

@MainActor
private final class DismissCoordinator: NSObject, UIAdaptivePresentationControllerDelegate {
    private let session: AskSession

    init(session: AskSession) {
        self.session = session
    }

    func presentationControllerDidDismiss(_: UIPresentationController) {
        session.send(.cancelled)
    }
}
