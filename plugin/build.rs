// The web view can call nothing here. Only the Rust side of TacCare talks to this plugin.
const COMMANDS: &[&str] = &[];
fn main() {
    tauri_plugin::Builder::new(COMMANDS).android_path("android").ios_path("ios").build();
}
