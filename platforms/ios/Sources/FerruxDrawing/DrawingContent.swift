import UIKit
import PencilKit
import Ferrux

/// Links PencilKit and registers the drawing cell.
public enum DrawingViews {
    /// Call once, before the app starts.
    @MainActor public static func register() {
        Views.register(.drawing) { DrawingContent() }
    }
}

@MainActor
private final class DrawingContent: UIView, ViewContent, PKCanvasViewDelegate {
    var view: UIView { self }

    private let canvas = PKCanvasView()
    private weak var node: Node?
    private var nodeId: NodeId?
    private var send: EventSink?
    private var shownData: Data?
    private var usingTool = false
    private var applying = false
    private var paused = false

    override init(frame: CGRect) {
        super.init(frame: frame)
        canvas.delegate = self
        canvas.drawingPolicy = .anyInput
        canvas.backgroundColor = .systemBackground
        canvas.translatesAutoresizingMaskIntoConstraints = false
        addSubview(canvas)
        NSLayoutConstraint.activate([
            canvas.leadingAnchor.constraint(equalTo: leadingAnchor),
            canvas.trailingAnchor.constraint(equalTo: trailingAnchor),
            canvas.topAnchor.constraint(equalTo: topAnchor),
            canvas.bottomAnchor.constraint(equalTo: bottomAnchor),
        ])
        let ratio = heightAnchor.constraint(equalTo: widthAnchor)
        ratio.priority = .required - 1
        ratio.isActive = true
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError() }

    func show(_ props: Props, _ node: Node, send: @escaping EventSink) {
        self.send = send
        self.node = node
        if nodeId != node.id {
            nodeId = node.id
            shownData = nil
            usingTool = false
            applying = true
            canvas.drawing = PKDrawing()
            applying = false
        }
        canvas.accessibilityLabel = props.title
        guard !usingTool, let data = props.drawing, data != shownData else { return }
        let drawing: PKDrawing
        if data.isEmpty {
            drawing = PKDrawing()
        } else if let decoded = try? PKDrawing(data: data) {
            drawing = decoded
        } else {
            return
        }
        shownData = data
        applying = true
        canvas.drawing = drawing
        applying = false
    }

    func pause() {
        paused = true
        canvas.isHidden = true
        usingTool = false
    }

    func resume() {
        paused = false
        canvas.isHidden = false
    }

    func canvasViewDidBeginUsingTool(_: PKCanvasView) {
        usingTool = true
    }

    func canvasViewDidEndUsingTool(_: PKCanvasView) {
        usingTool = false
        sendIfChanged()
    }

    func canvasViewDrawingDidChange(_: PKCanvasView) {
        guard !applying, !usingTool else { return }
        sendIfChanged()
    }

    private func sendIfChanged() {
        guard !paused, let node, node.id == nodeId, let send else { return }
        let data = canvas.drawing.dataRepresentation()
        guard data.count <= maxDrawingBytes, data != shownData else { return }
        shownData = data
        node.drawingRevision += 1
        node.props.drawing = data
        send(.drawn(node.id, data, revision: node.drawingRevision))
    }
}
