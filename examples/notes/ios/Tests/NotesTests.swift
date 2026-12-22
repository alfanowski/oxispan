import XCTest

/// The app as a person uses it, from the finger to Rust and back.
final class NotesTests: XCTestCase {
    private var app: XCUIApplication!

    @MainActor
    override func setUp() async throws {
        continueAfterFailure = false
        app = XCUIApplication()
        app.launch()
        XCTAssert(app.staticTexts["Shopping list"].waitForExistence(timeout: 10))
    }

    @MainActor
    func testBackSwipe() {
        keep("Notes")
        app.staticTexts["Packing"].tap()
        XCTAssert(app.staticTexts["Length"].waitForExistence(timeout: 5))
        keep("Note")

        // Abandoned half way: still here, and the page still answers.
        swipeBack(to: 0.25, velocity: .slow)
        XCTAssert(app.staticTexts["Length"].isHittable)

        swipeBack(to: 0.95, velocity: .fast)
        XCTAssert(app.staticTexts["Shopping list"].waitForExistence(timeout: 5))

        // The core followed: the same page opens again, and once.
        app.staticTexts["Packing"].tap()
        XCTAssert(app.staticTexts["Length"].waitForExistence(timeout: 5))
        app.navigationBars.buttons.element(boundBy: 0).tap()
        XCTAssert(app.staticTexts["Shopping list"].waitForExistence(timeout: 5))
    }

    @MainActor
    func testAddingANote() {
        app.buttons["Add"].tap()
        let field = app.textFields["Name"]
        XCTAssert(field.waitForExistence(timeout: 5))
        XCTAssertFalse(app.buttons["Save"].isEnabled)

        // Dismissed by hand, it can be opened again, and starts empty.
        field.tap()
        field.typeText("Forgotten")
        app.navigationBars["New note"].swipeDown(velocity: .fast)
        XCTAssert(field.waitForNonExistence(timeout: 5))
        app.buttons["Add"].tap()
        XCTAssert(field.waitForExistence(timeout: 5))
        XCTAssertEqual(field.value as? String, "Name")

        field.tap()
        field.typeText("Letter to Ada, typed quickly")
        XCTAssertEqual(field.value as? String, "Letter to Ada, typed quickly")
        XCTAssert(app.buttons["Save"].isEnabled)
        keep("New note")
        app.buttons["Save"].tap()
        XCTAssert(field.waitForNonExistence(timeout: 5))
        XCTAssert(app.staticTexts["Letter to Ada, typed quickly"].waitForExistence(timeout: 5))
    }

    @MainActor
    func testDeletingANote() {
        app.staticTexts["Packing"].tap()
        app.buttons["More"].tap()
        app.buttons["Delete"].tap()
        XCTAssert(app.staticTexts["Delete this note?"].waitForExistence(timeout: 5))
        keep("Delete")
        app.buttons["Delete"].firstMatch.tap()
        XCTAssert(app.staticTexts["Shopping list"].waitForExistence(timeout: 5))
        XCTAssertFalse(app.staticTexts["Packing"].exists)
    }

    @MainActor
    func testSettings() {
        app.tabBars.buttons["Settings"].tap()
        XCTAssert(app.staticTexts["Every day at 09:30."].waitForExistence(timeout: 5))
        keep("Settings")
        app.switches["Remind me to write"].switches.firstMatch.tap()
        XCTAssert(app.staticTexts["You will not be reminded."].waitForExistence(timeout: 5))

        app.buttons["Template"].tap()
        app.buttons["Checklist"].tap()
        app.sliders["Goal"].adjust(toNormalizedSliderPosition: 1)
        XCTAssert(app.staticTexts["A checklist, with a goal of 1000 words."].waitForExistence(timeout: 5))

        app.staticTexts["Delete all notes"].tap()
        XCTAssert(app.staticTexts["Delete all notes?"].waitForExistence(timeout: 5))
        app.buttons["Delete all notes"].firstMatch.tap()
        app.tabBars.buttons["Notes"].tap()
        XCTAssert(app.staticTexts["No notes yet"].waitForExistence(timeout: 5))
        keep("Empty")
        app.buttons["Add a note"].tap()
        XCTAssert(app.textFields["Name"].waitForExistence(timeout: 5))
    }

    @MainActor
    private func swipeBack(to end: Double, velocity: XCUIGestureVelocity) {
        let edge = app.coordinate(withNormalizedOffset: CGVector(dx: 0.01, dy: 0.5))
        edge.press(
            forDuration: 0.05, thenDragTo: app.coordinate(withNormalizedOffset: CGVector(dx: end, dy: 0.5)),
            withVelocity: velocity, thenHoldForDuration: velocity == .slow ? 0.3 : 0
        )
    }

    @MainActor
    private func keep(_ name: String) {
        let picture = XCTAttachment(screenshot: app.screenshot())
        picture.name = name
        picture.lifetime = .keepAlways
        add(picture)
    }
}
