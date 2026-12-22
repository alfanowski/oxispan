import Ferrux
import MapKit
import UIKit

/// Registers the place card and street view.
@MainActor
public enum AskMap: Module {
    public static func register(in registry: Registry) {
        registry.register(MapPresenter())
    }
}

@MainActor
private final class MapPresenter: AskPresenting {
    func screen(for request: AskRequest) -> AskScreen? {
        switch request {
        case let .showPlace(place):
            return { session, controller in Self.showPlace(place, session, from: controller) }
        case let .lookAround(place):
            return { session, controller in
                let coordinator = LookAroundCoordinator(session: session)
                Task { @MainActor in
                    await coordinator.run(place, from: controller)
                }
            }
        default:
            return nil
        }
    }

    private static func showPlace(_ place: AskPlace, _ session: AskSession, from controller: UIViewController) {
        let item = MKMapItem(placemark: MKPlacemark(coordinate: CLLocationCoordinate2D(
            latitude: place.latitude,
            longitude: place.longitude
        )))
        if !place.name.isEmpty { item.name = place.name }
        let detail = MKMapItemDetailViewController(mapItem: item)
        let coordinator = PlaceCoordinator(session: session)
        detail.delegate = coordinator
        session.hold(coordinator)
        session.present(detail, from: controller)
    }
}

@MainActor
private final class PlaceCoordinator: NSObject, MKMapItemDetailViewControllerDelegate {
    private let session: AskSession

    init(session: AskSession) {
        self.session = session
    }

    func mapItemDetailViewControllerDidFinish(_ controller: MKMapItemDetailViewController) {
        let session = session
        controller.dismiss(animated: true) { session.send(.nothing) }
    }
}

@MainActor
private final class LookAroundCoordinator: NSObject {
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
        guard !session.isFinished else { return }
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
            primaryAction: UIAction { [weak look] _ in
                look?.dismiss(animated: true) { session.send(.nothing) }
            }
        )
        let nav = UINavigationController(rootViewController: look)
        session.hold(self)
        session.present(nav, from: controller)
    }
}
