import XCTest
@testable import Oxispan

/// Reads the whole wire vector file: every batch decodes to the meaning printed
/// beside it, every event encodes to its bytes, and every refusal is refused by
/// the batch reader for the reason printed beside it.
final class WireVectorsTests: XCTestCase {
    func testEveryWireVectorLine() throws {
        let source = URL(
            fileURLWithPath: #filePath,
            relativeTo: URL(fileURLWithPath: FileManager.default.currentDirectoryPath)
        ).standardizedFileURL
        let repo = (1...5).reduce(source) { url, _ in url.deletingLastPathComponent() }
        let path = repo.appendingPathComponent("crates/protocol/vectors/wire.txt")
        let contents = try String(contentsOf: path, encoding: .utf8)

        var specimens: [String: [UInt8]] = [:]
        for event in eventSpecimens() {
            let meaning = show(event)
            if specimens.updateValue(try event.bytes, forKey: meaning) != nil {
                XCTFail("duplicate specimen \(meaning)")
            }
        }
        let (blank, full) = (Props(), fullProps())

        for (index, line) in contents.components(separatedBy: .newlines).enumerated() {
            if line.isEmpty || line.hasPrefix("#") { continue }
            let number = index + 1
            let parts = line.split(separator: " ", maxSplits: 2).map(String.init)
            guard parts.count == 3 else {
                XCTFail("line \(number): not a vector line")
                continue
            }
            let bytes = fromHex(parts[1], line: number)
            let meaning = parts[2]
            switch parts[0] {
            case "read":
                do {
                    let batch = try decode(bytes)
                    // On a node that says nothing yet and on one that says something else everywhere:
                    // a value that was there before cannot pass for the one that was read.
                    for start in [blank, full] {
                        XCTAssertEqual(try show(batch, from: start, line: number), meaning, "line \(number)")
                    }
                } catch {
                    XCTFail("line \(number): \(error)")
                }
            case "write":
                guard let expected = specimens.removeValue(forKey: meaning) else {
                    XCTFail("line \(number): no specimen for \(meaning)")
                    continue
                }
                XCTAssertEqual(expected, bytes, "line \(number)")
            case "refuse":
                XCTAssertThrowsError(try decode(bytes), "line \(number): \(meaning)") { error in
                    XCTAssertEqual(reason(error), meaning, "line \(number)")
                }
            default:
                XCTFail("line \(number): unknown line kind \(parts[0])")
            }
        }
        for meaning in specimens.keys.sorted() {
            XCTFail("no line for specimen \(meaning)")
        }
    }

    private func reason(_ error: Error) -> String {
        guard let error = error as? WireError else { return "\(error)" }
        switch error {
        case .version: return "Version"
        case .truncated: return "Truncated"
        case .trailingBytes: return "TrailingBytes"
        case .unknown: return "UnknownTag"
        case .overflow: return "Overflow"
        case .overlong: return "Overlong"
        case .text: return "Text"
        case .number: return "Number"
        case .moment: return "Moment"
        case .coordinate: return "Coordinate"
        case .value: return "Value"
        case .depth: return "Depth"
        }
    }

    private func decode(_ bytes: [UInt8]) throws -> Batch {
        try bytes.withUnsafeBufferPointer { try Batch($0) }
    }

    private func fromHex(_ hex: String, line: Int) -> [UInt8] {
        guard hex.count % 2 == 0 else {
            XCTFail("line \(line): odd hex")
            return []
        }
        var bytes: [UInt8] = []
        bytes.reserveCapacity(hex.count / 2)
        var at = hex.startIndex
        while at < hex.endIndex {
            let next = hex.index(at, offsetBy: 2)
            guard let byte = UInt8(hex[at..<next], radix: 16) else {
                XCTFail("line \(line): bad hex")
                return []
            }
            bytes.append(byte)
            at = next
        }
        return bytes
    }

    // MARK: Specimens

    private func text(_ label: String) -> String {
        "\(label) è \"quoted\"\nline"
    }

    private func day(_ year: Int, _ month: Int, _ day: Int) -> Day {
        Day(year: year, month: month, day: day)
    }

    private func coordinate() -> Coordinate {
        Coordinate(latitude: 45.125, longitude: 9.5)!
    }

    private func color() -> Color {
        Color(red: 18, green: 52, blue: 86)
    }

    private func file(_ label: String) -> AskFile {
        AskFile(path: text("\(label) path"), contentType: text("\(label) type"), name: text("\(label) name"))
    }

    private func place() -> AskPlace {
        AskPlace(name: text("place name"), coordinate: coordinate())
    }

    private func contact() -> AskContact {
        AskContact(
            identifier: text("contact identifier"),
            name: text("contact name"),
            phoneNumbers: [text("phone one"), text("phone two")],
            addresses: [text("address one"), text("address two")]
        )
    }

    private func credential() -> AskCredential {
        AskCredential(
            identifier: text("credential identifier"),
            name: text("credential name"),
            email: nil,
            token: text("credential token"),
            code: text("credential code")
        )
    }

    private func eventSpecimens() -> [Event] {
        let id: NodeId = 7
        let answers: [AskAnswer] = [
            .nothing,
            .files([file("first answer"), file("second answer")]),
            .files([]),
            .contact(contact()),
            .contact(AskContact(
                identifier: contact().identifier, name: contact().name, phoneNumbers: [], addresses: []
            )),
            .place(place()),
            .credential(credential()),
            .credential(AskCredential(
                identifier: credential().identifier, name: nil, email: text("someone@mail.example"),
                token: nil, code: nil
            )),
            .cancelled,
        ] + Refusal.allCases.map { .refused($0) } + [
            .file(file("one answer")),
        ]
        return [
            .activated(id),
            .textEdited(id, text("edited text"), revision: (1 << 63) + 5),
            .toggled(id, true),
            .toggled(id, false),
            .left(id),
            .selected(id, 0x8000_0003),
            .picked(id, .date(year: 2028, month: 2, day: 29)),
            .picked(id, .time(hour: 23, minute: 59)),
            .slid(id, -0.5),
            .refreshed(id),
            .spanned(id, 0.25, 0.75),
            .periodPicked(id, day(2026, 12, 31), day(2027, 1, 9)),
            .chosen(id, [2, 300, 0x8000_0004]),
            .chosen(id, []),
            .tokensEdited(id, [text("token first"), text("token second")]),
            .colorPicked(id, color()),
            .fontPicked(id, text("font family")),
            .pasted(id, text("pasted text")),
            .navigated(id, text("https://navigated.example")),
            .played(id, true),
            .played(id, false),
            .drawn(id, Data([4, 5, 6, 8]), revision: 9),
            .reported(id, 3, [
                .flag(true),
                .number(3.5),
                .text(text("reported text")),
                .numbers([4.5, -5.75]),
                .list([.number(9.25)]),
            ]),
        ] + answers.map { .answered(id, $0) }
    }

    // MARK: Printer

    private func call(_ name: String, _ fields: [(String, String)]) -> String {
        guard !fields.isEmpty else { return name }
        return name + "(" + fields.map { "\($0.0)=\($0.1)" }.joined(separator: ", ") + ")"
    }

    private func one(_ name: String, _ field: String, _ value: String) -> String {
        call(name, [(field, value)])
    }

    private func withId(_ name: String, _ id: NodeId, _ fields: [(String, String)] = []) -> String {
        call(name, [("id", "\(id)")] + fields)
    }

    private func list<T>(_ items: [T], _ show: (T) -> String) -> String {
        "[" + items.map(show).joined(separator: ", ") + "]"
    }

    private func quote(_ text: String) -> String {
        var out = "\""
        for character in text {
            switch character {
            case "\"": out += "\\\""
            case "\\": out += "\\\\"
            case "\n": out += "\\n"
            case "\r": out += "\\r"
            case "\t": out += "\\t"
            default: out.append(character)
            }
        }
        return out + "\""
    }

    private func boolean(_ value: Bool) -> String { value ? "true" : "false" }

    private func double(_ value: Double) -> String {
        let hex = String(value.bitPattern, radix: 16)
        return "x" + String(repeating: "0", count: 16 - hex.count) + hex
    }

    private func optional<T>(_ value: T?, _ show: (T) -> String) -> String {
        value.map(show) ?? "none"
    }

    /// A case name as the vector file spells it: `datePicker` becomes `DatePicker`.
    private func name<T>(_ value: T) -> String {
        let text = String(describing: value)
        return text.prefix(1).uppercased() + text.dropFirst()
    }

    private func showDate(_ date: Day) -> String {
        call("Date", [("year", "\(date.year)"), ("month", "\(date.month)"), ("day", "\(date.day)")])
    }

    private func showTime(_ time: Time) -> String {
        call("Time", [("hour", "\(time.hour)"), ("minute", "\(time.minute)")])
    }

    private func showDateTime(_ dateTime: AskDateTime) -> String {
        call("DateTime", [("date", showDate(dateTime.day)), ("time", showTime(dateTime.time))])
    }

    private func showMoment(_ moment: Moment) -> String {
        switch moment {
        case .date(let year, let month, let day):
            return showDate(Day(year: year, month: month, day: day))
        case .time(let hour, let minute):
            return showTime(Time(hour: hour, minute: minute))
        }
    }

    private func showSpan(_ from: Double, _ to: Double) -> String {
        call("Span", [("from", double(from)), ("to", double(to))])
    }

    private func showBytes(_ bytes: [UInt8]) -> String {
        list(bytes) { "\($0)" }
    }

    private func showSource(_ source: Source) -> String {
        switch source {
        case .asset(let name): return one("Asset", "name", quote(name))
        case .url(let address): return one("Url", "address", quote(address))
        }
    }

    private func showValue(_ value: WireValue) -> String {
        switch value {
        case .flag(let flag): return one("Flag", "flag", boolean(flag))
        case .number(let number): return one("Number", "number", double(number))
        case .text(let text): return one("Text", "text", quote(text))
        case .numbers(let numbers): return one("Numbers", "numbers", list(numbers, double))
        case .list(let values): return one("List", "values", list(values, showValue))
        }
    }

    private func showFile(_ file: AskFile) -> String {
        call("File", [
            ("path", quote(file.path)),
            ("content_type", quote(file.contentType)),
            ("name", quote(file.name)),
        ])
    }

    private func showContact(_ contact: AskContact) -> String {
        call("Contact", [
            ("identifier", quote(contact.identifier)),
            ("name", quote(contact.name)),
            ("phone_numbers", list(contact.phoneNumbers, quote)),
            ("addresses", list(contact.addresses, quote)),
        ])
    }

    private func showPlace(_ place: AskPlace) -> String {
        call("Place", [
            ("name", quote(place.name)),
            ("coordinate", call("Coordinate", showCoordinateFields(place.coordinate))),
        ])
    }

    private func showCredential(_ credential: AskCredential) -> String {
        call("Credential", [
            ("identifier", quote(credential.identifier)),
            ("name", optional(credential.name, quote)),
            ("email", optional(credential.email, quote)),
            ("token", optional(credential.token, quote)),
            ("code", optional(credential.code, quote)),
        ])
    }

    private func showRequest(_ request: AskRequest) -> String {
        switch request {
        case .share(let text, let address, let files):
            return call("Share", [
                ("text", optional(text, quote)),
                ("address", optional(address, quote)),
                ("files", list(files, showFile)),
            ])
        case .browse(let address): return one("Browse", "address", quote(address))
        case .pickMedia(let limit): return one("PickMedia", "limit", "\(limit)")
        case .takePhoto: return "TakePhoto"
        case .pickFile(let multiple): return one("PickFile", "multiple", boolean(multiple))
        case .scan: return "Scan"
        case .composeMail(let to, let subject, let body):
            return call("ComposeMail", [
                ("to", list(to, quote)),
                ("subject", optional(subject, quote)),
                ("body", optional(body, quote)),
            ])
        case .composeMessage(let to, let body):
            return call("ComposeMessage", [("to", list(to, quote)), ("body", optional(body, quote))])
        case .pickContact: return "PickContact"
        case .showContact(let contact): return one("ShowContact", "contact", showContact(contact))
        case .addEvent(let title, let start, let end, let notes):
            return call("AddEvent", [
                ("title", quote(title)),
                ("start", showDateTime(start)),
                ("end", showDateTime(end)),
                ("notes", optional(notes, quote)),
            ])
        case .preview(let files): return one("Preview", "files", list(files, showFile))
        case .signIn(let nonce): return one("SignIn", "nonce", quote(nonce))
        case .addPass(let file): return one("AddPass", "file", showFile(file))
        case .define(let term): return one("Define", "term", quote(term))
        case .currentLocation: return "CurrentLocation"
        case .editVideo(let file): return one("EditVideo", "file", showFile(file))
        case .showPlace(let place): return one("ShowPlace", "place", showPlace(place))
        case .lookAround(let place): return one("LookAround", "place", showPlace(place))
        }
    }

    private func showAnswer(_ answer: AskAnswer) -> String {
        switch answer {
        case .nothing: return "Nothing"
        case .files(let files): return one("Files", "files", list(files, showFile))
        case .contact(let contact): return one("Contact", "contact", showContact(contact))
        case .place(let place): return one("Place", "place", showPlace(place))
        case .credential(let credential):
            return one("Credential", "credential", showCredential(credential))
        case .cancelled: return "Cancelled"
        case .refused(let refusal): return one("Refused", "refusal", name(refusal))
        case .file(let file): return one("File", "file", showFile(file))
        }
    }

    private func showProp(_ key: PropKey, _ props: Props, revision: UInt64?) throws -> String {
        switch key {
        case .title: return one("Title", "text", quote(props.title))
        case .detail: return try one("Detail", "text", quote(XCTUnwrap(props.detail)))
        case .symbol: return try one("Symbol", "symbol", name(XCTUnwrap(props.symbol)))
        case .role: return one("Role", "role", name(props.role))
        case .enabled: return one("Enabled", "enabled", boolean(props.enabled))
        case .opens: return one("Opens", "opens", boolean(props.opens))
        case .purpose: return one("Purpose", "purpose", name(props.purpose))
        case .text:
            return try call("Text", [("value", quote(props.text)), ("revision", "\(XCTUnwrap(revision))")])
        case .on: return try one("On", "on", boolean(XCTUnwrap(props.on)))
        case .options: return one("Options", "options", list(props.options, quote))
        case .selected: return try one("Selected", "index", "\(XCTUnwrap(props.selected))")
        case .moment: return try one("Moment", "moment", showMoment(XCTUnwrap(props.moment)))
        case .range:
            return call("Range", [
                ("min", double(props.range.lowerBound)),
                ("max", double(props.range.upperBound)),
                ("step", optional(props.step, double)),
            ])
        case .amount: return one("Amount", "amount", double(props.amount))
        case .source: return try one("Source", "source", showSource(XCTUnwrap(props.source)))
        case .badge: return try one("Badge", "count", "\(XCTUnwrap(props.badge))")
        case .refreshing: return try one("Refreshing", "refreshing", boolean(XCTUnwrap(props.refreshing)))
        case .tip: return try one("Tip", "text", quote(XCTUnwrap(props.tip)))
        case .span:
            let span = try XCTUnwrap(props.span)
            return showSpan(span.from, span.to)
        case .period:
            let period = try XCTUnwrap(props.period)
            return call("Period", [("from", showDate(period.from)), ("to", showDate(period.to))])
        case .marked: return one("Marked", "days", list(props.marked, showDate))
        case .color: return try call("Color", showColorFields(XCTUnwrap(props.color)))
        case .font: return one("Font", "family", quote(props.font))
        case .chosen: return one("Chosen", "indexes", list(props.chosen) { "\($0)" })
        case .tokens: return one("Tokens", "tokens", list(props.tokens, quote))
        case .request: return try one("Request", "request", showRequest(XCTUnwrap(props.request)))
        case .address: return try one("Address", "address", quote(XCTUnwrap(props.address)))
        case .hosts: return one("Hosts", "hosts", list(props.hosts, quote))
        case .persistent: return one("Persistent", "persistent", boolean(props.persistent))
        case .playing: return one("Playing", "playing", boolean(props.playing))
        case .coordinate: return try call("Coordinate", showCoordinateFields(XCTUnwrap(props.coordinate)))
        case .drawing:
            return call("Drawing", [
                ("value", showBytes(Array(props.drawing ?? Data()))),
                ("revision", "\(try XCTUnwrap(revision))"),
            ])
        case .component: return one("Component", "name", quote(props.component))
        case .data: return one("Data", "value", showValue(props.data))
        }
    }

    private func showColorFields(_ color: Color) -> [(String, String)] {
        [("red", "\(color.red)"), ("green", "\(color.green)"), ("blue", "\(color.blue)")]
    }

    private func showCoordinateFields(_ coordinate: Coordinate) -> [(String, String)] {
        [("latitude", double(coordinate.latitude)), ("longitude", double(coordinate.longitude))]
    }

    /// What `op` does to a node that says `start`: the property it names, and nothing else.
    private func show(_ op: Op, from start: Props, line: Int) throws -> String {
        func after(_ key: PropKey) -> Props {
            var props = start
            apply(op, to: &props)
            XCTAssertEqual(cleared(props, key), cleared(start, key), "line \(line): \(key) and more")
            return props
        }
        func set(_ id: NodeId, _ key: PropKey, revision: UInt64? = nil) throws -> String {
            withId("Set", id, [("prop", try showProp(key, after(key), revision: revision))])
        }
        switch op {
        case .create(let id, let kind): return withId("Create", id, [("kind", name(kind))])
        case .set(let id, let key, _): return try set(id, key)
        case .write(let id, _, let revision): return try set(id, .text, revision: revision)
        case .drawing(let id, _, let revision): return try set(id, .drawing, revision: revision)
        case .clear(let id, let key, _):
            XCTAssertEqual(after(key), cleared(start, key), "line \(line): \(key)")
            return withId("Clear", id, [("key", name(key))])
        case .place(let parent, let child, let after):
            return call("Place", [
                ("parent", "\(parent)"),
                ("child", "\(child)"),
                ("after", optional(after) { "\($0)" }),
            ])
        case .remove(let id): return withId("Remove", id)
        }
    }

    private func show(_ batch: Batch, from start: Props, line: Int) throws -> String {
        let ops = try batch.ops.map { try show($0, from: start, line: line) }
        return call("Batch", [("sequence", "\(batch.sequence)"), ("ops", list(ops) { $0 })])
    }

    private func show(_ event: Event) -> String {
        switch event {
        case .activated(let node): return withId("Activated", node)
        case .textEdited(let node, let text, let revision):
            return withId("TextEdited", node, [("text", quote(text)), ("revision", "\(revision)")])
        case .toggled(let node, let on): return withId("Toggled", node, [("on", boolean(on))])
        case .left(let node): return withId("Left", node)
        case .selected(let node, let index): return withId("Selected", node, [("index", "\(index)")])
        case .picked(let node, let moment): return withId("Picked", node, [("moment", showMoment(moment))])
        case .slid(let node, let amount): return withId("Slid", node, [("amount", double(amount))])
        case .refreshed(let node): return withId("Refreshed", node)
        case .spanned(let node, let from, let to):
            return withId("Spanned", node, [("span", showSpan(from, to))])
        case .periodPicked(let node, let from, let to):
            return withId("PeriodPicked", node, [("from", showDate(from)), ("to", showDate(to))])
        case .chosen(let node, let indexes):
            return withId("Chosen", node, [("indexes", list(indexes) { "\($0)" })])
        case .tokensEdited(let node, let tokens):
            return withId("TokensEdited", node, [("tokens", list(tokens, quote))])
        case .colorPicked(let node, let color):
            return withId("ColorPicked", node, [("color", call("Color", showColorFields(color)))])
        case .fontPicked(let node, let family):
            return withId("FontPicked", node, [("family", quote(family))])
        case .pasted(let node, let text): return withId("Pasted", node, [("text", quote(text))])
        case .answered(let node, let answer):
            return withId("Answered", node, [("answer", showAnswer(answer))])
        case .navigated(let node, let address):
            return withId("Navigated", node, [("address", quote(address))])
        case .played(let node, let playing):
            return withId("Played", node, [("playing", boolean(playing))])
        case .drawn(let node, let drawing, let revision):
            return withId("Drawn", node, [
                ("drawing", showBytes(Array(drawing))),
                ("revision", "\(revision)"),
            ])
        case .reported(let node, let event, let values):
            return withId("Reported", node, [("event", "\(event)"), ("values", list(values, showValue))])
        }
    }
}
