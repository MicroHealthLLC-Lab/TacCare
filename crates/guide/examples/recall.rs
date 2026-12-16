//! How far down the search the right passage is. cargo run --release -p taccare-guide --example recall
fn main() {
    for (n, t) in [("questions", include_str!("../tests/questions.txt")), ("heldout", include_str!("../tests/heldout.txt")), ("fresh", include_str!("../tests/fresh.txt")), ("second", include_str!("../tests/second.txt")), ("messy", include_str!("../tests/messy.txt"))] {
        let (mut all, mut at, mut clear, mut right) = (0, [0; 12], 0, 0);
        for (q, w) in t.lines().filter(|l| !l.starts_with('#') && !l.ends_with("| -")).filter_map(|l| l.split_once(" | ")) {
            let f = taccare_guide::search(q);
            let ok = |s: &str| w.split(", ").any(|x| x.trim() == s);
            all += 1;
            if f.clear() && f.verdict() == taccare_guide::Verdict::Answer { clear += 1; right += ok(f.hits[0].passage.section) as i32 }
            if let Some(p) = f.hits.iter().position(|h| ok(h.passage.section)) { for x in &mut at[p..] { *x += 1 } }
        }
        println!("{n}: {all}; in the first 1, 2, 3...: {at:?}; put forward {clear}, right {right}");
    }
}
