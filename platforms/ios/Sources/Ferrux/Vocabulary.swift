import UIKit

// The numbers are those of crates/protocol/src/vocabulary.rs and prop.rs.

package enum Kind: UInt8, Sendable {
    case app, tabs, stack, page, sheet, section, list, row, text, image, field, toggle, choice
    case datePicker, slider, action, menu, confirm, loading, empty, failed, elsewhere
    case grid = 22, carousel = 23, pages = 24, split = 25
    case editor = 26, search = 27, stepper = 28, rangeSlider = 29, dateRange = 30, calendar = 31
    case colorPicker = 32, fontPicker = 33, filters = 34, tokens = 35
    case progress = 36, notice = 37, paste = 38, ask = 60
    case web = 70, video = 71, map = 72, linkPreview = 73, drawing = 74, pin = 75
    case custom = 100

    /// Whether iOS has a native component for this word. A word it lacks shows
    /// the child of its `Elsewhere`, through the one rule in `Node.presented`.
    package var hasIOSComponent: Bool {
        switch self {
        case .rangeSlider, .dateRange: false
        default: true
        }
    }
}

package enum Role: UInt8 {
    case primary, secondary, destructive
}

package enum Purpose: UInt8 {
    case plain, email, password, oneTimeCode, number, search
}

/// Which property an op sets or clears. Tags are those of crates/protocol/src/prop.rs.
package enum PropKey: UInt8, CaseIterable, Sendable {
    case title = 0
    case detail
    case symbol
    case role
    case enabled
    case opens
    case purpose
    case text
    case on
    case options
    case selected
    case moment
    case range
    case amount
    case source
    case badge
    case refreshing
    case tip
    case span
    case period
    case marked
    case color
    case font
    case chosen
    case tokens = 40
    case request = 50
    case address = 70
    case hosts
    case persistent
    case playing
    case coordinate
    case drawing
    case component = 90
    case data
}

package enum Symbol: UInt8 {
    case add, edit, delete, search, share, settings, person, retry, home, document, calendar
    case favorite, notifications, camera, more, done, info, download, link, location

    package var image: UIImage? { UIImage(systemName: name) }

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

package enum Moment: Equatable {
    case date(year: Int, month: Int, day: Int)
    case time(hour: Int, minute: Int)
}

package enum Source: Equatable {
    case asset(String)
    case url(String)
}

/// A day of the Gregorian calendar, as the protocol speaks of it.
package struct Day: Hashable, Sendable {
    package var year: Int
    package var month: Int
    package var day: Int

    package init(year: Int, month: Int, day: Int) {
        (self.year, self.month, self.day) = (year, month, day)
    }

    /// Whether `year`, `month`, `day` name a day of the Gregorian calendar.
    package static func exists(year: Int, month: Int, day: Int) -> Bool {
        let leap = year.isMultiple(of: 4) && (!year.isMultiple(of: 100) || year.isMultiple(of: 400))
        let days: Int
        switch month {
        case 1, 3, 5, 7, 8, 10, 12: days = 31
        case 4, 6, 9, 11: days = 30
        case 2: days = leap ? 29 : 28
        default: return false
        }
        return (1...days).contains(day)
    }
}

/// A time of day, to the minute.
package struct Time: Equatable, Sendable {
    package var hour: Int
    package var minute: Int

    package init(hour: Int, minute: Int) {
        (self.hour, self.minute) = (hour, minute)
    }
}

/// A point on the Earth, in degrees.
package struct Coordinate: Equatable, Sendable {
    package let latitude: Double
    package let longitude: Double

    package init?(latitude: Double, longitude: Double) {
        guard latitude.isFinite, longitude.isFinite,
              (-90.0...90.0).contains(latitude),
              (-180.0...180.0).contains(longitude)
        else { return nil }
        (self.latitude, self.longitude) = (latitude, longitude)
    }
}

package struct Span: Equatable, Sendable {
    package var from: Double
    package var to: Double
}

package struct Period: Equatable, Sendable {
    package var from: Day
    package var to: Day
}

/// An opaque sRGB colour.
package struct Color: Equatable, Sendable {
    package var red: UInt8
    package var green: UInt8
    package var blue: UInt8
}

/// What a node says about itself, one field per property.
package struct Props: Equatable {
    package var title = ""
    package var detail: String?
    package var symbol: Symbol?
    package var role = Role.secondary
    package var enabled = true
    package var opens = false
    package var purpose = Purpose.plain
    package var text = ""
    package var on: Bool?
    package var options: [String] = []
    package var selected: Int?
    package var moment: Moment?
    package var range = 0.0...1.0
    package var step: Double?
    package var amount = 0.0
    package var source: Source?
    package var badge: Int?
    package var refreshing: Bool?
    package var tip: String?
    package var span: Span?
    package var period: Period?
    package var marked: [Day] = []
    package var color: Color?
    package var font = ""
    package var chosen: [Int] = []
    package var tokens: [String] = []
    package var address: String?
    package var hosts: [String] = []
    package var persistent = false
    package var playing = false
    package var coordinate: Coordinate?
    package var drawing: Data?
    package var request: AskRequest?
    package var component = ""
    package var data = WireValue.list([])

    /// The badge as it is written, or nothing for zero.
    package var badgeText: String? { badge.flatMap { $0 > 0 ? "\($0)" : nil } }
}
