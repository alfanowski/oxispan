import XCTest

/// The app as a person uses it, from the finger to Rust and back.
final class NotesTests: XCTestCase {
    private var app: XCUIApplication!
    /// For a slow machine. A wait ends as soon as what it waits for is there.
    private let patience: TimeInterval = 30

    @MainActor
    override func setUp() async throws {
        continueAfterFailure = false
        app = XCUIApplication()
        app.launch()
        XCTAssert(app.staticTexts["Shopping list"].waitForExistence(timeout: patience))
    }

    @MainActor
    func testBackSwipe() {
        keep("Notes")
        app.staticTexts["Packing"].tap()
        XCTAssert(app.staticTexts["Length"].waitForExistence(timeout: patience))
        keep("Note")

        // Abandoned half way: still here, and the page still answers.
        swipeBack(to: 0.25, velocity: .slow)
        XCTAssert(becomes("hittable", app.staticTexts["Length"]), app.debugDescription)

        swipeBack(to: 0.95, velocity: .fast)
        XCTAssert(app.staticTexts["Shopping list"].waitForExistence(timeout: patience))

        // The core followed: the same page opens again, and once.
        app.staticTexts["Packing"].tap()
        XCTAssert(app.staticTexts["Length"].waitForExistence(timeout: patience))
        app.navigationBars.buttons.element(boundBy: 0).tap()
        XCTAssert(app.staticTexts["Shopping list"].waitForExistence(timeout: patience))
    }

    @MainActor
    func testSwipes() {
        var said: [String] = []
        for hold in [0.3, 1.0] {
            var popped = 0
            for _ in 0..<15 {
                app.staticTexts["Packing"].tap()
                XCTAssert(app.staticTexts["Length"].waitForExistence(timeout: patience))
                app.coordinate(withNormalizedOffset: CGVector(dx: 0.01, dy: 0.5)).press(
                    forDuration: 0.05, thenDragTo: app.coordinate(withNormalizedOffset: CGVector(dx: 0.25, dy: 0.5)),
                    withVelocity: .slow, thenHoldForDuration: hold)
                Thread.sleep(forTimeInterval: 1.5)
                if app.staticTexts["Length"].isHittable {
                    app.navigationBars.buttons.element(boundBy: 0).tap()
                } else { popped += 1 }
                XCTAssert(app.staticTexts["Shopping list"].waitForExistence(timeout: patience))
            }
            said.append("hold \(hold): popped \(popped) of 15")
        }
        XCTFail("MEASURED " + said.joined(separator: "; "))
    }

    @MainActor
    func testAddingANote() {
        app.buttons["Add"].tap()
        let field = app.textFields["Name"]
        XCTAssert(field.waitForExistence(timeout: patience))
        XCTAssertFalse(app.buttons["Save"].isEnabled)

        // Dismissed by hand, it can be opened again, and starts empty.
        field.tap()
        field.typeText("Forgotten")
        // By its bar and down the screen: `swipeDown` would stay within the bar, too short to close a sheet.
        app.navigationBars["New note"].coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.5)).press(
            forDuration: 0.05, thenDragTo: app.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.95)),
            withVelocity: .fast, thenHoldForDuration: 0
        )
        XCTAssert(field.waitForNonExistence(timeout: patience))
        app.buttons["Add"].tap()
        XCTAssert(field.waitForExistence(timeout: patience))
        XCTAssertEqual(field.value as? String, "Name")

        field.tap()
        field.typeText("Letter to Ada, typed quickly")
        XCTAssertEqual(field.value as? String, "Letter to Ada, typed quickly")
        XCTAssert(becomes("enabled", app.buttons["Save"]))
        keep("New note")
        app.buttons["Save"].tap()
        XCTAssert(field.waitForNonExistence(timeout: patience))
        XCTAssert(app.staticTexts["Letter to Ada, typed quickly"].waitForExistence(timeout: patience))
    }

    /// Closed from behind, as the system does when it wants the memory back.
    @MainActor
    func testTheDraftComesBack() {
        app.buttons["Add"].tap()
        let field = app.textFields["Name"]
        XCTAssert(field.waitForExistence(timeout: patience))
        field.tap()
        field.typeText("Half a thought")
        XCTAssert(becomes("enabled", app.buttons["Save"]))

        leave()
        app.terminate()
        XCTAssert(app.wait(for: .notRunning, timeout: patience))

        app.launch()
        XCTAssert(app.navigationBars["New note"].waitForExistence(timeout: patience), app.debugDescription)
        XCTAssertEqual(field.value as? String, "Half a thought")
        keep("Back")

        // It is the app again, not a picture of it.
        XCTAssert(becomes("enabled", app.buttons["Save"]))
        app.buttons["Save"].tap()
        XCTAssert(field.waitForNonExistence(timeout: patience))
        XCTAssert(app.staticTexts["Half a thought"].waitForExistence(timeout: patience))

        // Leaves nothing open for the next test to find.
        leave()
    }

    @MainActor
    func testDeletingANote() {
        app.staticTexts["Packing"].tap()
        app.buttons["More"].tap()
        app.buttons["Delete"].tap()
        XCTAssert(app.staticTexts["Delete this note?"].waitForExistence(timeout: patience))
        keep("Delete")
        app.buttons["Delete"].firstMatch.tap()
        XCTAssert(app.staticTexts["Shopping list"].waitForExistence(timeout: patience))
        XCTAssertFalse(app.staticTexts["Packing"].exists)
    }

    @MainActor
    func testSettings() {
        app.tabBars.buttons["Settings"].tap()
        XCTAssert(app.staticTexts["Every day at 09:30."].waitForExistence(timeout: patience))
        keep("Settings")
        app.switches["Remind me to write"].tap()
        XCTAssert(app.staticTexts["You will not be reminded."].waitForExistence(timeout: patience))

        app.buttons["Template"].tap()
        app.buttons["Checklist"].tap()
        app.sliders["Goal"].adjust(toNormalizedSliderPosition: 1)
        XCTAssert(app.staticTexts["A checklist, with a goal of 1000 words."].waitForExistence(timeout: patience))

        app.staticTexts["Delete all notes"].tap()
        XCTAssert(app.staticTexts["Delete all notes?"].waitForExistence(timeout: patience))
        app.buttons["Delete all notes"].firstMatch.tap()
        app.tabBars.buttons["Notes"].tap()
        XCTAssert(app.staticTexts["No notes yet"].waitForExistence(timeout: patience))
        keep("Empty")
        app.buttons["Add a note"].tap()
        XCTAssert(app.textFields["Name"].waitForExistence(timeout: patience))
    }

    /// Goes to the home screen and stays there. The system asks for the state on the way out, and nothing
    /// tells a test that it has: an app under test is never said to be suspended, so this waits as a person would.
    @MainActor
    private func leave() {
        XCUIDevice.shared.press(.home)
        XCTAssert(app.wait(for: .runningBackground, timeout: patience), "the app is in state \(app.state.rawValue)")
        Thread.sleep(forTimeInterval: 10)
    }

    @MainActor
    private func becomes(_ what: String, _ element: XCUIElement) -> Bool {
        let expected = XCTNSPredicateExpectation(predicate: NSPredicate(format: "\(what) == true"), object: element)
        return XCTWaiter().wait(for: [expected], timeout: patience) == .completed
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
