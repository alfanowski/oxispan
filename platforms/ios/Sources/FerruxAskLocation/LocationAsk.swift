import CoreLocation
import Ferrux
import UIKit

/// Registers the one-shot location request.
@MainActor
public enum AskLocation: Module {
    public static func register(in registry: Registry) {
        registry.register { request in
            guard case .currentLocation = request else { return nil }
            return { session, _ in
                guard AskUsage.allowed("NSLocationWhenInUseUsageDescription") else {
                    session.send(.refused(.unavailable))
                    return
                }
                _ = LocationCoordinator(session: session)
            }
        }
    }
}

@MainActor
private final class LocationCoordinator: NSObject, @MainActor CLLocationManagerDelegate {
    private let session: AskSession
    private let manager = CLLocationManager()

    init(session: AskSession) {
        self.session = session
        super.init()
        session.hold(self)
        manager.delegate = self
    }

    func locationManagerDidChangeAuthorization(_ manager: CLLocationManager) {
        switch manager.authorizationStatus {
        case .notDetermined:
            manager.requestWhenInUseAuthorization()
        case .authorizedAlways, .authorizedWhenInUse:
            manager.requestLocation()
        default:
            session.send(.refused(.denied))
        }
    }

    func locationManager(_: CLLocationManager, didUpdateLocations locations: [CLLocation]) {
        guard let location = locations.last,
              let coordinate = Coordinate(
                  latitude: location.coordinate.latitude,
                  longitude: location.coordinate.longitude
              )
        else {
            session.send(.refused(.failed))
            return
        }
        session.send(.place(AskPlace(name: "", coordinate: coordinate)))
    }

    func locationManager(_: CLLocationManager, didFailWithError error: any Error) {
        if let error = error as? CLError, error.code == .denied {
            session.send(.refused(.denied))
        } else {
            session.send(.refused(.failed))
        }
    }
}

