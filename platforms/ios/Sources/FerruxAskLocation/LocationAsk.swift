import CoreLocation
import Ferrux
import UIKit

/// Registers the one-shot location request.
@MainActor
public enum AskLocation {
    public static func install() {
        AskRegistry.register(.currentLocation, LocationPresenter())
    }
}

@MainActor
private final class LocationPresenter: AskPresenting {
    func present(
        _ request: AskRequest,
        from controller: UIViewController,
        source _: (any UIPopoverPresentationControllerSourceItem)?,
        answer: @escaping @MainActor (AskAnswer) -> Void
    ) {
        let session = AskSession(request, source: nil, answer: answer)
        guard case .currentLocation = request else {
            session.send(.refused(.unavailable))
            return
        }
        guard AskUsage.allowed("NSLocationWhenInUseUsageDescription", for: request) else {
            session.send(.refused(.unavailable))
            return
        }
        guard CLLocationManager.locationServicesEnabled() else {
            session.send(.refused(.unavailable))
            return
        }
        let manager = CLLocationManager()
        let coordinator = LocationCoordinator(session: session, manager: manager)
        manager.delegate = coordinator
        AskHold.keep(coordinator, on: controller)
        coordinator.start()
    }
}

@MainActor
private final class LocationCoordinator: NSObject, @MainActor CLLocationManagerDelegate {
    private let session: AskSession
    private let manager: CLLocationManager
    private var started = false
    private var asked = false
    private var finished = false

    init(session: AskSession, manager: CLLocationManager) {
        self.session = session
        self.manager = manager
    }

    func start() {
        started = true
        switch manager.authorizationStatus {
        case .denied, .restricted:
            finish(.refused(.denied))
        case .notDetermined:
            manager.requestWhenInUseAuthorization()
        default:
            request()
        }
    }

    private func request() {
        guard !asked, !finished else { return }
        asked = true
        manager.requestLocation()
    }

    func locationManagerDidChangeAuthorization(_ manager: CLLocationManager) {
        guard started, !finished else { return }
        switch manager.authorizationStatus {
        case .authorizedAlways, .authorizedWhenInUse:
            request()
        case .denied, .restricted:
            finish(.refused(.denied))
        default:
            break
        }
    }

    func locationManager(_: CLLocationManager, didUpdateLocations locations: [CLLocation]) {
        guard let location = locations.last else {
            finish(.refused(.failed))
            return
        }
        finish(.place(AskPlace(
            name: "",
            latitude: location.coordinate.latitude,
            longitude: location.coordinate.longitude
        )))
    }

    func locationManager(_: CLLocationManager, didFailWithError error: any Error) {
        if let error = error as? CLError, error.code == .denied {
            finish(.refused(.denied))
        } else {
            finish(.refused(.failed))
        }
    }

    private func finish(_ answer: AskAnswer) {
        guard !finished else { return }
        finished = true
        manager.stopUpdatingLocation()
        session.send(answer)
    }
}
