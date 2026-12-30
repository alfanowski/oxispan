import Oxispan

/// `SeatingPlan`: free seats are outlines, taken ones are full, the chosen one has the app's colour.
final class SeatingPlanView: UIView, SeatingPlanDrawing {
    private let report: (SeatingPlanEvent) -> Void
    private var plan = SeatingPlan(seats: [], columns: 0, chosen: nil)
    private var shape: NSLayoutConstraint?

    init(report: @escaping @MainActor (SeatingPlanEvent) -> Void) {
        self.report = report
        super.init(frame: .zero)
        backgroundColor = .clear
        contentMode = .redraw
        addGestureRecognizer(UITapGestureRecognizer(target: self, action: #selector(tapped)))
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError() }

    func show(_ data: SeatingPlan) {
        plan = data
        let height = CGFloat(SeatingPlanGeometry.height(seats: data.seats.count, columns: data.columns))
        if shape?.multiplier != height {
            shape?.isActive = false
            shape = heightAnchor.constraint(equalTo: widthAnchor, multiplier: height)
            // The cell measures itself with a height of its own for a moment.
            shape?.priority = .required - 1
            shape?.isActive = true
        }
        setNeedsDisplay()
    }

    override func tintColorDidChange() {
        super.tintColorDidChange()
        setNeedsDisplay()
    }

    override func draw(_: CGRect) {
        for (index, seat) in plan.seats.enumerated() {
            let frame = frame(of: index)
            let outline = UIBezierPath(roundedRect: frame, cornerRadius: frame.width / 4)
            if index == plan.chosen {
                tintColor.setFill()
                outline.fill()
            } else if seat.taken {
                UIColor.systemFill.setFill()
                outline.fill()
            } else {
                UIColor.secondaryLabel.setStroke()
                outline.stroke()
            }
        }
    }

    private func frame(of seat: Int) -> CGRect {
        let place = SeatingPlanGeometry.place(seat: seat, columns: plan.columns)
        return CGRect(x: place.left, y: place.top, width: place.side, height: place.side)
            .applying(CGAffineTransform(scaleX: bounds.width, y: bounds.width))
    }

    @objc private func tapped(_ gesture: UITapGestureRecognizer) {
        guard bounds.width > 0 else { return }
        let finger = gesture.location(in: self)
        choose(SeatingPlanGeometry.touched(
            left: finger.x / bounds.width, top: finger.y / bounds.width,
            seats: plan.seats.count, columns: plan.columns
        ))
    }

    private func choose(_ seat: Int) {
        guard plan.seats.indices.contains(seat), !plan.seats[seat].taken else { return }
        UISelectionFeedbackGenerator().selectionChanged()
        report(.chosen(seat: seat))
    }

    var partCount: Int { plan.seats.count }

    func part(at index: Int) -> Part {
        let seat = plan.seats[index]
        var part = Part(
            label: seat.name, value: seat.taken ? "Taken" : "Free",
            frame: frame(of: index), isChosen: index == plan.chosen
        )
        if !seat.taken { part.activate = { [weak self] in self?.choose(index) } }
        return part
    }
}
