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

    func testAnActivityWithoutKeptBytesReadsNil() {
        XCTAssertNil(Scene.keptBytes(of: nil))
        XCTAssertNil(Scene.keptBytes(of: NSUserActivity(activityType: "other")))
        let activity = NSUserActivity(activityType: "other")
        activity.userInfo = ["kept": "not data"]
        XCTAssertNil(Scene.keptBytes(of: activity))
    }
}
