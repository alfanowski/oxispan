import XCTest
@testable import Theatre

final class ChartViewTests: XCTestCase {
    func testValueDescriptionsAreCalledOffTheMainThread() async {
        let result = await Task.detached { () -> (onMain: Bool, number: String, labelled: String, day: String) in
            let numbers = ChartView.valueDescriptions(days: false, unit: "words")
            let days = ChartView.valueDescriptions(days: true, unit: nil)
            return (pthread_main_np() != 0, numbers.x(3.25), numbers.y(3.25), days.x(0))
        }.value
        XCTAssertFalse(result.onMain)
        let number = 3.25.formatted(.number.precision(.significantDigits(1...12)))
        XCTAssertEqual(result.number, number)
        XCTAssertEqual(result.labelled, "\(number) words")
        XCTAssertFalse(result.day.isEmpty)
    }
}
