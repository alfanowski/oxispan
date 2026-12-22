// swift-tools-version: 6.2

import PackageDescription

let askFamilies = [
    "FerruxAskUIKit",
    "FerruxAskSafari",
    "FerruxAskPhotos",
    "FerruxAskVision",
    "FerruxAskMessages",
    "FerruxAskSignIn",
    "FerruxAskPasses",
    "FerruxAskLocation",
    "FerruxAskContacts",
    "FerruxAskEvents",
    "FerruxAskMap",
    "FerruxAskPreview",
]

let package = Package(
    name: "Ferrux",
    platforms: [.iOS(.v18)],
    products: [.library(name: "Ferrux", targets: ["Ferrux"])] + askFamilies.map {
        .library(name: $0, targets: [$0])
    },
    targets: [
        .systemLibrary(name: "CFerrux"),
        .target(name: "Ferrux", dependencies: ["CFerrux"]),
    ] + askFamilies.map {
        .target(name: $0, dependencies: ["Ferrux"])
    }
)
