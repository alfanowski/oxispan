import Ferrux
import QuickLook
import UIKit

/// Registers the system quick look.
@MainActor
public enum AskPreview {
    public static func install() {
        AskRegistry.register(.preview, PreviewPresenter())
    }
}

@MainActor
private final class PreviewPresenter: AskPresenting {
    func present(
        _ request: AskRequest,
        from controller: UIViewController,
        source _: (any UIPopoverPresentationControllerSourceItem)?,
        answer: @escaping @MainActor (AskAnswer) -> Void
    ) {
        let session = AskSession(request, source: nil, answer: answer)
        guard case let .preview(files) = request, !files.isEmpty else {
            session.send(.refused(.failed))
            return
        }
        let preview = PreviewController(files: files, session: session)
        AskHold.keep(preview, on: preview)
        controller.present(preview, animated: true)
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
private final class PreviewController: QLPreviewController, QLPreviewControllerDataSource {
    private let files: [AskFile]
    private let session: AskSession
    private var reported = false

    init(files: [AskFile], session: AskSession) {
        (self.files, self.session) = (files, session)
        super.init(nibName: nil, bundle: nil)
        dataSource = self
    }

    @available(*, unavailable)
    required init?(coder _: NSCoder) { fatalError() }

    func numberOfPreviewItems(in _: QLPreviewController) -> Int {
        files.count
    }

    func previewController(_: QLPreviewController, previewItemAt index: Int) -> any QLPreviewItem {
        PreviewItem(files[index])
    }

    override func viewDidDisappear(_ animated: Bool) {
        super.viewDidDisappear(animated)
        guard !reported, isBeingDismissed || presentingViewController == nil else { return }
        reported = true
        session.send(.nothing)
    }
}
