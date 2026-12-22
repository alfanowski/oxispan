import UIKit
import PencilKit
import Ferrux

/// Links PencilKit and registers the drawing cell.
public enum DrawingViews {
    /// Call once, before the app starts.
    @MainActor public static func register() {
        Views.register(.drawing) { DrawingContent(node: $0) }
    }
}

@MainActor
private final class DrawingContent: NSObject, ViewContent, PKCanvasViewDelegate {
    let view: UIView
    var ratio: CGFloat? { 1 }

    private weak var node: Node?
    private let canvas = PKCanvasView()
    private var shownData: Data?
    private var usingTool = false
    private var applying = false
    private var paused = true

    init(node: Node) {
        self.node = node
        view = canvas
        super.init()
        canvas.delegate = self
        canvas.drawingPolicy = .anyInput
        canvas.backgroundColor = .systemBackground
    }

    func show() {
        guard let node else { return }
        canvas.accessibilityLabel = node.props.title
        let data = node.props.drawing ?? Data()
        guard !usingTool, data != shownData else { return }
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
        usingTool = false
    }

    func resume() {
        paused = false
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
        guard !paused, let node else { return }
        let data = canvas.drawing.dataRepresentation()
        guard data != shownData else { return }
        guard data.count <= maxDrawingBytes else {
            rejectStroke()
            return
        }
        shownData = data
        node.drawingRevision += 1
        node.props.drawing = data
        node.send(.drawn(node.id, data, revision: node.drawingRevision))
    }

    /// A drawing over the wire's limit cannot be sent; undo the stroke and
    /// say so, instead of showing what the app will never hear of.
    private func rejectStroke() {
        applying = true
        canvas.drawing = shownData.flatMap { try? PKDrawing(data: $0) } ?? PKDrawing()
        applying = false
        guard let node else { return }
        var top = node.controller
        while let presented = top?.presentedViewController { top = presented }
        guard let top, !(top is UIAlertController) else { return }
        let alert = UIAlertController(
            title: Words.drawingTooLarge,
            message: Words.drawingTooLargeDetail,
            preferredStyle: .alert
        )
        alert.addAction(UIAlertAction(title: Words.ok, style: .default))
        top.present(alert, animated: true)
    }
}
