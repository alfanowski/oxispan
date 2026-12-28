import Foundation

package typealias NodeId = UInt32

let wireVersion: UInt8 = 1


/// One change to the tree. See docs/spec/protocol.md.
package enum Op: Sendable {
    case create(NodeId, Kind)
    case set(NodeId, PropKey, @Sendable (inout Props) -> Void)
    case clear(NodeId, PropKey, @Sendable (inout Props) -> Void)
    case write(NodeId, text: String, revision: UInt64)
    case drawing(NodeId, data: Data, revision: UInt64)
    case place(parent: NodeId, child: NodeId, after: NodeId?)
    case remove(NodeId)
}

package struct Batch: Sendable {
    package let sequence: UInt64
    package let ops: [Op]

    init(_ bytes: UnsafeBufferPointer<UInt8>) throws(WireError) {
        var input = Reader(bytes)
        let version = try input.byte()
        guard version == wireVersion else { throw .version(version) }
        sequence = try input.varint()
        var ops: [Op] = []
        for _ in 0..<(try input.varint()) { ops.append(try input.op()) }
        guard input.isAtEnd else { throw .trailingBytes }
        self.ops = ops
    }
}

/// A batch that cannot be read is a bug in the core or here, never a condition
/// to recover from.
package enum WireError: Error {
    case version(UInt8), truncated, trailingBytes, unknown(String, UInt8), overflow, overlong
    case number, coordinate, depth
    case invalidText, invalidNumber, invalidValue
}

private struct Reader {
    private let bytes: UnsafeBufferPointer<UInt8>
    private var position = 0

    init(_ bytes: UnsafeBufferPointer<UInt8>) { self.bytes = bytes }

    package var isAtEnd: Bool { position == bytes.count }

    mutating func byte() throws(WireError) -> UInt8 {
        guard position < bytes.count else { throw .truncated }
        defer { position += 1 }
        return bytes[position]
    }

    mutating func varint() throws(WireError) -> UInt64 {
        var value: UInt64 = 0
        for shift in stride(from: 0, to: 64, by: 7) {
            let byte = try byte()
            let bits = UInt64(byte & 0x7f)
            guard (bits << shift) >> shift == bits else { throw .overflow }
            value |= bits << shift
            if byte < 0x80 {
                if byte == 0, shift != 0 { throw .overlong }
                return value
            }
        }
        throw .overflow
    }

    mutating func integer() throws(WireError) -> Int {
        guard let value = Int(exactly: try varint()) else { throw .overflow }
        return value
    }

    mutating func id() throws(WireError) -> NodeId {
        guard let id = NodeId(exactly: try varint()) else { throw .overflow }
        return id
    }

    mutating func index() throws(WireError) -> UInt32 {
        guard let value = UInt32(exactly: try varint()) else { throw .overflow }
        return value
    }

    mutating func flag() throws(WireError) -> Bool {
        let tag = try byte()
        switch tag {
        case 0: return false
        case 1: return true
        default: throw .unknown("flag", tag)
        }
    }

    mutating func tagged<T: RawRepresentable>() throws(WireError) -> T where T.RawValue == UInt8 {
        let tag = try byte()
        guard let value = T(rawValue: tag) else { throw .unknown("\(T.self)", tag) }
        return value
    }

    private mutating func take(_ count: Int) throws(WireError) -> UnsafeBufferPointer<UInt8> {
        guard count <= bytes.count - position else { throw .truncated }
        defer { position += count }
        return UnsafeBufferPointer(rebasing: bytes[position..<position + count])
    }

    mutating func text() throws(WireError) -> String {
        let length = try integer()
        guard let string = String(bytes: try take(length), encoding: .utf8) else { throw .invalidText }
        return string
    }

    mutating func optionalText() throws(WireError) -> String? {
        try flag() ? text() : nil
    }

    mutating func texts() throws(WireError) -> [String] {
        var texts: [String] = []
        for _ in 0..<(try integer()) { texts.append(try text()) }
        return texts
    }

    mutating func data() throws(WireError) -> Data {
        Data(try take(try integer()))
    }

    mutating func number() throws(WireError) -> Double {
        let bits = UnsafeRawBufferPointer(try take(8)).loadUnaligned(as: UInt64.self)
        let number = Double(bitPattern: UInt64(littleEndian: bits))
        guard number.isFinite else { throw .invalidNumber }
        return number
    }

    mutating func coordinate() throws(WireError) -> Coordinate {
        guard let coordinate = Coordinate(latitude: try number(), longitude: try number())
        else { throw .coordinate }
        return coordinate
    }

    mutating func date() throws(WireError) -> (year: Int, month: Int, day: Int) {
        guard let year = UInt16(exactly: try varint()) else { throw .overflow }
        let month = Int(try byte())
        let day = Int(try byte())
        guard Day.exists(year: Int(year), month: month, day: day) else { throw .invalidValue }
        return (Int(year), month, day)
    }

    mutating func time() throws(WireError) -> (hour: Int, minute: Int) {
        let hour = Int(try byte())
        let minute = Int(try byte())
        guard hour <= 23, minute <= 59 else { throw .invalidValue }
        return (hour, minute)
    }

    /// Many numbers at once: a line can have as many as the screen has pixels, and more.
    private mutating func numbers() throws(WireError) -> [Double] {
        let count = try integer()
        guard count <= (bytes.count - position) / 8 else { throw .truncated }
        let packed = UnsafeRawBufferPointer(try take(count * 8))
        let numbers = (0..<count).map {
            Double(bitPattern: UInt64(littleEndian: packed.loadUnaligned(fromByteOffset: $0 * 8, as: UInt64.self)))
        }
        guard numbers.allSatisfy(\.isFinite) else { throw .number }
        return numbers
    }

    /// The bytes choose how deep this recursion goes, so it has an end of its own.
    private mutating func value(depth: Int = 0) throws(WireError) -> WireValue {
        guard depth <= WireValue.deepest else { throw .depth }
        let tag = try byte()
        switch tag {
        case 0: return .flag(try flag())
        case 1:
            let number = try number()
            guard number.isFinite else { throw .number }
            return .number(number)
        case 2: return .text(try text())
        case 3: return .numbers(try numbers())
        case 4:
            var values: [WireValue] = []
            for _ in 0..<(try integer()) { values.append(try value(depth: depth + 1)) }
            return .list(values)
        default: throw .unknown("value", tag)
        }
    }

    mutating func moment() throws(WireError) -> Moment {
        if try flag() {
            let time = try time()
            return .time(hour: time.hour, minute: time.minute)
        }
        let date = try date()
        return .date(year: date.year, month: date.month, day: date.day)
    }

    mutating func askDateTime() throws(WireError) -> AskDateTime {
        let date = try date()
        let time = try time()
        return AskDateTime(
            day: Day(year: date.year, month: date.month, day: date.day),
            time: Time(hour: time.hour, minute: time.minute)
        )
    }

    mutating func day() throws(WireError) -> Day {
        let date = try date()
        return Day(year: date.year, month: date.month, day: date.day)
    }

    mutating func color() throws(WireError) -> Color {
        Color(red: try byte(), green: try byte(), blue: try byte())
    }

    mutating func op() throws(WireError) -> Op {
        let tag = try byte()
        switch tag {
        case 0: return .create(try id(), try tagged())
        case 1: return try set(try id())
        case 2:
            let id = try id()
            let (key, change) = try clear()
            return .clear(id, key, change)
        case 3:
            let (parent, child, after) = (try id(), try id(), try id())
            return .place(parent: parent, child: child, after: after == 0 ? nil : after)
        case 4: return .remove(try id())
        default: throw .unknown("op", tag)
        }
    }

    private mutating func propertyKey() throws(WireError) -> PropKey {
        let tag = try byte()
        guard let key = PropKey(rawValue: tag) else { throw .unknown("property", tag) }
        return key
    }

    private mutating func set(_ id: NodeId) throws(WireError) -> Op {
        let key = try propertyKey()
        switch key {
        case .title: let title = try text(); return .set(id, key) { $0.title = title }
        case .detail: let detail = try text(); return .set(id, key) { $0.detail = detail }
        case .symbol: let symbol: Symbol = try tagged(); return .set(id, key) { $0.symbol = symbol }
        case .role: let role: Role = try tagged(); return .set(id, key) { $0.role = role }
        case .enabled: let enabled = try flag(); return .set(id, key) { $0.enabled = enabled }
        case .opens: let opens = try flag(); return .set(id, key) { $0.opens = opens }
        case .purpose: let purpose: Purpose = try tagged(); return .set(id, key) { $0.purpose = purpose }
        case .text: return .write(id, text: try text(), revision: try varint())
        case .on: let on = try flag(); return .set(id, key) { $0.on = on }
        case .options:
            var names: [String] = []
            for _ in 0..<(try integer()) { names.append(try text()) }
            return .set(id, key) { [names] in $0.options = names }
        case .selected: let index = Int(try index()); return .set(id, key) { $0.selected = index }
        case .moment: let moment = try moment(); return .set(id, key) { $0.moment = moment }
        case .range:
            let (min, max) = (try number(), try number())
            guard min < max else { throw .invalidValue }
            let step = try flag() ? try number() : nil
            if let step, step <= 0 { throw .invalidValue }
            return .set(id, key) { $0.range = min...max; $0.step = step }
        case .amount: let amount = try number(); return .set(id, key) { $0.amount = amount }
        case .source:
            let isUrl = try flag()
            let name = try text()
            return .set(id, key) { $0.source = isUrl ? .url(name) : .asset(name) }
        case .badge: let badge = Int(try index()); return .set(id, key) { $0.badge = badge }
        case .refreshing: let refreshing = try flag(); return .set(id, key) { $0.refreshing = refreshing }
        case .tip: let tip = try text(); return .set(id, key) { $0.tip = tip }
        case .span:
            let (from, to) = (try number(), try number())
            guard from <= to else { throw .invalidValue }
            return .set(id, key) { $0.span = Span(from: from, to: to) }
        case .period:
            let (from, to) = (try day(), try day())
            guard (from.year, from.month, from.day) <= (to.year, to.month, to.day)
            else { throw .invalidValue }
            return .set(id, key) { $0.period = Period(from: from, to: to) }
        case .marked:
            var marked: [Day] = []
            for _ in 0..<(try integer()) { marked.append(try day()) }
            return .set(id, key) { [marked] in $0.marked = marked }
        case .color:
            let color = try color()
            return .set(id, key) { $0.color = color }
        case .font:
            let font = try text()
            return .set(id, key) { $0.font = font }
        case .chosen:
            var chosen: [Int] = []
            for _ in 0..<(try integer()) { chosen.append(Int(try index())) }
            return .set(id, key) { [chosen] in $0.chosen = chosen }
        case .tokens:
            var tokens: [String] = []
            for _ in 0..<(try integer()) { tokens.append(try text()) }
            return .set(id, key) { [tokens] in $0.tokens = tokens }
        case .request:
            let request = try askRequest()
            return .set(id, key) { $0.request = request }
        case .address: let address = try text(); return .set(id, key) { $0.address = address }
        case .hosts: let hosts = try texts(); return .set(id, key) { $0.hosts = hosts }
        case .persistent: let persistent = try flag(); return .set(id, key) { $0.persistent = persistent }
        case .playing: let playing = try flag(); return .set(id, key) { $0.playing = playing }
        case .coordinate: let coordinate = try coordinate(); return .set(id, key) { $0.coordinate = coordinate }
        case .drawing:
            let data = try data()
            return .drawing(id, data: data, revision: try varint())
        case .component: let name = try text(); return .set(id, key) { $0.component = name }
        case .data: let data = try value(); return .set(id, key) { $0.data = data }
        }
    }

    private mutating func askFile() throws(WireError) -> AskFile {
        AskFile(path: try text(), contentType: try text(), name: try text())
    }

    private mutating func askFiles() throws(WireError) -> [AskFile] {
        var files: [AskFile] = []
        for _ in 0..<(try integer()) { files.append(try askFile()) }
        return files
    }

    private mutating func askTexts() throws(WireError) -> [String] {
        var texts: [String] = []
        for _ in 0..<(try integer()) { texts.append(try text()) }
        return texts
    }

    private mutating func askContact() throws(WireError) -> AskContact {
        AskContact(
            identifier: try text(),
            name: try text(),
            phoneNumbers: try askTexts(),
            addresses: try askTexts()
        )
    }

    private mutating func askPlace() throws(WireError) -> AskPlace {
        let name = try text()
        let latitude = try number()
        let longitude = try number()
        guard let coordinate = Coordinate(latitude: latitude, longitude: longitude)
        else { throw .invalidValue }
        return AskPlace(name: name, coordinate: coordinate)
    }

    private mutating func askRequest() throws(WireError) -> AskRequest {
        let tag = try byte()
        switch tag {
        case 0:
            let text = try optionalText()
            let address = try optionalText()
            return .share(text: text, address: address, files: try askFiles())
        case 1: return .browse(address: try text())
        case 2:
            let limit = try index()
            guard limit >= 1 else { throw .invalidValue }
            return .pickMedia(limit: limit)
        case 3: return .takePhoto
        case 4: return .pickFile(multiple: try flag())
        case 5: return .scan
        case 6:
            return .composeMail(
                to: try askTexts(),
                subject: try optionalText(),
                body: try optionalText()
            )
        case 7:
            return .composeMessage(to: try askTexts(), body: try optionalText())
        case 8: return .pickContact
        case 9: return .showContact(try askContact())
        case 10:
            let title = try text()
            let start = try askDateTime()
            let end = try askDateTime()
            let notes = try optionalText()
            guard (start.day.year, start.day.month, start.day.day, start.time.hour, start.time.minute)
                < (end.day.year, end.day.month, end.day.day, end.time.hour, end.time.minute)
            else { throw .invalidValue }
            return .addEvent(title: title, start: start, end: end, notes: notes)
        case 11: return .preview(files: try askFiles())
        case 12: return .signIn(nonce: try text())
        case 13: return .addPass(try askFile())
        case 14: return .define(term: try text())
        case 15: return .currentLocation
        case 16: return .editVideo(try askFile())
        case 17: return .showPlace(try askPlace())
        case 18: return .lookAround(try askPlace())
        default: throw .unknown("request", tag)
        }
    }

    /// Back to what the property says before it is set.
    private mutating func clear() throws(WireError) -> (PropKey, @Sendable (inout Props) -> Void) {
        let (key, blank) = (try propertyKey(), Props())
        switch key {
        case .detail: return (key, { $0.detail = nil })
        case .symbol: return (key, { $0.symbol = nil })
        case .opens: return (key, { $0.opens = blank.opens })
        case .selected: return (key, { $0.selected = nil })
        case .amount: return (key, { $0.amount = blank.amount })
        case .source: return (key, { $0.source = nil })
        case .badge: return (key, { $0.badge = nil })
        case .span: return (key, { $0.span = nil })
        // The core only clears a property that a row, pin or mirror can stop
        // saying; it never clears these.
        case .title, .role, .enabled, .purpose, .text, .on, .options, .moment, .range,
             .refreshing, .tip, .period, .marked, .color, .font, .chosen, .tokens, .request,
             .address, .hosts, .persistent, .playing, .coordinate, .drawing, .component, .data:
            throw .unknown("property to clear", key.rawValue)
        }
    }
}

/// What the user did.
package enum Event {
    case activated(NodeId)
    case textEdited(NodeId, String, revision: UInt64)
    case toggled(NodeId, Bool)
    case left(NodeId)
    case selected(NodeId, Int)
    case picked(NodeId, Moment)
    case slid(NodeId, Double)
    case refreshed(NodeId)
    case spanned(NodeId, Double, Double)
    case periodPicked(NodeId, Day, Day)
    case chosen(NodeId, [Int])
    case tokensEdited(NodeId, [String])
    case colorPicked(NodeId, Color)
    case fontPicked(NodeId, String)
    case pasted(NodeId, String)
    case navigated(NodeId, String)
    case played(NodeId, Bool)
    case drawn(NodeId, Data, revision: UInt64)
    case answered(NodeId, AskAnswer)
    case reported(NodeId, UInt8, [WireValue])

    package var bytes: [UInt8] {
        get throws(WireError) {
            var out = Writer()
            switch self {
            case .activated(let id): out.start(0, id)
            case .textEdited(let id, let text, let revision):
                out.start(1, id)
                out.varint(UInt64(text.utf8.count))
                out.bytes += text.utf8
                out.varint(revision)
            case .toggled(let id, let on):
                out.start(2, id)
                out.bytes.append(on ? 1 : 0)
            case .left(let id): out.start(3, id)
            case .selected(let id, let index):
                out.start(4, id)
                out.varint(UInt64(index))
            case .picked(let id, .date(let year, let month, let day)):
                out.start(5, id)
                out.bytes.append(0)
                out.varint(UInt64(year))
                out.bytes += [UInt8(month), UInt8(day)]
            case .picked(let id, .time(let hour, let minute)):
                out.start(5, id)
                out.bytes += [1, UInt8(hour), UInt8(minute)]
            case .slid(let id, let amount):
                out.start(6, id)
                try out.number(amount)
            case .refreshed(let id): out.start(7, id)
            case .spanned(let id, let from, let to):
                out.start(8, id)
                try out.number(from)
                try out.number(to)
            case .periodPicked(let id, let from, let to):
                out.start(9, id)
                out.day(from)
                out.day(to)
            case .chosen(let id, let indexes):
                out.start(10, id)
                out.varint(UInt64(indexes.count))
                for index in indexes { out.varint(UInt64(clamping: index)) }
            case .tokensEdited(let id, let tokens):
                out.start(11, id)
                out.varint(UInt64(tokens.count))
                for token in tokens { out.text(token) }
            case .colorPicked(let id, let color):
                out.start(12, id)
                out.bytes += [color.red, color.green, color.blue]
            case .fontPicked(let id, let family):
                out.start(13, id)
                out.text(family)
            case .pasted(let id, let text):
                out.start(14, id)
                out.text(text)
            case .navigated(let id, let address):
                out.start(45, id)
                out.text(address)
            case .played(let id, let playing):
                out.start(46, id)
                out.bytes.append(playing ? 1 : 0)
            case .drawn(let id, let drawing, let revision):
                out.start(47, id)
                out.data(drawing)
                out.varint(revision)
            case .answered(let id, let answer):
                out.start(30, id)
                try out.askAnswer(answer)
            case .reported(let id, let event, let values):
                out.start(60, id)
                out.bytes.append(event)
                try out.values(values)
            }
            return out.bytes
        }
    }
}

private struct Writer {
    package var bytes = [wireVersion]

    mutating func start(_ tag: UInt8, _ id: NodeId) {
        bytes.append(tag)
        varint(UInt64(id))
    }

    mutating func varint(_ value: UInt64) {
        var value = value
        while value >= 0x80 {
            bytes.append(UInt8(value & 0x7f) | 0x80)
            value >>= 7
        }
        bytes.append(UInt8(value))
    }

    mutating func text(_ text: String) {
        varint(UInt64(text.utf8.count))
        bytes += text.utf8
    }

    mutating func data(_ data: Data) {
        varint(UInt64(data.count))
        bytes += data
    }

    mutating func optionalText(_ text: String?) {
        bytes.append(text == nil ? 0 : 1)
        if let text { self.text(text) }
    }

    mutating func number(_ number: Double) throws(WireError) {
        guard number.isFinite else { throw .invalidNumber }
        withUnsafeBytes(of: number.bitPattern.littleEndian) { bytes += $0 }
    }

    mutating func texts(_ texts: [String]) {
        varint(UInt64(texts.count))
        for text in texts { self.text(text) }
    }

    mutating func askFile(_ file: AskFile) {
        text(file.path)
        text(file.contentType)
        text(file.name)
    }

    mutating func askFiles(_ files: [AskFile]) {
        varint(UInt64(files.count))
        for file in files { askFile(file) }
    }

    mutating func askAnswer(_ answer: AskAnswer) throws(WireError) {
        switch answer {
        case .nothing:
            bytes.append(0)
        case .files(let files):
            bytes.append(1)
            askFiles(files)
        case .contact(let contact):
            bytes.append(2)
            text(contact.identifier)
            text(contact.name)
            texts(contact.phoneNumbers)
            texts(contact.addresses)
        case .place(let place):
            bytes.append(3)
            text(place.name)
            try number(place.coordinate.latitude)
            try number(place.coordinate.longitude)
        case .credential(let credential):
            bytes.append(4)
            text(credential.identifier)
            optionalText(credential.name)
            optionalText(credential.email)
            optionalText(credential.token)
            optionalText(credential.code)
        case .cancelled:
            bytes.append(5)
        case .refused(let refusal):
            bytes.append(6)
            bytes.append(refusal.rawValue)
        case .file(let file):
            bytes.append(7)
            askFile(file)
        }
    }

    mutating func day(_ day: Day) {
        varint(UInt64(clamping: day.year))
        bytes.append(UInt8(clamping: day.month))
        bytes.append(UInt8(clamping: day.day))
    }

    mutating func values(_ values: [WireValue]) throws(WireError) {
        varint(UInt64(values.count))
        for value in values {
            switch value {
            case .flag(let flag): bytes += [0, flag ? 1 : 0]
            case .number(let number):
                bytes.append(1)
                try self.number(number)
            case .text(let text):
                bytes.append(2)
                self.text(text)
            case .numbers(let numbers):
                bytes.append(3)
                varint(UInt64(numbers.count))
                for number in numbers { try self.number(number) }
            case .list(let list):
                bytes.append(4)
                try self.values(list)
            }
        }
    }
}
