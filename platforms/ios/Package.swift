// swift-tools-version: 6.2

import PackageDescription

let askFamilies = [
    "OxispanAskSafari",
    "OxispanAskPhotos",
    "OxispanAskVision",
    "OxispanAskMessages",
    "OxispanAskSignIn",
    "OxispanAskPasses",
    "OxispanAskLocation",
    "OxispanAskContacts",
    "OxispanAskEvents",
    "OxispanAskMap",
    "OxispanAskPreview",
]

let package = Package(
    name: "Oxispan",
    platforms: [.iOS(.v18)],
    products: [
        .library(name: "Oxispan", targets: ["Oxispan"]),
        .library(name: "OxispanWeb", targets: ["OxispanWeb"]),
        .library(name: "OxispanVideo", targets: ["OxispanVideo"]),
        .library(name: "OxispanMap", targets: ["OxispanMap"]),
        .library(name: "OxispanLinkPreview", targets: ["OxispanLinkPreview"]),
        .library(name: "OxispanDrawing", targets: ["OxispanDrawing"]),
    ] + askFamilies.map {
        .library(name: $0, targets: [$0])
    },
    targets: [
        .systemLibrary(name: "COxispan"),
        .target(name: "Oxispan", dependencies: ["COxispan"]),
        .target(
            name: "OxispanWeb",
            dependencies: ["Oxispan"],
            linkerSettings: [.linkedFramework("WebKit")]
        ),
        .testTarget(
            name: "OxispanTests",
            dependencies: ["Oxispan"]
        ),
        .testTarget(
            name: "OxispanWebTests",
            dependencies: ["OxispanWeb"]
        ),
        .target(
            name: "OxispanVideo",
            dependencies: ["Oxispan"],
            linkerSettings: [.linkedFramework("AVKit")]
        ),
        .target(
            name: "OxispanMap",
            dependencies: ["Oxispan"],
            linkerSettings: [.linkedFramework("MapKit")]
        ),
        .target(
            name: "OxispanLinkPreview",
            dependencies: ["Oxispan"],
            linkerSettings: [.linkedFramework("LinkPresentation")]
        ),
        .target(
            name: "OxispanDrawing",
            dependencies: ["Oxispan"],
            linkerSettings: [.linkedFramework("PencilKit")]
        ),
    ] + askFamilies.map {
        .target(name: $0, dependencies: ["Oxispan"])
    }
)
