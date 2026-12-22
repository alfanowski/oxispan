import XCTest

final class TheatreTests: XCTestCase {
    @MainActor private lazy var app = XCUIApplication()

    @MainActor
    override func setUp() async throws {
        continueAfterFailure = false
        app.launch()
    }

    @MainActor
    func testReservingASeat() {
        let seat = app.buttons["A3"]
        XCTAssert(seat.waitForExistence(timeout: 5))
        XCTAssertEqual(seat.value as? String, "Free")
        XCTAssertFalse(app.buttons["Reserve"].isEnabled)

        seat.tap()
        XCTAssert(app.staticTexts["Seat A3."].waitForExistence(timeout: 5))
        XCTAssert(seat.isSelected)

        app.buttons["Reserve"].tap()
        XCTAssert(app.staticTexts["A3"].waitForExistence(timeout: 5), "a taken seat cannot be chosen")
        XCTAssertEqual(app.staticTexts["A3"].value as? String, "Taken")
        XCTAssert(app.staticTexts["Choose a free seat."].exists)
    }

    @MainActor
    func testATakenSeatStaysAsItIs() {
        let seat = app.staticTexts["A1"]
        XCTAssert(seat.waitForExistence(timeout: 5))
        seat.tap()
        XCTAssert(app.staticTexts["Choose a free seat."].exists)
    }
}
