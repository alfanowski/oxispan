import UIKit
import MapKit
import Ferrux

/// Links MapKit and registers the map cell.
public enum MapViews {
    /// Call once, before the app starts.
    @MainActor public static func register() {
        Views.register(.map) { MapContent(node: $0) }
    }
}

private final class PlaceAnnotation: NSObject, MKAnnotation {
    let nodeId: NodeId
    @objc dynamic var coordinate: CLLocationCoordinate2D
    @objc dynamic var title: String?
    var symbol: Symbol?

    init(nodeId: NodeId, coordinate: CLLocationCoordinate2D, title: String, symbol: Symbol?) {
        self.nodeId = nodeId
        self.coordinate = coordinate
        self.title = title
        self.symbol = symbol
    }
}

@MainActor
private final class MapContent: MKMapView, ViewContent, MKMapViewDelegate {
    var view: UIView { self }
    var ratio: CGFloat? { 0.75 }

    private static let placeId = "Ferrux.Place"
    private static let clusterId = "Ferrux.Cluster"

    private weak var node: Node?
    private var placed: [NodeId: PlaceAnnotation] = [:]
    private var fitted = false

    init(node: Node) {
        self.node = node
        super.init(frame: .zero)
        delegate = self
        register(
            MKMarkerAnnotationView.self,
            forAnnotationViewWithReuseIdentifier: Self.placeId
        )
        register(
            MKMarkerAnnotationView.self,
            forAnnotationViewWithReuseIdentifier: Self.clusterId
        )
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError() }

    func show() {
        guard let node else { return }
        accessibilityLabel = node.props.title
        reconcile(node)
        fitIfNeeded()
    }

    func pause() {}

    func resume() {
        fitIfNeeded()
    }

    override func layoutSubviews() {
        super.layoutSubviews()
        fitIfNeeded()
    }

    private func reconcile(_ node: Node) {
        let pins = Array(node.children).filter { $0.kind == .pin }
        let wanted = Set(pins.map(\.id))
        let gone = placed.filter { !wanted.contains($0.key) }
        for (id, annotation) in gone {
            removeAnnotation(annotation)
            placed[id] = nil
        }
        for pin in pins {
            guard let coordinate = pin.props.coordinate else { continue }
            let location = CLLocationCoordinate2D(
                latitude: coordinate.latitude,
                longitude: coordinate.longitude
            )
            let title = pin.props.title
            let symbol = pin.props.symbol
            if let annotation = placed[pin.id] {
                if annotation.coordinate.latitude != location.latitude
                    || annotation.coordinate.longitude != location.longitude
                {
                    annotation.coordinate = location
                }
                annotation.title = title
                annotation.symbol = symbol
                if let marker = view(for: annotation) as? MKMarkerAnnotationView {
                    marker.glyphImage = symbol?.image
                }
            } else {
                let annotation = PlaceAnnotation(
                    nodeId: pin.id,
                    coordinate: location,
                    title: title,
                    symbol: symbol
                )
                placed[pin.id] = annotation
                addAnnotation(annotation)
            }
        }
    }

    private func fitIfNeeded() {
        guard !fitted, !placed.isEmpty, bounds.width > 0, bounds.height > 0 else { return }
        fitted = true
        let places = Array(placed.values)
        if places.count == 1, let only = places.first {
            let span = MKCoordinateSpan(latitudeDelta: 0.01, longitudeDelta: 0.01)
            setRegion(MKCoordinateRegion(center: only.coordinate, span: span), animated: false)
        } else {
            showAnnotations(places, animated: false)
        }
    }

    func mapView(_: MKMapView, viewFor annotation: MKAnnotation) -> MKAnnotationView? {
        if let cluster = annotation as? MKClusterAnnotation {
            let view = dequeueReusableAnnotationView(
                withIdentifier: Self.clusterId,
                for: cluster
            ) as? MKMarkerAnnotationView
            view?.clusteringIdentifier = nil
            view?.glyphText = "\(cluster.memberAnnotations.count)"
            return view
        }
        guard let place = annotation as? PlaceAnnotation else { return nil }
        let view = dequeueReusableAnnotationView(
            withIdentifier: Self.placeId,
            for: place
        ) as? MKMarkerAnnotationView
        view?.clusteringIdentifier = Self.clusterId
        view?.glyphImage = place.symbol?.image
        view?.titleVisibility = .adaptive
        return view
    }

    func mapView(_: MKMapView, didSelect view: MKAnnotationView) {
        if let cluster = view.annotation as? MKClusterAnnotation {
            fitted = true
            showAnnotations(cluster.memberAnnotations, animated: true)
            deselectAnnotation(cluster, animated: false)
            return
        }
        guard let place = view.annotation as? PlaceAnnotation else { return }
        node?.send(.activated(place.nodeId))
        // Choosing the same pin again must be heard again.
        deselectAnnotation(place, animated: false)
    }
}
