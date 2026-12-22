import Ferrux
import UIKit
import VisionKit

/// Registers the system document scanner.
@MainActor
public enum AskVision: Module {
    public static func register(in registry: Registry) {
        registry.register(VisionPresenter())
    }
}

@MainActor
private final class VisionPresenter: AskPresenting {
    func screen(for request: AskRequest) -> AskScreen? {
        guard case .scan = request else { return nil }
        return { session, controller in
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
            session.hold(coordinator)
            session.present(scanner, from: controller)
        }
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
        let images = (0..<scan.pageCount).map { scan.imageOfPage(at: $0) }
        Task { @MainActor [session] in
            let files = await Task.detached { () -> [AskFile]? in
                var files: [AskFile] = []
                for (index, image) in images.enumerated() {
                    guard let data = image.jpegData(compressionQuality: 0.9) else {
                        AskFiles.discard(.files(files))
                        return nil
                    }
                    do {
                        files.append(try AskFiles.write(
                            data,
                            contentType: "public.jpeg",
                            name: "scan-\(index + 1).jpg"
                        ))
                    } catch {
                        AskFiles.discard(.files(files))
                        return nil
                    }
                }
                return files
            }.value
            controller.dismiss(animated: true)
            session.send(files.map(AskAnswer.files) ?? .refused(.failed))
        }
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
