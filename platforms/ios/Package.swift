// swift-tools-version: 6.2

import PackageDescription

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
    ],
    targets: [
        .systemLibrary(name: "CFerrux"),
        .target(name: "Ferrux", dependencies: ["CFerrux"]),
        .target(
            name: "FerruxWeb",
            dependencies: ["Ferrux"],
            linkerSettings: [.linkedFramework("WebKit")]
        ),
        .testTarget(
            name: "FerruxWebTests",
            dependencies: ["FerruxWeb"]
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
    ]
)
