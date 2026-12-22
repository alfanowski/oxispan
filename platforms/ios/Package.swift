// swift-tools-version: 6.2

import PackageDescription

let askFamilies = [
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
    products: [
        .library(name: "Ferrux", targets: ["Ferrux"]),
        // Apart, because it needs the `ferrux-chart` crate in the app.
        .library(name: "FerruxChart", targets: ["FerruxChart"]),
    ] + askFamilies.map {
        .library(name: $0, targets: [$0])
    },
    targets: [
        .systemLibrary(name: "CFerrux"),
        .target(name: "Ferrux", dependencies: ["CFerrux"]),
        .systemLibrary(name: "CFerruxChart"),
        .target(name: "FerruxChart", dependencies: ["CFerruxChart", "Ferrux"]),
    ] + askFamilies.map {
        .target(name: $0, dependencies: ["Ferrux"])
    }
)
