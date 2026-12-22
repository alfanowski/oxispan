import Ferrux
import QuickLook
import UIKit

/// Registers the system quick look.
@MainActor
public enum AskPreview: Module {
    public static func register(in registry: Registry) {
        registry.register(PreviewPresenter())
    }
}

@MainActor
private final class PreviewPresenter: AskPresenting {
    func screen(for request: AskRequest) -> AskScreen? {
        guard case let .preview(files) = request else { return nil }
        return { session, controller in
            guard !files.isEmpty else {
                session.send(.refused(.failed))
                return
            }
            let preview = PreviewController(files: files, session: session)
            session.hold(preview)
            session.present(preview, from: controller)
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
private final class PreviewController: QLPreviewController, QLPreviewControllerDataSource, @MainActor QLPreviewControllerDelegate {
    private let files: [AskFile]
    private let session: AskSession

    init(files: [AskFile], session: AskSession) {
        (self.files, self.session) = (files, session)
        super.init(nibName: nil, bundle: nil)
        dataSource = self
        delegate = self
    }

    @available(*, unavailable)
    required init?(coder _: NSCoder) { fatalError() }

    func numberOfPreviewItems(in _: QLPreviewController) -> Int {
        files.count
    }

    func previewController(_: QLPreviewController, previewItemAt index: Int) -> any QLPreviewItem {
        PreviewItem(files[index])
    }

    func previewControllerDidDismiss(_: QLPreviewController) {
        session.send(.nothing)
    }
}
