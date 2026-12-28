import Accessibility
import CFerruxChart
import Ferrux
import UIKit

/// `Chart`: a line, its axes, and the value under a finger.
///
/// One finger reads the values, two choose how much of them to see. The axes are drawn, the line
/// and the reading are layers: reading moves the last ones only.
public final class ChartView: UIView, ChartDrawing {
    private let report: @MainActor (ChartEvent) -> Void
    private var chart: Chart?
    /// What part of the data is on the screen.
    private var visible = ChartSpan(low: 0, high: 1)
    /// The point under the finger.
    private var reading: Int?

    private let canvas = CALayer()
    private let line = CAShapeLayer()
    private let rule = CALayer()
    private let dot = CALayer()
    private let words = UILabel()
    private let haptics = UISelectionFeedbackGenerator()

    /// Where the values are, inside the axes.
    private var plot = CGRect.zero
    private var across = Ticks()
    private var up = Ticks()
    /// Kept between frames, so that a gesture allocates no numbers.
    private var points: [Double] = []
    /// Where the fingers of a pinch were.
    private var fingers = CGFloat.zero

    public init(report: @escaping @MainActor (ChartEvent) -> Void) {
        self.report = report
        super.init(frame: .zero)
        backgroundColor = .clear
        contentMode = .redraw

        canvas.masksToBounds = true
        layer.addSublayer(canvas)
        for part in [rule, line, dot] { canvas.addSublayer(part) }
        line.fillColor = nil
        line.lineWidth = Look.line
        line.lineJoin = .round
        line.lineCap = .round
        dot.bounds.size = CGSize(width: Look.dot * 2, height: Look.dot * 2)
        dot.cornerRadius = Look.dot
        words.adjustsFontForContentSizeCategory = true
        words.font = .preferredFont(forTextStyle: .subheadline)
        addSubview(words)

        let scrub = UIPanGestureRecognizer(target: self, action: #selector(scrub))
        scrub.maximumNumberOfTouches = 1
        scrub.delegate = self
        addGestureRecognizer(scrub)
        addGestureRecognizer(UIPinchGestureRecognizer(target: self, action: #selector(pinch)))

        let height = heightAnchor.constraint(equalTo: widthAnchor, multiplier: Look.shape)
        height.priority = .defaultHigh
        NSLayoutConstraint.activate([height, heightAnchor.constraint(lessThanOrEqualToConstant: Look.tallest)])
        registerForTraitChanges(
            [UITraitPreferredContentSizeCategory.self, UITraitUserInterfaceStyle.self, UITraitAccessibilityContrast.self]
        ) { (view: ChartView, _: UITraitCollection) in view.setNeedsLayout() }
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError() }

    public func show(_ data: Chart) {
        let all = ChartGeometry.whole(xs: data.xs)
        let before = chart.map { ChartGeometry.whole(xs: $0.xs) }
        // Whoever saw everything still does. Whoever had chosen a part keeps it.
        if let before, before.low < visible.low || visible.high < before.high {
            visible = ChartGeometry.visible(xs: data.xs, low: visible.low, high: visible.high, at: 0.5, shift: 0, zoom: 1)
        } else {
            visible = all
        }
        if let point = reading, point >= data.xs.count { reading = nil }
        chart = data
        setNeedsLayout()
    }

    override public func tintColorDidChange() {
        super.tintColorDidChange()
        setNeedsLayout()
    }

    // MARK: Drawing

    override public func layoutSubviews() {
        super.layoutSubviews()
        guard let chart else { return }
        let font = Look.labels
        let top = words.font.lineHeight + Look.gap
        let height = max(bounds.height - top - font.lineHeight - Look.gap, 0)

        up.write(room: height, each: font.lineHeight * 3) { ChartGeometry.ticks(low: chart.bottom, high: chart.top, round: &$0) }
        up.labels = up.values.map(Self.number)
        let side = up.labels.map { $0.size(withAttributes: [.font: font]).width }.max() ?? 0
        plot = CGRect(x: 0, y: top, width: max(bounds.width - side - Look.gap, 0), height: height)

        across.write(room: plot.width, each: font.pointSize * 7) {
            chart.days
                ? ChartGeometry.dates(low: visible.low, high: visible.high, round: &$0)
                : ChartGeometry.ticks(low: visible.low, high: visible.high, round: &$0)
        }
        across.labels = chart.days ? Self.dates(across.values) : across.values.map(Self.number)

        still {
            // Taller than the plot, or the highest and the lowest value would lose half a line.
            canvas.frame = plot.insetBy(dx: 0, dy: -Look.dot)
            line.strokeColor = tintColor.cgColor
            line.path = path(of: chart)
            dot.backgroundColor = tintColor.cgColor
            rule.backgroundColor = UIColor.separator.resolvedColor(with: traitCollection).cgColor
            showReading()
        }
        setNeedsDisplay()
    }

    private func path(of chart: Chart) -> CGPath? {
        let numbers = 8 * Int((plot.width * traitCollection.displayScale).rounded(.up)) + 4
        if points.count != numbers { points = Array(repeating: 0, count: numbers) }
        let count = ChartGeometry.trace(
            xs: chart.xs, ys: chart.ys, low: visible.low, high: visible.high,
            bottom: chart.bottom, top: chart.top, points: &points
        )
        guard count > 0 else { return nil }
        let path = CGMutablePath()
        path.move(to: onCanvas(points[0], points[1]))
        // A single value is a dot: a line that goes nowhere, with round ends.
        for index in count == 1 ? 0..<1 : 1..<count {
            path.addLine(to: onCanvas(points[2 * index], points[2 * index + 1]))
        }
        return path
    }

    /// The point of the canvas at `x` across and `y` up, both from 0 to 1.
    private func onCanvas(_ x: Double, _ y: Double) -> CGPoint {
        CGPoint(x: x * plot.width, y: (1 - y) * plot.height + Look.dot)
    }

    private func place(of point: Int, in chart: Chart) -> CGPoint {
        onCanvas(
            ChartGeometry.place(value: chart.xs[point], low: visible.low, high: visible.high),
            ChartGeometry.place(value: chart.ys[point], low: chart.bottom, high: chart.top)
        )
    }

    override public func draw(_: CGRect) {
        guard let chart, let context = UIGraphicsGetCurrentContext() else { return }
        let font = Look.labels
        let ink: [NSAttributedString.Key: Any] = [.font: font, .foregroundColor: UIColor.secondaryLabel]
        context.setStrokeColor(UIColor.separator.cgColor)
        context.setLineWidth(1 / traitCollection.displayScale)

        for (value, label) in zip(up.values, up.labels) {
            let y = plot.maxY - ChartGeometry.place(value: value, low: chart.bottom, high: chart.top) * plot.height
            context.strokeLineSegments(between: [CGPoint(x: plot.minX, y: y), CGPoint(x: plot.maxX, y: y)])
            label.draw(at: CGPoint(x: plot.maxX + Look.gap, y: y - font.lineHeight / 2), withAttributes: ink)
        }
        for (value, label) in zip(across.values, across.labels) {
            let middle = ChartGeometry.place(value: value, low: visible.low, high: visible.high) * plot.width
            let width = label.size(withAttributes: ink).width
            let x = max(0, min(middle - width / 2, bounds.width - width))
            label.draw(at: CGPoint(x: x, y: plot.maxY + Look.gap), withAttributes: ink)
        }
    }

    /// Changes layers without the animation they would have by themselves.
    private func still(_ change: () -> Void) {
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        change()
        CATransaction.commit()
    }

    // MARK: Reading

    private func showReading() {
        (rule.isHidden, dot.isHidden, words.isHidden) = (reading == nil, reading == nil, reading == nil)
        guard let chart, let point = reading else { return }
        let place = place(of: point, in: chart)
        dot.position = place
        rule.frame = CGRect(x: place.x - 0.5, y: 0, width: 1, height: canvas.bounds.height)
        words.text = "\(amount(point, in: chart)) · \(position(point, in: chart, spoken: false))"
        let size = words.sizeThatFits(bounds.size)
        let x = max(0, min(place.x - size.width / 2, bounds.width - size.width))
        words.frame = CGRect(origin: CGPoint(x: x, y: 0), size: size)
    }

    @objc private func scrub(_ gesture: UIPanGestureRecognizer) {
        guard let chart, !chart.xs.isEmpty, plot.width > 0 else { return }
        switch gesture.state {
        case .began, .changed:
            let place = max(0, min((gesture.location(in: self).x - plot.minX) / plot.width, 1))
            let x = ChartGeometry.value(place: place, low: visible.low, high: visible.high)
            let point = ChartGeometry.nearest(xs: chart.xs, x: x)
            guard point != reading else { return }
            if reading != nil { haptics.selectionChanged() }
            haptics.prepare()
            reading = point
        case .ended:
            if let reading { report(.read(point: reading)) }
            reading = nil
        default:
            reading = nil
        }
        still(showReading)
    }

    @objc private func pinch(_ gesture: UIPinchGestureRecognizer) {
        // With a finger lifted, the middle of the pinch would jump to the other one.
        guard let chart, plot.width > 0, gesture.numberOfTouches == 2 else { return }
        let now = (gesture.location(in: self).x - plot.minX) / plot.width
        if gesture.state == .began { fingers = now }
        visible = ChartGeometry.visible(
            xs: chart.xs, low: visible.low, high: visible.high,
            at: fingers, shift: now - fingers, zoom: gesture.scale
        )
        (fingers, gesture.scale) = (now, 1)
        setNeedsLayout()
    }

    // MARK: Words

    nonisolated private static func number(_ value: Double) -> String {
        value.formatted(.number.precision(.significantDigits(1...12)))
    }

    /// A day as the chart counts them: whole, so the same wherever the user is.
    nonisolated private static func date(_ day: Double, _ style: Date.FormatStyle) -> String {
        var style = style
        style.timeZone = .gmt
        return Date(timeIntervalSince1970: day * 86_400).formatted(style)
    }

    /// No more than what changes from a tick to the next.
    private static func dates(_ days: [Double]) -> [String] {
        let distance = days.count > 1 ? days[1] - days[0] : 0
        let style: Date.FormatStyle = switch distance {
        case 365...: .dateTime.year()
        case 28...: .dateTime.month(.abbreviated).year(.twoDigits)
        default: .dateTime.day().month(.abbreviated)
        }
        return days.map { date($0, style) }
    }

    private func amount(_ point: Int, in chart: Chart) -> String {
        [Self.number(chart.ys[point]), chart.unit].compactMap(\.self).joined(separator: " ")
    }

    private func position(_ point: Int, in chart: Chart, spoken: Bool) -> String {
        let x = chart.xs[point]
        if chart.days { return Self.date(x, .dateTime.day().month(spoken ? .wide : .abbreviated).year()) }
        return [spoken ? chart.across : nil, Self.number(x)].compactMap(\.self).joined(separator: " ")
    }

    // MARK: Read aloud

    public var partCount: Int { chart?.xs.count ?? 0 }

    public func part(at index: Int) -> Part {
        guard let chart else { preconditionFailure("a chart with parts has been shown") }
        let place = canvas.convert(place(of: index, in: chart), to: layer)
        return Part(
            label: amount(index, in: chart),
            value: position(index, in: chart, spoken: true),
            frame: CGRect(origin: place, size: .zero).insetBy(dx: -Look.dot, dy: -Look.dot)
        )
    }

    /// The two value descriptions, apart so they can be called off the main thread.
    nonisolated static func valueDescriptions(
        days: Bool, unit: String?
    ) -> (x: @Sendable (Double) -> String, y: @Sendable (Double) -> String) {
        (
            { @Sendable value in
                days ? Self.date(value, .dateTime.day().month(.wide).year()) : Self.number(value)
            },
            { @Sendable value in
                [Self.number(value), unit].compactMap(\.self).joined(separator: " ")
            }
        )
    }

    /// All the data, whatever part of it is on the screen.
    public var audioGraph: AXChartDescriptor? {
        guard let chart, !chart.xs.isEmpty else { return nil }
        let all = ChartGeometry.whole(xs: chart.xs)
        let unit = chart.unit
        let descriptions = Self.valueDescriptions(days: chart.days, unit: unit)
        // Accessibility may ask for these descriptions off the main thread.
        let xAxis = AXNumericDataAxisDescriptor(
            title: chart.across ?? "", range: all.low...all.high, gridlinePositions: across.values,
            valueDescriptionProvider: descriptions.x
        )
        let yAxis = AXNumericDataAxisDescriptor(
            title: unit ?? "", range: chart.bottom...chart.top, gridlinePositions: up.values,
            valueDescriptionProvider: descriptions.y
        )
        let series = AXDataSeriesDescriptor(
            name: unit ?? "", isContinuous: true,
            dataPoints: zip(chart.xs, chart.ys).map { AXDataPoint(x: $0, y: $1) }
        )
        return AXChartDescriptor(title: nil, summary: nil, xAxis: xAxis, yAxis: yAxis, additionalAxes: [], series: [series])
    }
}

extension ChartView: UIGestureRecognizerDelegate {
    /// A finger that goes up or down is scrolling the page.
    override public func gestureRecognizerShouldBegin(_ gesture: UIGestureRecognizer) -> Bool {
        guard let pan = gesture as? UIPanGestureRecognizer else { return true }
        let speed = pan.velocity(in: self)
        return abs(speed.x) > abs(speed.y)
    }
}

/// The marks of one axis.
private struct Ticks {
    private var buffer: [Double] = []
    private var count = 0
    var labels: [String] = []

    var values: [Double] { Array(buffer.prefix(count)) }

    /// Asks for as many as there is `room` for, when `each` takes this much. At least two: one
    /// says nothing about distance.
    mutating func write(room: CGFloat, each: CGFloat, _ write: (inout [Double]) -> Int) {
        let most = max(2, Int(room / each))
        if buffer.count != most { buffer = Array(repeating: 0, count: most) }
        count = write(&buffer)
    }
}

/// The few measures of the drawing, in points.
@MainActor
private enum Look {
    static let line: CGFloat = 2
    static let dot: CGFloat = 5
    static let gap: CGFloat = 6
    /// Height for each point of width, up to the tallest.
    static let shape: CGFloat = 0.6
    static let tallest: CGFloat = 320
    static var labels: UIFont { .preferredFont(forTextStyle: .caption1) }
}
