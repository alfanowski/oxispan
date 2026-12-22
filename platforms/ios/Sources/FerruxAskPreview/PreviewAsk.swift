import Ferrux
import QuickLook
import UIKit

/// Registers the system quick look.
@MainActor
public enum AskPreview: Module {
    public static func register(in registry: Registry) {
        registry.register { request in
            guard case let .preview(files) = request else { return nil }
            return { session, controller in
                guard !files.isEmpty else {
                    session.send(.refused(.failed))
                    return
                }
                let preview = QLPreviewController()
                let coordinator = PreviewCoordinator(files: files, session: session)
                preview.dataSource = coordinator
                preview.delegate = coordinator
                session.present(preview, from: controller)
            }
        }
    }
}

private final class PreviewItem: NSObject, QLPreviewItem {
    let previewItemURL: URL?
    let previewItemTitle: String?

    init(_ file: AskFile) {
        (previewItemURL, previewItemTitle) = (file.url, file.name)
    }
}


@MainActor
private final class PreviewCoordinator: NSObject, @MainActor QLPreviewControllerDataSource, @MainActor QLPreviewControllerDelegate {
    private let session: AskSession
    private let files: [AskFile]

    init(files: [AskFile], session: AskSession) {
        self.session = session
        self.files = files
        super.init()
        session.hold(self)
    }

    func numberOfPreviewItems(in _: QLPreviewController) -> Int {
        files.count
    }

    func previewController(_: QLPreviewController, previewItemAt index: Int) -> any QLPreviewItem {
        PreviewItem(files[index])
    }

    func previewControllerDidDismiss(_ controller: QLPreviewController) {
        session.finish(controller, .nothing)
    }
}

