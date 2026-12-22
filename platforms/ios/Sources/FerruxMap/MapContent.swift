import UIKit
import MapKit
import Ferrux

/// Links MapKit and registers the map cell.
public enum MapViews {
    /// Call once, before the app starts.
    @MainActor public static func register() {
        Views.register(.map) { MapContent() }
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
private final class MapContent: UIView, ViewContent, MKMapViewDelegate {
    var view: UIView { self }

    private static let placeId = "Ferrux.Place"
    private static let clusterId = "Ferrux.Cluster"

    private let mapView = MKMapView()
    private var annotations: [NodeId: PlaceAnnotation] = [:]
    private var node: Node?
    private var nodeId: NodeId?
    private var send: EventSink?
    private var fitted = false

    override init(frame: CGRect) {
        super.init(frame: frame)
        mapView.delegate = self
        mapView.register(
            MKMarkerAnnotationView.self,
            forAnnotationViewWithReuseIdentifier: Self.placeId
        )
        mapView.register(
            MKMarkerAnnotationView.self,
            forAnnotationViewWithReuseIdentifier: Self.clusterId
        )
        installMapView()
        let ratio = heightAnchor.constraint(equalTo: widthAnchor, multiplier: 0.75)
        ratio.priority = .required - 1
        ratio.isActive = true
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError() }

    private func installMapView() {
        guard mapView.superview == nil else { return }
        mapView.translatesAutoresizingMaskIntoConstraints = false
        addSubview(mapView)
        NSLayoutConstraint.activate([
            mapView.leadingAnchor.constraint(equalTo: leadingAnchor),
            mapView.trailingAnchor.constraint(equalTo: trailingAnchor),
            mapView.topAnchor.constraint(equalTo: topAnchor),
            mapView.bottomAnchor.constraint(equalTo: bottomAnchor),
        ])
    }

    func show(_ props: Props, _ node: Node, send: @escaping EventSink) {
        self.send = send
        self.node = node
        if nodeId != node.id {
            nodeId = node.id
            fitted = false
            mapView.removeAnnotations(Array(annotations.values))
            annotations.removeAll()
        }
        mapView.accessibilityLabel = props.title
        reconcile(node)
        fitIfNeeded()
    }

    func pause() {
        mapView.removeFromSuperview()
    }

    func resume() {
        installMapView()
        fitIfNeeded()
    }

    override func layoutSubviews() {
        super.layoutSubviews()
        fitIfNeeded()
    }

    private func reconcile(_ node: Node) {
        let pins = Array(node.children).filter { $0.kind == .pin }
        let wanted = Set(pins.map(\.id))
        let gone = annotations.filter { !wanted.contains($0.key) }
        for (id, annotation) in gone {
            mapView.removeAnnotation(annotation)
            annotations[id] = nil
        }
        for pin in pins {
            guard let coordinate = pin.props.coordinate else { continue }
            let location = CLLocationCoordinate2D(
                latitude: coordinate.latitude,
                longitude: coordinate.longitude
            )
            let title = pin.props.title
            let symbol = pin.props.symbol
            if let annotation = annotations[pin.id] {
                if annotation.coordinate.latitude != location.latitude
                    || annotation.coordinate.longitude != location.longitude
                {
                    annotation.coordinate = location
                }
                annotation.title = title
                annotation.symbol = symbol
                if let marker = mapView.view(for: annotation) as? MKMarkerAnnotationView {
                    marker.glyphImage = symbol?.image
                }
            } else {
                let annotation = PlaceAnnotation(
                    nodeId: pin.id,
                    coordinate: location,
                    title: title,
                    symbol: symbol
                )
                annotations[pin.id] = annotation
                mapView.addAnnotation(annotation)
            }
        }
    }

    private func fitIfNeeded() {
        guard !fitted, !annotations.isEmpty, bounds.width > 0, bounds.height > 0 else { return }
        fitted = true
        let places = Array(annotations.values)
        if places.count == 1, let only = places.first {
            let span = MKCoordinateSpan(latitudeDelta: 0.01, longitudeDelta: 0.01)
            mapView.setRegion(MKCoordinateRegion(center: only.coordinate, span: span), animated: false)
        } else {
            mapView.showAnnotations(places, animated: false)
        }
    }

    func mapView(_ mapView: MKMapView, viewFor annotation: MKAnnotation) -> MKAnnotationView? {
        if let cluster = annotation as? MKClusterAnnotation {
            let view = mapView.dequeueReusableAnnotationView(
                withIdentifier: Self.clusterId,
                for: cluster
            ) as? MKMarkerAnnotationView
            view?.clusteringIdentifier = nil
            view?.glyphText = "\(cluster.memberAnnotations.count)"
            return view
        }
        guard let place = annotation as? PlaceAnnotation else { return nil }
        let view = mapView.dequeueReusableAnnotationView(
            withIdentifier: Self.placeId,
            for: place
        ) as? MKMarkerAnnotationView
        view?.clusteringIdentifier = Self.clusterId
        view?.glyphImage = place.symbol?.image
        view?.titleVisibility = .adaptive
        return view
    }

    func mapView(_ mapView: MKMapView, didSelect view: MKAnnotationView) {
        if let cluster = view.annotation as? MKClusterAnnotation {
            fitted = true
            mapView.showAnnotations(cluster.memberAnnotations, animated: true)
            mapView.deselectAnnotation(cluster, animated: false)
            return
        }
        guard let place = view.annotation as? PlaceAnnotation else { return }
        send?(.activated(place.nodeId))
    }
}
