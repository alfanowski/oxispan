import Foundation

package typealias NodeId = UInt32

let wireVersion: UInt8 = 1

/// The largest drawing the core accepts, in bytes.
package let maxDrawingBytes = 1 << 20

/// One change to the tree. See docs/spec/protocol.md.
enum Op: Sendable {
    case create(NodeId, Kind)
    case set(NodeId, @Sendable (inout Props) -> Void)
    case write(NodeId, text: String, revision: UInt64)
    case drawing(NodeId, data: Data, revision: UInt64)
    case place(parent: NodeId, child: NodeId, after: NodeId?)
    case remove(NodeId)
}

struct Batch: Sendable {
    let sequence: UInt64
    let ops: [Op]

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
enum WireError: Error {
    case version(UInt8), truncated, trailingBytes, unknown(String, UInt8), overflow
    case number, coordinate, tooLarge, depth
}

private struct Reader {
    private let bytes: UnsafeBufferPointer<UInt8>
    private var position = 0

    init(_ bytes: UnsafeBufferPointer<UInt8>) { self.bytes = bytes }

    var isAtEnd: Bool { position == bytes.count }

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
            if byte < 0x80 { return value }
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

    mutating func flag() throws(WireError) -> Bool { try byte() == 1 }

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
        String(decoding: try take(try integer()), as: UTF8.self)
    }

    mutating func texts() throws(WireError) -> [String] {
        var texts: [String] = []
        for _ in 0..<(try integer()) { texts.append(try text()) }
        return texts
    }

    mutating func bytes(max: Int) throws(WireError) -> Data {
        let count = try integer()
        guard count <= max else { throw .tooLarge }
        return Data(try take(count))
    }

    mutating func number() throws(WireError) -> Double {
        let bits = UnsafeRawBufferPointer(try take(8)).loadUnaligned(as: UInt64.self)
        let number = Double(bitPattern: UInt64(littleEndian: bits))
        guard number.isFinite else { throw .number }
        return number
    }

    mutating func coordinate() throws(WireError) -> Coordinate {
        guard let coordinate = Coordinate(latitude: try number(), longitude: try number())
        else { throw .coordinate }
        return coordinate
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
        if try flag() { return .time(hour: Int(try byte()), minute: Int(try byte())) }
        return .date(year: try integer(), month: Int(try byte()), day: Int(try byte()))
    }

    mutating func day() throws(WireError) -> Day {
        Day(year: try integer(), month: Int(try byte()), day: Int(try byte()))
    }

    mutating func color() throws(WireError) -> Color {
        Color(red: try byte(), green: try byte(), blue: try byte())
    }

    mutating func op() throws(WireError) -> Op {
        let tag = try byte()
        switch tag {
        case 0: return .create(try id(), try tagged())
        case 1: return try set(try id())
        case 2: return .set(try id(), try clear())
        case 3:
            let (parent, child, after) = (try id(), try id(), try id())
            return .place(parent: parent, child: child, after: after == 0 ? nil : after)
        case 4: return .remove(try id())
        default: throw .unknown("op", tag)
        }
    }

    private mutating func set(_ id: NodeId) throws(WireError) -> Op {
        let key = try byte()
        switch key {
        case 0: let title = try text(); return .set(id) { $0.title = title }
        case 1: let detail = try text(); return .set(id) { $0.detail = detail }
        case 2: let symbol: Symbol = try tagged(); return .set(id) { $0.symbol = symbol }
        case 3: let role: Role = try tagged(); return .set(id) { $0.role = role }
        case 4: let enabled = try flag(); return .set(id) { $0.enabled = enabled }
        case 5: let opens = try flag(); return .set(id) { $0.opens = opens }
        case 6: let purpose: Purpose = try tagged(); return .set(id) { $0.purpose = purpose }
        case 7: return .write(id, text: try text(), revision: try varint())
        case 8: let on = try flag(); return .set(id) { $0.on = on }
        case 9: let names = try texts(); return .set(id) { $0.options = names }
        case 10: let index = try integer(); return .set(id) { $0.selected = index }
        case 11: let moment = try moment(); return .set(id) { $0.moment = moment }
        case 12:
            let (min, max) = (try number(), try number())
            guard min < max else { throw .overflow }
            let step = try flag() ? try number() : nil
            return .set(id) { $0.range = min...max; $0.step = step }
        case 13: let amount = try number(); return .set(id) { $0.amount = amount }
        case 14:
            let isUrl = try flag()
            let name = try text()
            return .set(id) { $0.source = isUrl ? .url(name) : .asset(name) }
        case 18:
            let (from, to) = (try number(), try number())
            return .set(id) { $0.span = Span(from: from, to: to) }
        case 19:
            let (from, to) = (try day(), try day())
            return .set(id) { $0.period = Period(from: from, to: to) }
        case 20:
            var marked: [Day] = []
            for _ in 0..<(try integer()) { marked.append(try day()) }
            return .set(id) { [marked] in $0.marked = marked }
        case 21:
            let color = try color()
            return .set(id) { $0.color = color }
        case 22:
            let font = try text()
            return .set(id) { $0.font = font }
        case 23:
            var chosen: [Int] = []
            for _ in 0..<(try integer()) { chosen.append(try integer()) }
            return .set(id) { [chosen] in $0.chosen = chosen }
        case 40:
            var tokens: [String] = []
            for _ in 0..<(try integer()) { tokens.append(try text()) }
            return .set(id) { [tokens] in $0.tokens = tokens }
        case 70: let address = try text(); return .set(id) { $0.address = address }
        case 71: let hosts = try texts(); return .set(id) { $0.hosts = hosts }
        case 72: let persistent = try flag(); return .set(id) { $0.persistent = persistent }
        case 73: let playing = try flag(); return .set(id) { $0.playing = playing }
        case 74: let coordinate = try coordinate(); return .set(id) { $0.coordinate = coordinate }
        case 75:
            let data = try bytes(max: maxDrawingBytes)
            return .drawing(id, data: data, revision: try varint())
        case 90: let name = try text(); return .set(id) { $0.component = name }
        case 91: let data = try value(); return .set(id) { $0.data = data }
        default: throw .unknown("property", key)
        }
    }

    /// Back to what the property says before it is set.
    private mutating func clear() throws(WireError) -> @Sendable (inout Props) -> Void {
        let (key, blank) = (try byte(), Props())
        switch key {
        case 1: return { $0.detail = nil }
        case 2: return { $0.symbol = nil }
        case 5: return { $0.opens = blank.opens }
        case 10: return { $0.selected = nil }
        case 13: return { $0.amount = blank.amount }
        case 18: return { $0.span = nil }
        case 19: return { $0.period = nil }
        case 20: return { $0.marked = [] }
        case 21: return { $0.color = nil }
        case 22: return { $0.font = "" }
        case 23: return { $0.chosen = [] }
        case 40: return { $0.tokens = [] }
        case 70: return { $0.address = nil }
        case 71: return { $0.hosts = [] }
        case 72: return { $0.persistent = false }
        case 73: return { $0.playing = false }
        case 74: return { $0.coordinate = nil }
        case 75: return { $0.drawing = nil }
        default: throw .unknown("property to clear", key)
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
    case reported(NodeId, UInt8, [WireValue])

    var bytes: [UInt8] {
        var out = Writer()
        switch self {
        case .activated(let id): out.start(0, id)
        case .textEdited(let id, let text, let revision):
            out.start(1, id)
            out.text(text)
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
            out.number(amount)
        case .spanned(let id, let from, let to):
            out.start(8, id)
            out.number(from)
            out.number(to)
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
        case .reported(let id, let event, let values):
            out.start(60, id)
            out.bytes.append(event)
            out.values(values)
        }
        return out.bytes
    }
}

private struct Writer {
    var bytes = [wireVersion]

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

    mutating func number(_ value: Double) {
        withUnsafeBytes(of: value.bitPattern.littleEndian) { bytes += $0 }
    }

    mutating func text(_ text: String) {
        varint(UInt64(text.utf8.count))
        bytes += text.utf8
    }

    mutating func data(_ data: Data) {
        varint(UInt64(data.count))
        bytes += data
    }

    mutating func day(_ day: Day) {
        varint(UInt64(clamping: day.year))
        bytes.append(UInt8(clamping: day.month))
        bytes.append(UInt8(clamping: day.day))
    }

    mutating func values(_ values: [WireValue]) {
        varint(UInt64(values.count))
        for value in values {
            switch value {
            case .flag(let flag): bytes += [0, flag ? 1 : 0]
            case .number(let number):
                bytes.append(1)
                self.number(number)
            case .text(let text):
                bytes.append(2)
                self.text(text)
            case .numbers(let numbers):
                bytes.append(3)
                varint(UInt64(numbers.count))
                for number in numbers { self.number(number) }
            case .list(let list):
                bytes.append(4)
                self.values(list)
            }
        }
    }
}
