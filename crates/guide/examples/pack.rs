//! Shrinks the published weights to eight bits: cargo run --release -p taccare-guide --example pack -- model.safetensors
//! Model: Snowflake/snowflake-arctic-embed-xs, Apache 2.0.
//! SHA-256 ee789e0b1d6ecbbd5ce37b474af556cc1a1319cee4417d9e3b11f82e90300706
fn main() {
    let raw = std::fs::read(std::env::args().nth(1).expect("path of model.safetensors")).unwrap();
    let t = safetensors::SafeTensors::deserialize(&raw).unwrap();
    let mut out = Vec::new();
    for (name, rows, cols) in taccare_guide::embed::layout() {
        let v: Vec<f32> = t.tensor(&name).unwrap_or_else(|_| panic!("{name}")).data().chunks_exact(4).map(|b| f32::from_le_bytes(b.try_into().unwrap())).collect();
        if rows == 0 {
            v.iter().for_each(|f| out.extend(f.to_le_bytes()));
            continue;
        }
        assert_eq!(v.len(), rows * cols, "{name}");
        let scale: Vec<f32> = v.chunks(cols).map(|r| r.iter().fold(1e-9f32, |m, x| m.max(x.abs())) / 127.0).collect();
        scale.iter().for_each(|f| out.extend(f.to_le_bytes()));
        for (r, s) in v.chunks(cols).zip(&scale) {
            out.extend(r.iter().map(|x| (x / s).round() as i8 as u8));
        }
    }
    let to = concat!(env!("CARGO_MANIFEST_DIR"), "/data/embed.bin");
    std::fs::write(to, &out).unwrap();
    println!("{} bytes in {to}", out.len());
}
