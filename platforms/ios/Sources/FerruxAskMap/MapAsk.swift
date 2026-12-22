import Ferrux
import MapKit
import UIKit

/// Registers the place card and street view.
@MainActor
public enum AskMap: Module {
    public static func register(in registry: Registry) {
        registry.register { request in
            switch request {
            case let .showPlace(place):
                return { session, controller in showPlace(place, session, from: controller) }
            case let .lookAround(place):
                return { session, controller in
                    Task { @MainActor in
                        await lookAround(place, session: session, from: controller)
                    }
                }
            default:
                return nil
            }
        }
    }
}

@MainActor
private func showPlace(_ place: AskPlace, _ session: AskSession, from controller: UIViewController) {
    let item = MKMapItem(placemark: MKPlacemark(coordinate: CLLocationCoordinate2D(
        latitude: place.coordinate.latitude,
        longitude: place.coordinate.longitude
    )))
    if !place.name.isEmpty { item.name = place.name }
    let detail = MKMapItemDetailViewController(mapItem: item)
    let coordinator = PlaceCoordinator(session: session)
    detail.delegate = coordinator
    session.present(detail, from: controller)
}

@MainActor
private func lookAround(_ place: AskPlace, session: AskSession, from controller: UIViewController) async {
    let request = MKLookAroundSceneRequest(coordinate: CLLocationCoordinate2D(
        latitude: place.coordinate.latitude,
        longitude: place.coordinate.longitude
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
    let nav = UINavigationController(rootViewController: look)
    look.navigationItem.rightBarButtonItem = UIBarButtonItem(
        systemItem: .close,
        primaryAction: UIAction { [weak nav] _ in
            guard let nav else { session.send(.nothing); return }
            session.finish(nav, .nothing)
        }
    )
    session.present(nav, from: controller)
}

@MainActor
private final class PlaceCoordinator: NSObject, MKMapItemDetailViewControllerDelegate {

    private let session: AskSession

    init(session: AskSession) {
        self.session = session
        super.init()
        session.hold(self)
    }
    func mapItemDetailViewControllerDidFinish(_ controller: MKMapItemDetailViewController) {
        session.finish(controller, .nothing)
    }
}

