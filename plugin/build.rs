// The web view can call nothing here. Only the Rust side of TacCare talks to this plugin.
const COMMANDS: &[&str] = &[];
fn main() {
    // The photo model's library. The app embeds the same file: see bundle.iOS.frameworks.
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("ios") {
        let sim = std::env::var("TARGET").is_ok_and(|t| t.ends_with("-sim"));
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../src-tauri/vendor/CLiteRTLM.xcframework").join(if sim { "ios-arm64-simulator" } else { "ios-arm64" });
        assert!(dir.exists(), "Run scripts/get-ios-engine.sh first.");
        println!("cargo:rustc-link-search=framework={}", dir.display());
        println!("cargo:rustc-link-lib=framework=CLiteRTLM");
    }
    tauri_plugin::Builder::new(COMMANDS).android_path("android").ios_path("ios").build();
}
