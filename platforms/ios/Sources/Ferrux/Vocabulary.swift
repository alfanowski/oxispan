import UIKit

// The numbers are those of crates/protocol/src/vocabulary.rs and prop.rs.

enum Kind: UInt8 {
    case app, tabs, stack, page, sheet, section, list, row, text, image, field, toggle, choice
    case datePicker, slider, action, menu, confirm, loading, empty, failed, elsewhere
    case editor = 26, search = 27, stepper = 28, rangeSlider = 29, dateRange = 30, calendar = 31
    case colorPicker = 32, fontPicker = 33, filters = 34, tokens = 35, paste = 38

    /// Whether iOS has a native component for this word. A word it lacks shows
    /// the child of its `Elsewhere`, through the one rule in `Node.presented`.
    var hasIOSComponent: Bool {
        switch self {
        case .app, .tabs, .stack, .page, .sheet, .section, .list, .row, .text, .image, .field,
             .toggle, .choice, .datePicker, .slider, .action, .menu, .confirm, .loading, .empty,
             .failed, .editor, .search, .stepper, .calendar, .colorPicker, .fontPicker, .filters,
             .tokens, .paste:
            true
        default:
            false
        }
    }
}

enum Role: UInt8 {
    case primary, secondary, destructive
}

enum Purpose: UInt8 {
    case plain, email, password, oneTimeCode, number, search
}

enum Symbol: UInt8 {
    case add, edit, delete, search, share, settings, person, retry, home, document, calendar
    case favorite, notifications, camera, more, done, info, download, link, location

    var image: UIImage? { UIImage(systemName: name) }

    private var name: String {
        switch self {
        case .add: "plus"
        case .edit: "pencil"
        case .delete: "trash"
        case .search: "magnifyingglass"
        case .share: "square.and.arrow.up"
        case .settings: "gearshape"
        case .person: "person"
        case .retry: "arrow.clockwise"
        case .home: "house"
        case .document: "doc.text"
        case .calendar: "calendar"
        case .favorite: "star"
        case .notifications: "bell"
        case .camera: "camera"
        case .more: "ellipsis"
        case .done: "checkmark"
        case .info: "info.circle"
        case .download: "arrow.down.circle"
        case .link: "link"
        case .location: "mappin.and.ellipse"
        }
    }
}

enum Moment {
    case date(year: Int, month: Int, day: Int)
    case time(hour: Int, minute: Int)
}

enum Source: Equatable {
    case asset(String)
    case url(String)
}

/// A day of the Gregorian calendar, as the protocol speaks of it.
struct Day: Hashable, Sendable {
    var year: Int
    var month: Int
    var day: Int
}

struct Span: Equatable, Sendable {
    var from: Double
    var to: Double
}

struct Period: Equatable, Sendable {
    var from: Day
    var to: Day
}

/// An opaque sRGB colour.
struct Color: Equatable, Sendable {
    var red: UInt8
    var green: UInt8
    var blue: UInt8
}

/// What a node says about itself, one field per property.
struct Props {
    var title = ""
    var detail: String?
    var symbol: Symbol?
    var role = Role.secondary
    var enabled = true
    var opens = false
    var purpose = Purpose.plain
    var text = ""
    var on: Bool?
    var options: [String] = []
    var selected: Int?
    var moment: Moment?
    var range = 0.0...1.0
    var step: Double?
    var amount = 0.0
    var source: Source?
    var span: Span?
    var period: Period?
    var marked: [Day] = []
    var color: Color?
    var font = ""
    var chosen: [Int] = []
    var tokens: [String] = []
}
