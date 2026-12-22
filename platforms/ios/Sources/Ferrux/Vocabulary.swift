import UIKit

// The numbers are those of crates/protocol/src/vocabulary.rs and prop.rs.

enum Kind: UInt8 {
    case app, tabs, stack, page, sheet, section, list, row, text, image, field, toggle, choice
    case datePicker, slider, action, menu, confirm, loading, empty, failed, elsewhere
    case grid = 22, carousel = 23, pages = 24, split = 25, progress = 36, notice = 37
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
    var on = false
    var options: [String] = []
    var selected: Int?
    var moment: Moment?
    var range = 0.0...1.0
    var step: Double?
    var amount = 0.0
    var source: Source?
    var badge: Int?
    var refreshing: Bool?
    var tip: String?

    /// The badge as it is written, or nothing for zero.
    var badgeText: String? { badge.flatMap { $0 > 0 ? "\($0)" : nil } }
}
