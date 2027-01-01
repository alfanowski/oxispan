import XCTest
@testable import Oxispan

@MainActor
final class KeptTests: XCTestCase {
    func testRestorationActivityCarriesTheBytesAndIsNotForHandoff() {
        let bytes = Data([1, 2, 3])
        let activity = Scene.restorationActivity(bytes)
        XCTAssertEqual(Scene.keptBytes(of: activity), bytes)
        XCTAssertFalse(activity.isEligibleForHandoff)
    }

    func testANilSaveKeepsTheScenesPreviousActivity() {
        let previous = Scene.restorationActivity(Data([1, 2, 3]))
        let kept = Scene.restorationActivity(saved: nil, keeping: previous)
        XCTAssertTrue(kept === previous)
        XCTAssertEqual(Scene.keptBytes(of: kept), Data([1, 2, 3]))
    }

    func testASavedActivityReplacesThePreviousOne() {
        let previous = Scene.restorationActivity(Data([1, 2, 3]))
        let saved = Data([4, 5])
        let kept = Scene.restorationActivity(saved: saved, keeping: previous)
        XCTAssertFalse(kept === previous)
        XCTAssertEqual(Scene.keptBytes(of: kept), saved)
    }

    func testAnActivityWithoutKeptBytesReadsNil() {
        XCTAssertNil(Scene.keptBytes(of: nil))
        XCTAssertNil(Scene.keptBytes(of: NSUserActivity(activityType: "other")))
        let activity = NSUserActivity(activityType: "other")
        activity.userInfo = ["kept": "not data"]
        XCTAssertNil(Scene.keptBytes(of: activity))
    }
}
