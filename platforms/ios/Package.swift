// swift-tools-version: 6.2

import PackageDescription

let package = Package(
    name: "Ferrux",
    platforms: [.iOS(.v18)],
    products: [.library(name: "Ferrux", targets: ["Ferrux"])],
    targets: [
        .systemLibrary(name: "CFerrux"),
        .target(name: "Ferrux", dependencies: ["CFerrux"]),
    ]
)
