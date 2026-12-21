// swift-tools-version: 6.0
import PackageDescription

let package = Package(
    name: "WurdaFFITests",
    platforms: [
        .iOS(.v16),
        .macOS(.v13),
        .watchOS("27.0"),
    ],
    products: [
        .library(
            name: "WurdaFFIBridge",
            targets: ["WurdaFFIBridge"]
        ),
    ],
    targets: [
        .binaryTarget(
            name: "WurdaFFI",
            path: "WurdaFFI.xcframework"
        ),
        .target(
            name: "WurdaFFIBridge",
            dependencies: ["WurdaFFI"],
            path: "Sources/WurdaFFIBridge"
        ),
        .testTarget(
            name: "WurdaFFITests",
            dependencies: ["WurdaFFIBridge"],
            path: "Tests/WurdaFFITests"
        ),
    ]
)
