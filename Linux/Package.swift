// swift-tools-version: 6.4
import PackageDescription

let package = Package(
    name: "Orbit",
    products: [
        .executable(name: "orbit", targets: ["orbit"]),
    ],
    targets: [
        .executableTarget(
            name: "orbit",
            path: "src",
            swiftSettings: [
                .enableUpcomingFeature("ApproachableConcurrency"),
                .define("ORBIT_LINUX", .when(platforms: [.linux])),
            ]
        ),
    ]
)
