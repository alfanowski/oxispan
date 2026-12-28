import XCTest
@testable import Ferrux

/// Reads the whole wire vector file: every batch decodes to the meaning printed
/// beside it, every event is built by a specimen and encodes to its bytes, and
/// every refusal is refused by the batch reader.
final class WireVectorsTests: XCTestCase {
    private enum EventTag: UInt8, CaseIterable {
        case activated = 0, textEdited, toggled, left, selected, picked, slid, refreshed
        case spanned, periodPicked, chosen, tokensEdited, colorPicked, fontPicked, pasted
        case answered = 30, navigated = 45, played, drawn, reported = 60
    }

    private struct Specimen {
        let event: Event
        let bytes: [UInt8]
        let meaning: String
        var matched = false
    }

    func testEveryWireVectorLine() throws {
        let source = URL(
            fileURLWithPath: #filePath,
            relativeTo: URL(fileURLWithPath: FileManager.default.currentDirectoryPath)
        ).standardizedFileURL
        let repo = (1...5).reduce(source) { url, _ in url.deletingLastPathComponent() }
        let path = repo.appendingPathComponent("crates/protocol/vectors/wire.txt")
        let contents = try String(contentsOf: path, encoding: .utf8)

        var specimens: [Specimen] = try eventSpecimens().map { event in
            Specimen(event: event, bytes: try event.bytes, meaning: show(event))
        }
        for tag in EventTag.allCases {
            XCTAssertTrue(
                specimens.contains { eventTag(of: $0.event) == tag },
                "no specimen for \(tag)"
            )
        }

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
                    XCTAssertEqual(show(batch), meaning, "line \(number)")
                } catch {
                    XCTFail("line \(number): \(error)")
                }
            case "write":
                guard let at = specimens.firstIndex(where: {
                    !$0.matched && $0.bytes == bytes && $0.meaning == meaning
                }) else {
                    if let wrong = specimens.first(where: { !$0.matched && $0.bytes == bytes }) {
                        XCTFail("line \(number): specimen says \(wrong.meaning), file says \(meaning)")
                    } else {
                        XCTFail("line \(number): no specimen for \(meaning)")
                    }
                    continue
                }
                specimens[at].matched = true
            case "refuse":
                XCTAssertThrowsError(try decode(bytes), "line \(number): \(meaning)")
            default:
                XCTFail("line \(number): unknown line kind \(parts[0])")
            }
        }
        for specimen in specimens where !specimen.matched {
            XCTFail("no line for specimen \(specimen.meaning)")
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

    private func answerSpecimens() -> [AskAnswer] {
        [
            .nothing,
            .files([file("first answer"), file("second answer")]),
            .contact(contact()),
            .place(place()),
            .credential(credential()),
            .cancelled,
        ] + Refusal.allCases.map { .refused($0) } + [
            .file(file("one answer")),
        ]
    }

    private func eventSpecimens() -> [Event] {
        EventTag.allCases.flatMap(specimens(for:))
    }

    private func specimens(for tag: EventTag) -> [Event] {
        let id: NodeId = 7
        switch tag {
        case .activated:
            return [.activated(id)]
        case .textEdited:
            return [.textEdited(id, text("edited text"), revision: (1 << 63) + 5)]
        case .toggled:
            return [.toggled(id, true)]
        case .left:
            return [.left(id)]
        case .selected:
            return [.selected(id, 0x8000_0003)]
        case .picked:
            return [
                .picked(id, .date(year: 2028, month: 2, day: 29)),
                .picked(id, .time(hour: 23, minute: 59)),
            ]
        case .slid:
            return [.slid(id, -0.5)]
        case .refreshed:
            return [.refreshed(id)]
        case .spanned:
            return [.spanned(id, 0.25, 0.75)]
        case .periodPicked:
            return [.periodPicked(id, day(2026, 12, 31), day(2027, 1, 9))]
        case .chosen:
            return [.chosen(id, [2, 300, 0x8000_0004])]
        case .tokensEdited:
            return [.tokensEdited(id, [text("token first"), text("token second")])]
        case .colorPicked:
            return [.colorPicked(id, color())]
        case .fontPicked:
            return [.fontPicked(id, text("font family"))]
        case .pasted:
            return [.pasted(id, text("pasted text"))]
        case .answered:
            return answerSpecimens().map { .answered(id, $0) }
        case .navigated:
            return [.navigated(id, text("https://navigated.example"))]
        case .played:
            return [.played(id, true)]
        case .drawn:
            return [.drawn(id, Data([4, 5, 6, 8]), revision: 9)]
        case .reported:
            return [.reported(id, 3, [
                .flag(true),
                .number(3.5),
                .text(text("reported text")),
                .numbers([4.5, -5.75]),
                .list([.number(9.25)]),
            ])]
        }
    }

    private func eventTag(of event: Event) -> EventTag {
        switch event {
        case .activated: return .activated
        case .textEdited: return .textEdited
        case .toggled: return .toggled
        case .left: return .left
        case .selected: return .selected
        case .picked: return .picked
        case .slid: return .slid
        case .refreshed: return .refreshed
        case .spanned: return .spanned
        case .periodPicked: return .periodPicked
        case .chosen: return .chosen
        case .tokensEdited: return .tokensEdited
        case .colorPicked: return .colorPicked
        case .fontPicked: return .fontPicked
        case .pasted: return .pasted
        case .answered: return .answered
        case .navigated: return .navigated
        case .played: return .played
        case .drawn: return .drawn
        case .reported: return .reported
        }
    }

    // MARK: Printer

    private func call(_ name: String, _ fields: [(String, String)]) -> String {
        guard !fields.isEmpty else { return name }
        return name + "(" + fields.map { "\($0.0)=\($0.1)" }.joined(separator: ", ") + ")"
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

    private func showCoordinate(_ coordinate: Coordinate) -> String {
        call("Coordinate", [
            ("latitude", double(coordinate.latitude)),
            ("longitude", double(coordinate.longitude)),
        ])
    }

    private func showSpan(_ from: Double, _ to: Double) -> String {
        call("Span", [("from", double(from)), ("to", double(to))])
    }

    private func showBytes(_ bytes: [UInt8]) -> String {
        list(bytes) { "\($0)" }
    }

    private func showSource(_ source: Source) -> String {
        switch source {
        case .asset(let name): return call("Asset", [("name", quote(name))])
        case .url(let address): return call("Url", [("address", quote(address))])
        }
    }

    private func showValue(_ value: WireValue) -> String {
        switch value {
        case .flag(let flag):
            return call("Flag", [("flag", boolean(flag))])
        case .number(let number):
            return call("Number", [("number", double(number))])
        case .text(let text):
            return call("Text", [("text", quote(text))])
        case .numbers(let numbers):
            return call("Numbers", [("numbers", list(numbers, double))])
        case .list(let values):
            return call("List", [("values", list(values, showValue))])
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
            ("coordinate", showCoordinate(place.coordinate)),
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

    private func showRefusal(_ refusal: Refusal) -> String {
        switch refusal {
        case .denied: return "Denied"
        case .unavailable: return "Unavailable"
        case .failed: return "Failed"
        }
    }

    private func showRequest(_ request: AskRequest) -> String {
        switch request {
        case .share(let text, let address, let files):
            return call("Share", [
                ("text", optional(text, quote)),
                ("address", optional(address, quote)),
                ("files", list(files, showFile)),
            ])
        case .browse(let address):
            return call("Browse", [("address", quote(address))])
        case .pickMedia(let limit):
            return call("PickMedia", [("limit", "\(limit)")])
        case .takePhoto:
            return call("TakePhoto", [])
        case .pickFile(let multiple):
            return call("PickFile", [("multiple", boolean(multiple))])
        case .scan:
            return call("Scan", [])
        case .composeMail(let to, let subject, let body):
            return call("ComposeMail", [
                ("to", list(to, quote)),
                ("subject", optional(subject, quote)),
                ("body", optional(body, quote)),
            ])
        case .composeMessage(let to, let body):
            return call("ComposeMessage", [
                ("to", list(to, quote)),
                ("body", optional(body, quote)),
            ])
        case .pickContact:
            return call("PickContact", [])
        case .showContact(let contact):
            return call("ShowContact", [("contact", showContact(contact))])
        case .addEvent(let title, let start, let end, let notes):
            return call("AddEvent", [
                ("title", quote(title)),
                ("start", showDateTime(start)),
                ("end", showDateTime(end)),
                ("notes", optional(notes, quote)),
            ])
        case .preview(let files):
            return call("Preview", [("files", list(files, showFile))])
        case .signIn(let nonce):
            return call("SignIn", [("nonce", quote(nonce))])
        case .addPass(let file):
            return call("AddPass", [("file", showFile(file))])
        case .define(let term):
            return call("Define", [("term", quote(term))])
        case .currentLocation:
            return call("CurrentLocation", [])
        case .editVideo(let file):
            return call("EditVideo", [("file", showFile(file))])
        case .showPlace(let place):
            return call("ShowPlace", [("place", showPlace(place))])
        case .lookAround(let place):
            return call("LookAround", [("place", showPlace(place))])
        }
    }

    private func showAnswer(_ answer: AskAnswer) -> String {
        switch answer {
        case .nothing:
            return call("Nothing", [])
        case .files(let files):
            return call("Files", [("files", list(files, showFile))])
        case .contact(let contact):
            return call("Contact", [("contact", showContact(contact))])
        case .place(let place):
            return call("Place", [("place", showPlace(place))])
        case .credential(let credential):
            return call("Credential", [("credential", showCredential(credential))])
        case .cancelled:
            return call("Cancelled", [])
        case .refused(let refusal):
            return call("Refused", [("refusal", showRefusal(refusal))])
        case .file(let file):
            return call("File", [("file", showFile(file))])
        }
    }

    private func kindName(_ kind: Kind) -> String {
        switch kind {
        case .app: return "App"
        case .tabs: return "Tabs"
        case .stack: return "Stack"
        case .page: return "Page"
        case .sheet: return "Sheet"
        case .section: return "Section"
        case .list: return "List"
        case .row: return "Row"
        case .text: return "Text"
        case .image: return "Image"
        case .field: return "Field"
        case .toggle: return "Toggle"
        case .choice: return "Choice"
        case .datePicker: return "DatePicker"
        case .slider: return "Slider"
        case .action: return "Action"
        case .menu: return "Menu"
        case .confirm: return "Confirm"
        case .loading: return "Loading"
        case .empty: return "Empty"
        case .failed: return "Failed"
        case .elsewhere: return "Elsewhere"
        case .grid: return "Grid"
        case .carousel: return "Carousel"
        case .pages: return "Pages"
        case .split: return "Split"
        case .editor: return "Editor"
        case .search: return "Search"
        case .stepper: return "Stepper"
        case .rangeSlider: return "RangeSlider"
        case .dateRange: return "DateRange"
        case .calendar: return "Calendar"
        case .colorPicker: return "ColorPicker"
        case .fontPicker: return "FontPicker"
        case .filters: return "Filters"
        case .tokens: return "Tokens"
        case .progress: return "Progress"
        case .notice: return "Notice"
        case .paste: return "Paste"
        case .ask: return "Ask"
        case .web: return "Web"
        case .video: return "Video"
        case .map: return "Map"
        case .linkPreview: return "LinkPreview"
        case .drawing: return "Drawing"
        case .pin: return "Pin"
        case .custom: return "Custom"
        }
    }

    private func symbolName(_ symbol: Symbol) -> String {
        switch symbol {
        case .add: return "Add"
        case .edit: return "Edit"
        case .delete: return "Delete"
        case .search: return "Search"
        case .share: return "Share"
        case .settings: return "Settings"
        case .person: return "Person"
        case .retry: return "Retry"
        case .home: return "Home"
        case .document: return "Document"
        case .calendar: return "Calendar"
        case .favorite: return "Favorite"
        case .notifications: return "Notifications"
        case .camera: return "Camera"
        case .more: return "More"
        case .done: return "Done"
        case .info: return "Info"
        case .download: return "Download"
        case .link: return "Link"
        case .location: return "Location"
        }
    }

    private func roleName(_ role: Role) -> String {
        switch role {
        case .primary: return "Primary"
        case .secondary: return "Secondary"
        case .destructive: return "Destructive"
        }
    }

    private func purposeName(_ purpose: Purpose) -> String {
        switch purpose {
        case .plain: return "Plain"
        case .email: return "Email"
        case .password: return "Password"
        case .oneTimeCode: return "OneTimeCode"
        case .number: return "Number"
        case .search: return "Search"
        }
    }

    private func showPropKey(_ key: PropKey) -> String {
        switch key {
        case .title: return "Title"
        case .detail: return "Detail"
        case .symbol: return "Symbol"
        case .role: return "Role"
        case .enabled: return "Enabled"
        case .opens: return "Opens"
        case .purpose: return "Purpose"
        case .text: return "Text"
        case .on: return "On"
        case .options: return "Options"
        case .selected: return "Selected"
        case .moment: return "Moment"
        case .range: return "Range"
        case .amount: return "Amount"
        case .source: return "Source"
        case .badge: return "Badge"
        case .refreshing: return "Refreshing"
        case .tip: return "Tip"
        case .span: return "Span"
        case .period: return "Period"
        case .marked: return "Marked"
        case .color: return "Color"
        case .font: return "Font"
        case .chosen: return "Chosen"
        case .tokens: return "Tokens"
        case .request: return "Request"
        case .address: return "Address"
        case .hosts: return "Hosts"
        case .persistent: return "Persistent"
        case .playing: return "Playing"
        case .coordinate: return "Coordinate"
        case .drawing: return "Drawing"
        case .component: return "Component"
        case .data: return "Data"
        }
    }

    private func showProp(_ key: PropKey, _ props: Props, revision: UInt64? = nil) -> String {
        switch key {
        case .title: return call("Title", [("text", quote(props.title))])
        case .detail: return call("Detail", [("text", quote(props.detail!))])
        case .symbol: return call("Symbol", [("symbol", symbolName(props.symbol!))])
        case .role: return call("Role", [("role", roleName(props.role))])
        case .enabled: return call("Enabled", [("enabled", boolean(props.enabled))])
        case .opens: return call("Opens", [("opens", boolean(props.opens))])
        case .purpose: return call("Purpose", [("purpose", purposeName(props.purpose))])
        case .text:
            return call("Text", [("value", quote(props.text)), ("revision", "\(revision!)")])
        case .on: return call("On", [("on", boolean(props.on!))])
        case .options: return call("Options", [("options", list(props.options, quote))])
        case .selected: return call("Selected", [("index", "\(props.selected!)")])
        case .moment: return call("Moment", [("moment", showMoment(props.moment!))])
        case .range:
            return call("Range", [
                ("min", double(props.range.lowerBound)),
                ("max", double(props.range.upperBound)),
                ("step", optional(props.step, double)),
            ])
        case .amount: return call("Amount", [("amount", double(props.amount))])
        case .source: return call("Source", [("source", showSource(props.source!))])
        case .badge: return call("Badge", [("count", "\(props.badge!)")])
        case .refreshing: return call("Refreshing", [("refreshing", boolean(props.refreshing!))])
        case .tip: return call("Tip", [("text", quote(props.tip!))])
        case .span:
            let span = props.span!
            return call("Span", [("from", double(span.from)), ("to", double(span.to))])
        case .period:
            let period = props.period!
            return call("Period", [("from", showDate(period.from)), ("to", showDate(period.to))])
        case .marked: return call("Marked", [("days", list(props.marked, showDate))])
        case .color: return call("Color", showColorFields(props.color!))
        case .font: return call("Font", [("family", quote(props.font))])
        case .chosen: return call("Chosen", [("indexes", list(props.chosen) { "\($0)" })])
        case .tokens: return call("Tokens", [("tokens", list(props.tokens, quote))])
        case .request: return call("Request", [("request", showRequest(props.request!))])
        case .address: return call("Address", [("address", quote(props.address!))])
        case .hosts: return call("Hosts", [("hosts", list(props.hosts, quote))])
        case .persistent: return call("Persistent", [("persistent", boolean(props.persistent))])
        case .playing: return call("Playing", [("playing", boolean(props.playing))])
        case .coordinate:
            return call("Coordinate", showCoordinateFields(props.coordinate!))
        case .drawing:
            return call("Drawing", [
                ("value", showBytes(Array(props.drawing ?? Data()))),
                ("revision", "\(revision!)"),
            ])
        case .component: return call("Component", [("name", quote(props.component))])
        case .data: return call("Data", [("value", showValue(props.data))])
        }
    }

    private func showColorFields(_ color: Color) -> [(String, String)] {
        [("red", "\(color.red)"), ("green", "\(color.green)"), ("blue", "\(color.blue)")]
    }

    private func showCoordinateFields(_ coordinate: Coordinate) -> [(String, String)] {
        [("latitude", double(coordinate.latitude)), ("longitude", double(coordinate.longitude))]
    }

    private func show(_ op: Op) -> String {
        switch op {
        case .create(let id, let kind):
            return call("Create", [("id", "\(id)"), ("kind", kindName(kind))])
        case .set(let id, let key, let change):
            var props = Props()
            change(&props)
            return call("Set", [("id", "\(id)"), ("prop", showProp(key, props))])
        case .clear(let id, let key, _):
            return call("Clear", [("id", "\(id)"), ("key", showPropKey(key))])
        case .write(let id, let text, let revision):
            var props = Props()
            props.text = text
            return call("Set", [("id", "\(id)"), ("prop", showProp(.text, props, revision: revision))])
        case .drawing(let id, let data, let revision):
            var props = Props()
            props.drawing = data
            return call("Set", [("id", "\(id)"), ("prop", showProp(.drawing, props, revision: revision))])
        case .place(let parent, let child, let after):
            return call("Place", [
                ("parent", "\(parent)"),
                ("child", "\(child)"),
                ("after", optional(after) { "\($0)" }),
            ])
        case .remove(let id):
            return call("Remove", [("id", "\(id)")])
        }
    }

    private func show(_ batch: Batch) -> String {
        call("Batch", [("sequence", "\(batch.sequence)"), ("ops", list(batch.ops) { show($0) })])
    }

    private func show(_ event: Event) -> String {
        let id = { (node: NodeId) in ("id", "\(node)") }
        switch event {
        case .activated(let node):
            return call("Activated", [id(node)])
        case .textEdited(let node, let text, let revision):
            return call("TextEdited", [id(node), ("text", quote(text)), ("revision", "\(revision)")])
        case .toggled(let node, let on):
            return call("Toggled", [id(node), ("on", boolean(on))])
        case .left(let node):
            return call("Left", [id(node)])
        case .selected(let node, let index):
            return call("Selected", [id(node), ("index", "\(index)")])
        case .picked(let node, let moment):
            return call("Picked", [id(node), ("moment", showMoment(moment))])
        case .slid(let node, let amount):
            return call("Slid", [id(node), ("amount", double(amount))])
        case .refreshed(let node):
            return call("Refreshed", [id(node)])
        case .spanned(let node, let from, let to):
            return call("Spanned", [id(node), ("span", showSpan(from, to))])
        case .periodPicked(let node, let from, let to):
            return call("PeriodPicked", [
                id(node),
                ("from", showDate(from)),
                ("to", showDate(to)),
            ])
        case .chosen(let node, let indexes):
            return call("Chosen", [id(node), ("indexes", list(indexes) { "\($0)" })])
        case .tokensEdited(let node, let tokens):
            return call("TokensEdited", [id(node), ("tokens", list(tokens, quote))])
        case .colorPicked(let node, let color):
            return call("ColorPicked", [id(node), ("color", call("Color", showColorFields(color)))])
        case .fontPicked(let node, let family):
            return call("FontPicked", [id(node), ("family", quote(family))])
        case .pasted(let node, let text):
            return call("Pasted", [id(node), ("text", quote(text))])
        case .answered(let node, let answer):
            return call("Answered", [id(node), ("answer", showAnswer(answer))])
        case .navigated(let node, let address):
            return call("Navigated", [id(node), ("address", quote(address))])
        case .played(let node, let playing):
            return call("Played", [id(node), ("playing", boolean(playing))])
        case .drawn(let node, let drawing, let revision):
            return call("Drawn", [
                id(node),
                ("drawing", showBytes(Array(drawing))),
                ("revision", "\(revision)"),
            ])
        case .reported(let node, let event, let values):
            return call("Reported", [
                id(node),
                ("event", "\(event)"),
                ("values", list(values, showValue)),
            ])
        }
    }
}
