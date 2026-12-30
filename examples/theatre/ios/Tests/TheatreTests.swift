import XCTest

final class TheatreTests: XCTestCase {
    @MainActor private lazy var app = XCUIApplication()
    /// For a slow machine. A wait ends as soon as what it waits for is there.
    private let patience: TimeInterval = 30

    @MainActor
    override func setUp() async throws {
        continueAfterFailure = false
        app.launch()
    }

    @MainActor
    func testReservingASeat() {
        let seat = app.buttons["A3"]
        XCTAssert(seat.waitForExistence(timeout: patience))
        XCTAssertEqual(seat.value as? String, "Free")
        XCTAssertFalse(app.buttons["Reserve"].isEnabled)

        seat.tap()
        XCTAssert(app.staticTexts["Seat A3."].waitForExistence(timeout: patience))
        XCTAssert(seat.isSelected)

        app.buttons["Reserve"].tap()
        XCTAssert(app.staticTexts["A3"].waitForExistence(timeout: patience), "a taken seat cannot be chosen")
        XCTAssertEqual(app.staticTexts["A3"].value as? String, "Taken")
        XCTAssert(app.staticTexts["Choose a free seat."].exists)
    }

    @MainActor
    func testATakenSeatStaysAsItIs() {
        let seat = app.staticTexts["A1"]
        XCTAssert(seat.waitForExistence(timeout: patience))
        seat.tap()
        XCTAssert(app.staticTexts["Choose a free seat."].exists)
    }
}
