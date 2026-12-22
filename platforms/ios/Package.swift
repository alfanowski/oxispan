// swift-tools-version: 6.2

import PackageDescription

let package = Package(
    name: "Ferrux",
    platforms: [.iOS(.v18)],
    products: [
        .library(name: "Ferrux", targets: ["Ferrux"]),
        // Apart, because it needs the `ferrux-chart` crate in the app.
        .library(name: "FerruxChart", targets: ["FerruxChart"]),
    ],
    targets: [
        .systemLibrary(name: "CFerrux"),
        .target(name: "Ferrux", dependencies: ["CFerrux"]),
        .systemLibrary(name: "CFerruxChart"),
        .target(name: "FerruxChart", dependencies: ["CFerruxChart", "Ferrux"]),
    ]
)
