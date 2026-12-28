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
        .library(name: "FerruxWeb", targets: ["FerruxWeb"]),
        .library(name: "FerruxVideo", targets: ["FerruxVideo"]),
        .library(name: "FerruxMap", targets: ["FerruxMap"]),
        .library(name: "FerruxLinkPreview", targets: ["FerruxLinkPreview"]),
        .library(name: "FerruxDrawing", targets: ["FerruxDrawing"]),
        // Apart, because it needs the `ferrux-chart` crate in the app.
        .library(name: "FerruxChart", targets: ["FerruxChart"]),
    ] + askFamilies.map {
        .library(name: $0, targets: [$0])
    },
    targets: [
        .systemLibrary(name: "CFerrux"),
        .target(name: "Ferrux", dependencies: ["CFerrux"]),
        .target(
            name: "FerruxWeb",
            dependencies: ["Ferrux"],
            linkerSettings: [.linkedFramework("WebKit")]
        ),
        .testTarget(
            name: "FerruxTests",
            dependencies: ["Ferrux"]
        ),
        .testTarget(
            name: "FerruxWebTests",
            dependencies: ["FerruxWeb"]
        ),
        .testTarget(
            name: "FerruxChartTests",
            dependencies: ["FerruxChart"]
        ),
        .target(
            name: "FerruxVideo",
            dependencies: ["Ferrux"],
            linkerSettings: [.linkedFramework("AVKit")]
        ),
        .target(
            name: "FerruxMap",
            dependencies: ["Ferrux"],
            linkerSettings: [.linkedFramework("MapKit")]
        ),
        .target(
            name: "FerruxLinkPreview",
            dependencies: ["Ferrux"],
            linkerSettings: [.linkedFramework("LinkPresentation")]
        ),
        .target(
            name: "FerruxDrawing",
            dependencies: ["Ferrux"],
            linkerSettings: [.linkedFramework("PencilKit")]
        ),
        .systemLibrary(name: "CFerruxChart"),
        .target(name: "FerruxChart", dependencies: ["CFerruxChart", "Ferrux"]),
    ] + askFamilies.map {
        .target(name: $0, dependencies: ["Ferrux"])
    }
)
