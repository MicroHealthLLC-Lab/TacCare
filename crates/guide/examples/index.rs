//! Turns the guideline passages into vectors: cargo run --release -p taccare-guide --example index
fn main() {
    let b = taccare_guide::index_bytes();
    std::fs::write(concat!(env!("CARGO_MANIFEST_DIR"), "/data/guide.vec"), &b).unwrap();
    println!("{} passages, {} vectors, {} bytes", taccare_guide::passages().len(), (b.len() - 8) / (taccare_guide::embed::D + 1), b.len());
}
