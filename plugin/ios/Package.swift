// swift-tools-version:5.3
// iOS half of the TacCare phone plugin.

import PackageDescription

let package = Package(
  name: "tauri-plugin-taccare",
  platforms: [
    .macOS(.v10_13),
    .iOS(.v15),
  ],
  products: [
    .library(
      name: "tauri-plugin-taccare",
      type: .static,
      targets: ["tauri-plugin-taccare"])
  ],
  dependencies: [
    .package(name: "Tauri", path: "../.tauri/tauri-api")
  ],
  targets: [
    .target(
      name: "tauri-plugin-taccare",
      dependencies: [
        .byName(name: "Tauri")
      ],
      path: "Sources")
  ]
)
