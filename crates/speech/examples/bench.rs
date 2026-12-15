//! Scores dictation by what lands on the card, not by words.
//! cargo run --release -p taccare-speech --example bench -- <model> <wav dir> <lines.txt> [v]
use taccare_core::voice;
fn card(t: &str) -> Vec<String> {
    let h = voice::parse(t);
    let mut v: Vec<String> = h.items.iter().map(|i| format!("{:?} {:?}", i.body, i.hhmm.is_some() || i.ago.is_some())).collect();
    v.sort();
    v
}
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let s = taccare_speech::Speech::load(a[1].as_ref(), voice::SAID).unwrap();
    let lines: Vec<String> = std::fs::read_to_string(&a[3]).unwrap().lines().filter(|l| !l.trim().is_empty()).map(String::from).collect();
    let mut unsure = 0;
    let (mut good, mut n, mut wrong, mut ms, mut by) = (0, 0, 0, 0u128, [[0; 2]; 6]);
    for (i, want) in lines.iter().enumerate() {
        for k in 0..6 {
            let Ok(b) = std::fs::read(format!("{}/{i:02}-{k}.wav", a[2])) else { continue };
            let t = std::time::Instant::now();
            let heard = s.transcribe(&taccare_speech::pcm16(&b[44..]), voice::PROMPT).unwrap();
            ms += t.elapsed().as_millis();
            unsure += usize::from(!heard.sure);
            let heard = if heard.sure { heard.text } else { String::new() };
            let (w, g) = (card(want), card(&heard));
            n += 1;
            by[k][1] += 1;
            if w == g { good += 1; by[k][0] += 1; } else if g.iter().any(|x| !w.contains(x)) { wrong += 1; }
            if a.len() > 4 && w != g { println!("{i:02}-{k} {want}\n     {heard}"); }
        }
    }
    println!("{}: {good}/{n} right on the card, {wrong} put something wrong, {unsure} asked to say again, {} ms each, clean/quick/noise/quick+noise/far/muffled {:?}", a[1].rsplit('/').next().unwrap(), ms / n.max(1) as u128, by.map(|b| b[0]));
}
