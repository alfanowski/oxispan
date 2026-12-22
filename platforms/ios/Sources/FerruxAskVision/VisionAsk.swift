import Ferrux
import UIKit
import VisionKit

/// Registers the system document scanner.
@MainActor
public enum AskVision {
    public static func install() {
        AskRegistry.register(.scan, VisionPresenter())
    }
}

@MainActor
private final class VisionPresenter: AskPresenting {
    func present(
        _ request: AskRequest,
        from controller: UIViewController,
        source _: (any UIPopoverPresentationControllerSourceItem)?,
        answer: @escaping @MainActor (AskAnswer) -> Void
    ) {
        let session = AskSession(request, source: nil, answer: answer)
        guard case .scan = request else {
            session.send(.refused(.unavailable))
            return
        }
        guard AskUsage.allowed("NSCameraUsageDescription", for: request) else {
            session.send(.refused(.unavailable))
            return
        }
        guard VNDocumentCameraViewController.isSupported else {
            session.send(.refused(.unavailable))
            return
        }
        let scanner = VNDocumentCameraViewController()
        let coordinator = ScanCoordinator(session: session)
        scanner.delegate = coordinator
        AskHold.keep(coordinator, on: scanner)
        controller.present(scanner, animated: true)
    }
}

@MainActor
private final class ScanCoordinator: NSObject, @MainActor VNDocumentCameraViewControllerDelegate {
    private let session: AskSession

    init(session: AskSession) {
        self.session = session
    }

    func documentCameraViewController(
        _ controller: VNDocumentCameraViewController,
        didFinishWith scan: VNDocumentCameraScan
    ) {
        guard scan.pageCount <= AskLimits.files else {
            controller.dismiss(animated: true)
            session.send(.refused(.failed))
            return
        }
        var files: [AskFile] = []
        for index in 0..<scan.pageCount {
            let image = scan.imageOfPage(at: index)
            guard let data = image.jpegData(compressionQuality: 0.9) else {
                AskFiles.discard(.files(files))
                controller.dismiss(animated: true)
                session.send(.refused(.failed))
                return
            }
            do {
                files.append(try AskFiles.write(
                    data,
                    contentType: "public.jpeg",
                    name: "scan-\(index + 1).jpg"
                ))
            } catch {
                AskFiles.discard(.files(files))
                controller.dismiss(animated: true)
                session.send(.refused(.failed))
                return
            }
        }
        controller.dismiss(animated: true)
        session.send(.files(files))
    }

    func documentCameraViewControllerDidCancel(_ controller: VNDocumentCameraViewController) {
        controller.dismiss(animated: true)
        session.send(.cancelled)
    }

    func documentCameraViewController(
        _ controller: VNDocumentCameraViewController,
        didFailWithError _: any Error
    ) {
        controller.dismiss(animated: true)
        session.send(.refused(.failed))
    }
}
