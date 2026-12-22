import UIKit

// The numbers are those of crates/protocol/src/vocabulary.rs and prop.rs.

package enum Kind: UInt8 {
    case app, tabs, stack, page, sheet, section, list, row, text, image, field, toggle, choice
    case datePicker, slider, action, menu, confirm, loading, empty, failed, elsewhere
    case web = 70, video = 71, map = 72, linkPreview = 73, drawing = 74, pin = 75
}

package enum Role: UInt8 {
    case primary, secondary, destructive
}

package enum Purpose: UInt8 {
    case plain, email, password, oneTimeCode, number, search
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

package enum Moment {
    case date(year: Int, month: Int, day: Int)
    case time(hour: Int, minute: Int)
}

package enum Source: Equatable {
    case asset(String)
    case url(String)
}

/// A point on the Earth, in degrees. A latitude of 91 cannot be built.
package struct Coordinate: Equatable, Sendable {
    package let latitude: Double
    package let longitude: Double

    package init?(latitude: Double, longitude: Double) {
        guard latitude.isFinite, longitude.isFinite,
              (-90.0...90.0).contains(latitude), (-180.0...180.0).contains(longitude)
        else { return nil }
        self.latitude = latitude
        self.longitude = longitude
    }
}

/// What a node says about itself, one field per property.
package struct Props {
    package var title = ""
    package var detail: String?
    package var symbol: Symbol?
    package var role = Role.secondary
    package var enabled = true
    package var opens = false
    package var purpose = Purpose.plain
    package var text = ""
    package var on = false
    package var options: [String] = []
    package var selected: Int?
    package var moment: Moment?
    package var range = 0.0...1.0
    package var step: Double?
    package var amount = 0.0
    package var source: Source?
    package var address: String?
    package var hosts: [String] = []
    package var persistent = false
    package var playing = false
    package var coordinate: Coordinate?
    package var drawing: Data?
}
