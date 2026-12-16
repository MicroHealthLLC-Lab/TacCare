//! Times short answers: cargo run --release --example short -- <model> <dir of wav> <prompt>
use std::time::Instant;
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let s = taccare_speech::Speech::load(a[0].as_ref(), taccare_core::voice::SAID).unwrap();
    let mut f: Vec<_> = std::fs::read_dir(&a[1]).unwrap().map(|e| e.unwrap().path()).collect();
    f.sort();
    for p in f {
        let b = std::fs::read(&p).unwrap();
        let mut pcm = vec![0.0; 8000];
        pcm.extend(taccare_speech::pcm16(&b[44..]));
        pcm.extend(vec![0.0; 12000]);
        let t = Instant::now();
        let r = s.transcribe(&pcm, &a[2]).unwrap();
        println!("{:5} ms  {:12} sure {:5} {}", t.elapsed().as_millis(), p.file_stem().unwrap().to_string_lossy(), r.sure, r.text);
    }
}
