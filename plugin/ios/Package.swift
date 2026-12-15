// swift-tools-version:5.5
// iOS half of the TacCare phone plugin.

import PackageDescription

let package = Package(
  name: "tauri-plugin-taccare",
  platforms: [
    .macOS(.v10_15),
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
    .target(name: "CLiteRTLM", path: "CLiteRTLM", exclude: ["LICENSE"]),
    .target(
      name: "tauri-plugin-taccare",
      dependencies: [
        .byName(name: "Tauri"), "CLiteRTLM",
      ],
      path: "Sources")
  ]
)
