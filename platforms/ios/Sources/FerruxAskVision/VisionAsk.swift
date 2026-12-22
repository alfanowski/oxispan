import Ferrux
import UIKit
import VisionKit

/// Registers the system document scanner.
@MainActor
public enum AskVision: Module {
    public static func register(in registry: Registry) {
        registry.register { request in
            guard case .scan = request else { return nil }
            return { session, controller in
                guard AskUsage.allowed("NSCameraUsageDescription") else {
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
                session.present(scanner, from: controller)
            }
        }
    }
}

@MainActor
private final class ScanCoordinator: NSObject, @MainActor VNDocumentCameraViewControllerDelegate {

    private let session: AskSession

    init(session: AskSession) {
        self.session = session
        super.init()
        session.hold(self)
    }
    func documentCameraViewController(
        _ controller: VNDocumentCameraViewController,
        didFinishWith scan: VNDocumentCameraScan
    ) {
        let images = (0..<scan.pageCount).map { scan.imageOfPage(at: $0) }
        Task { @MainActor in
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
            session.finish(controller, files.map(AskAnswer.files) ?? .refused(.failed))
        }
    }

    func documentCameraViewControllerDidCancel(_ controller: VNDocumentCameraViewController) {
        session.finish(controller, .cancelled)
    }

    func documentCameraViewController(
        _ controller: VNDocumentCameraViewController,
        didFailWithError _: any Error
    ) {
        session.finish(controller, .refused(.failed))
    }
}

