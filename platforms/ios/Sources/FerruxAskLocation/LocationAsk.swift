import CoreLocation
import Ferrux
import UIKit

/// Registers the one-shot location request.
@MainActor
public enum AskLocation: Module {
    public static func register(in registry: Registry) {
        registry.register(LocationPresenter())
    }
}

@MainActor
private final class LocationPresenter: AskPresenting {
    func screen(for request: AskRequest) -> AskScreen? {
        guard case .currentLocation = request else { return nil }
        return { session, _ in
            guard AskUsage.allowed("NSLocationWhenInUseUsageDescription", for: request) else {
                session.send(.refused(.unavailable))
                return
            }
            Task { @MainActor in
                let enabled = await Task.detached { CLLocationManager.locationServicesEnabled() }.value
                guard !session.isFinished else { return }
                guard enabled else {
                    session.send(.refused(.unavailable))
                    return
                }
                let manager = CLLocationManager()
                let coordinator = LocationCoordinator(session: session, manager: manager)
                manager.delegate = coordinator
                session.hold(coordinator)
                coordinator.start()
            }
        }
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
