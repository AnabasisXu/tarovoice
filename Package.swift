// swift-tools-version: 6.0
import PackageDescription

let package = Package(
    name: "QingYuIME",
    defaultLocalization: "zh-Hans",
    platforms: [
        .macOS(.v14),
        .iOS(.v17)
    ],
    products: [
        .library(name: "QingYuCore", targets: ["QingYuCore"]),
        .executable(name: "QingYuApp", targets: ["QingYuApp"]),
        .executable(name: "qingyu-cli", targets: ["QingYuCLI"])
    ],
    targets: [
        .target(
            name: "QingYuCore",
            path: "Sources/QingYuCore",
            swiftSettings: [
                .swiftLanguageMode(.v5)
            ]
        ),
        .executableTarget(
            name: "QingYuApp",
            dependencies: ["QingYuCore"],
            path: "Sources/QingYuApp",
            resources: [
                .process("Resources")
            ],
            swiftSettings: [
                .swiftLanguageMode(.v5)
            ]
        ),
        .executableTarget(
            name: "QingYuCLI",
            dependencies: ["QingYuCore"],
            path: "Sources/QingYuCLI",
            swiftSettings: [
                .swiftLanguageMode(.v5)
            ]
        ),
        .testTarget(
            name: "QingYuAppTests",
            dependencies: ["QingYuApp", "QingYuCore"],
            path: "Tests/QingYuAppTests",
            swiftSettings: [.swiftLanguageMode(.v5)]
        ),
        .testTarget(
            name: "QingYuCoreTests",
            dependencies: ["QingYuCore"],
            path: "Tests/QingYuCoreTests",
            swiftSettings: [
                .swiftLanguageMode(.v5)
            ]
        )
    ]
)
