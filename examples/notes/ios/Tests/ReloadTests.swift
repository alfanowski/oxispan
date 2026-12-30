import XCTest

/// A save shows on the app as it runs, driven from the person's side of the UI test.
/// `tools/reload-ios` starts the test and the tool; without its variable the test is skipped.
final class ReloadTests: XCTestCase {
    private var app: XCUIApplication!
    private var source: URL!
    private var original: String?

    private static let oldPage = #"page("New note")"#
    private static let newPage = #"page("Draft note")"#
    private static let oldTitle = "New note"
    private static let newTitle = "Draft note"
    private static let draft = "Half a thought"
    private static let more = "More"

    @MainActor
    override func setUp() async throws {
        continueAfterFailure = false
        executionTimeAllowance = 600
        app = XCUIApplication()
        source = URL(fileURLWithPath: #filePath)
            .deletingLastPathComponent()
            .deletingLastPathComponent()
            .deletingLastPathComponent()
            .appendingPathComponent("src/pages.rs")
    }

    @MainActor
    override func tearDown() async throws {
        if let original {
            try? original.write(to: source, atomically: true, encoding: .utf8)
        }
    }

    /// Each failure returns: `continueAfterFailure` does not stop an `async` test, and after a failure
    /// Xcode sends no more taps, so what follows would only wait for things that cannot happen.
    @MainActor
    func testASaveReloadsTheApp() async throws {
        guard let directoryPath = ProcessInfo.processInfo.environment["OXISPAN_RELOAD"], !directoryPath.isEmpty else {
            throw XCTSkip("set OXISPAN_RELOAD by running tools/reload-ios")
        }
        let directory = URL(fileURLWithPath: directoryPath, isDirectory: true)
        let original = try String(contentsOf: source, encoding: .utf8)
        self.original = original
        let changed = original.replacingOccurrences(of: Self.oldPage, with: Self.newPage)
        guard changed != original else {
            XCTFail(failed("source", "\(Self.oldPage) is not in \(source.path)"))
            return
        }
        try "ready".write(to: directory.appendingPathComponent("ready"), atomically: true, encoding: .utf8)

        guard waitForApp(startedIn: directory.appendingPathComponent("tool.log")) else { return }
        guard waitFor(
            "notes",
            "the notes list to load with Add enabled",
            condition: { self.app.staticTexts["Shopping list"].exists && self.app.buttons["Add"].isEnabled }
        ) else { return }

        app.buttons["Add"].tap()
        let field = app.textFields["Name"]
        guard waitFor(
            "sheet",
            "the New note field after tapping Add",
            condition: { field.exists && self.app.navigationBars[Self.oldTitle].exists }
        ) else { return }
        field.tap()
        field.typeText(Self.draft)
        guard waitFor("draft", "the draft in the field", condition: { field.value as? String == Self.draft }) else {
            return
        }
        // The core answers what was typed, so Save comes on a moment after the text.
        guard waitFor("draft", "Save to be enabled with the draft", condition: { self.app.buttons["Save"].isEnabled })
        else { return }

        try changed.write(to: source, atomically: true, encoding: .utf8)
        let saved = ProcessInfo.processInfo.systemUptime
        guard waitFor(
            "reload",
            "the new title after changing the source",
            condition: { self.app.navigationBars[Self.newTitle].exists }
        ) else { return }
        let observed = ProcessInfo.processInfo.systemUptime
        guard field.value as? String == Self.draft else {
            XCTFail(failed("reload", "the draft was lost when the new title appeared"))
            return
        }
        try String(format: "%.3f", observed - saved).write(
            to: directory.appendingPathComponent("reload-seconds"),
            atomically: true,
            encoding: .utf8
        )

        try (changed + "\nfn broken( {{\n").write(to: source, atomically: true, encoding: .utf8)
        guard waitForLog(
            "broken build",
            "the tool's log to say the build failed",
            at: directory.appendingPathComponent("tool.log"),
            needle: "build failed"
        ) else { return }

        app.buttons["Save"].tap()
        guard waitFor("save", "the sheet to close after saving", condition: { !field.exists }) else { return }
        guard waitFor(
            "save",
            "the saved note in the list while the build is broken",
            condition: { self.app.staticTexts[Self.draft].exists && self.app.staticTexts["Shopping list"].exists }
        ) else { return }

        app.buttons["Add"].tap()
        guard waitFor("mend", "the Name field on a new sheet", condition: { field.exists }) else { return }
        field.tap()
        field.typeText(Self.more)
        guard waitFor("mend", "More in the field", condition: { field.value as? String == Self.more }) else {
            return
        }

        try original.write(to: source, atomically: true, encoding: .utf8)
        guard waitFor(
            "mend",
            "the old title after mending the source",
            condition: { self.app.navigationBars[Self.oldTitle].exists }
        ) else { return }
        XCTAssertEqual(
            field.value as? String,
            Self.more,
            failed("mend", "the draft was lost when the old title came back")
        )
        XCTAssertFalse(
            app.navigationBars[Self.newTitle].exists,
            failed("mend", "the new title is still on the screen")
        )
    }

    /// The tool starts the app, and its log says when that app has joined it. The runner may hear late
    /// that the app runs: `activate` then opens another copy, which has to know where the tool is too.
    @MainActor
    private func waitForApp(startedIn log: URL) -> Bool {
        guard waitForLog("app", "the app the tool started to join it", at: log, needle: "core ready", timeout: 240)
        else { return false }
        let said = (try? String(contentsOf: log, encoding: .utf8)) ?? ""
        guard let found = said.firstMatch(of: /listening on 127\.0\.0\.1:([0-9]+) secret ([0-9a-f]{64})/) else {
            XCTFail("step app: \(log.path) does not say where the tool listens")
            return false
        }
        app.launchEnvironment["OXISPAN_DEV"] = "\(found.1):\(found.2)"
        app.activate()
        return true
    }

    @MainActor
    private func waitFor(
        _ step: String,
        _ what: String,
        timeout: TimeInterval = 180,
        condition: () -> Bool
    ) -> Bool {
        let deadline = Date().addingTimeInterval(timeout)
        while Date() < deadline {
            if condition() { return true }
            Thread.sleep(forTimeInterval: 0.1)
        }
        XCTFail(failed(step, "waited \(Int(timeout)) s for \(what)"))
        return false
    }

    @MainActor
    private func waitForLog(
        _ step: String,
        _ what: String,
        at url: URL,
        needle: String,
        timeout: TimeInterval = 180
    ) -> Bool {
        let deadline = Date().addingTimeInterval(timeout)
        while Date() < deadline {
            let text = (try? Data(contentsOf: url)).map { String(decoding: $0, as: UTF8.self) } ?? ""
            if text.contains(needle) { return true }
            Thread.sleep(forTimeInterval: 0.1)
        }
        let text = (try? Data(contentsOf: url)).map { String(decoding: $0, as: UTF8.self) } ?? "cannot read \(url.path)"
        XCTFail(failed(step, "waited \(Int(timeout)) s for \(what) in \(url.path); last log:\n\(text.suffix(2000))"))
        return false
    }

    @MainActor
    private func failed(_ step: String, _ what: String) -> String {
        "step \(step): \(what); the screen showed \(screen())"
    }

    @MainActor
    private func screen() -> String {
        var parts: [String] = []
        let bars = app.navigationBars.allElementsBoundByIndex.map(\.identifier).filter { !$0.isEmpty }
        if !bars.isEmpty { parts.append("navigation bars [\(bars.joined(separator: ", "))]") }
        let texts = app.staticTexts.allElementsBoundByIndex.map(\.label).filter { !$0.isEmpty }
        if !texts.isEmpty { parts.append("texts [\(texts.joined(separator: " | "))]") }
        let fields = app.textFields.allElementsBoundByIndex.map { field in
            "\(field.identifier)=\(field.value as? String ?? "")"
        }
        if !fields.isEmpty { parts.append("fields [\(fields.joined(separator: " | "))]") }
        let buttons = app.buttons.allElementsBoundByIndex.map(\.label).filter { !$0.isEmpty }
        if !buttons.isEmpty { parts.append("buttons [\(buttons.joined(separator: " | "))]") }
        return parts.isEmpty ? "nothing readable (\(app.debugDescription))" : parts.joined(separator: "; ")
    }
}
