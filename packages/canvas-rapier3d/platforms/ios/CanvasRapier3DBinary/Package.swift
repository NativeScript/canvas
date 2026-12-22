// swift-tools-version:5.9
//
// CanvasRapier3D.xcframework as a SwiftPM binary target, referenced by local path from this
// plugin's nativescript.config.ts. In the repo it points at a framework built into this
// directory by tools/scripts/build-physics-apple.sh.
// npm_release.yml uploads the framework to the GitHub release and rewrites the target
// to its url + checksum, so the npm package ships only this file.
import PackageDescription

let package = Package(
    name: "CanvasRapier3DBinary",
    platforms: [.iOS(.v12), .macCatalyst(.v14), .tvOS(.v13), .visionOS(.v1)],
    products: [
        .library(name: "CanvasRapier3D", targets: ["CanvasRapier3D"]),
    ],
    targets: [
        .binaryTarget(name: "CanvasRapier3D", path: "CanvasRapier3D.xcframework"),
    ]
)
