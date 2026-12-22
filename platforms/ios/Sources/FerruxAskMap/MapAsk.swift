import Ferrux
import MapKit
import UIKit

/// Registers the place card and street view.
@MainActor
public enum AskMap {
    public static func install() {
        let presenter = MapPresenter()
        AskRegistry.register(.showPlace, presenter)
        AskRegistry.register(.lookAround, presenter)
    }
}

@MainActor
private final class MapPresenter: AskPresenting {
    func present(
        _ request: AskRequest,
        from controller: UIViewController,
        source _: (any UIPopoverPresentationControllerSourceItem)?,
        answer: @escaping @MainActor (AskAnswer) -> Void
    ) {
        let session = AskSession(request, source: nil, answer: answer)
        switch request {
        case let .showPlace(place):
            showPlace(place, session, from: controller)
        case let .lookAround(place):
            let coordinator = LookAroundCoordinator(session: session)
            Task { @MainActor in
                await coordinator.run(place, from: controller)
            }
        default:
            session.send(.refused(.unavailable))
        }
    }

    private func showPlace(_ place: AskPlace, _ session: AskSession, from controller: UIViewController) {
        let item = MKMapItem(placemark: MKPlacemark(coordinate: CLLocationCoordinate2D(
            latitude: place.latitude,
            longitude: place.longitude
        )))
        if !place.name.isEmpty { item.name = place.name }
        let detail = MKMapItemDetailViewController(mapItem: item)
        let coordinator = PlaceCoordinator(session: session)
        detail.delegate = coordinator
        AskHold.keep(coordinator, on: detail)
        controller.present(detail, animated: true)
        detail.presentationController?.delegate = coordinator
    }
}

@MainActor
private final class PlaceCoordinator: NSObject, MKMapItemDetailViewControllerDelegate, UIAdaptivePresentationControllerDelegate {
    private let session: AskSession

    init(session: AskSession) {
        self.session = session
    }

    func mapItemDetailViewControllerDidFinish(_ controller: MKMapItemDetailViewController) {
        let session = session
        controller.dismiss(animated: true) { session.send(.nothing) }
    }

    func presentationControllerDidDismiss(_: UIPresentationController) {
        session.send(.nothing)
    }
}

@MainActor
private final class LookAroundCoordinator: NSObject, UIAdaptivePresentationControllerDelegate {
    private let session: AskSession

    init(session: AskSession) {
        self.session = session
    }

    func run(_ place: AskPlace, from controller: UIViewController) async {
        let request = MKLookAroundSceneRequest(coordinate: CLLocationCoordinate2D(
            latitude: place.latitude,
            longitude: place.longitude
        ))
        let scene: MKLookAroundScene?
        do {
            scene = try await request.scene
        } catch {
            scene = nil
        }
        guard let scene else {
            session.send(.refused(.unavailable))
            return
        }
        guard controller.viewIfLoaded?.window != nil else {
            session.send(.cancelled)
            return
        }
        let look = MKLookAroundViewController(scene: scene)
        let session = session
        look.navigationItem.rightBarButtonItem = UIBarButtonItem(
            systemItem: .close,
            primaryAction: UIAction { [weak look, session] _ in
                look?.dismiss(animated: true) { session.send(.nothing) }
            }
        )
        let nav = UINavigationController(rootViewController: look)
        AskHold.keep(self, on: nav)
        controller.present(nav, animated: true)
        nav.presentationController?.delegate = self
    }

    func presentationControllerDidDismiss(_: UIPresentationController) {
        session.send(.nothing)
    }
}
