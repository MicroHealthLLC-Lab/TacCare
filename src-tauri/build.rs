fn main() {
    let model = "../models/ggml-tiny.en-q8_0.bin";
    println!("cargo:rerun-if-changed={model}");
    assert!(std::path::Path::new(model).exists(), "Speech model missing. Run scripts/get-models.sh first.");
    tauri_build::build()
}
