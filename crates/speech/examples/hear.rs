//! hear MODEL FILE.wav...   Transcribe 16 kHz mono WAV files and show what the card would get.
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let s = taccare_speech::Speech::load(a[0].as_ref(), taccare_core::voice::SAID).unwrap();
    for f in &a[1..] {
        let pcm = taccare_speech::pcm16(&std::fs::read(f).unwrap()[44..]);
        let t = std::time::Instant::now();
        let text = s.transcribe(&pcm, taccare_core::voice::PROMPT).unwrap();
        println!("{f} {:.1}s audio, {} ms\n  heard: {text:?}", pcm.len() as f32 / 16000.0, t.elapsed().as_millis());
    }
}
