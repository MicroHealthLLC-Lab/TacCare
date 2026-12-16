//! Prints how each test question does.
fn main() {
    let arg = std::env::args().nth(1).unwrap_or_default();
    let t = if arg == "x" { include_str!("../tests/heldout.txt") } else if arg == "y" { include_str!("../tests/fresh.txt") } else { include_str!("../tests/questions.txt") };
    let (mut top1, mut top3, mut n) = (0, 0, 0);
    let (mut refused, mut offs, mut lost) = (0, 0, 0);
    for l in t.lines().filter(|l| !l.starts_with('#')) {
        let (q, want) = l.split_once(" | ").unwrap();
        let f = taccare_guide::search(q);
        let want: Vec<&str> = want.split(", ").map(str::trim).collect();
        let got: Vec<&str> = f.hits.iter().take(3).map(|h| h.passage.section).collect();
        let off = want == ["-"];
        let place = got.iter().position(|g| want.contains(g));
        if !off { n += 1; top1 += (place == Some(0)) as i32; top3 += place.is_some() as i32; }
        let v = f.verdict();
        if off { offs += 1; refused += (v != taccare_guide::Verdict::Answer) as i32; } else { lost += (v != taccare_guide::Verdict::Answer) as i32; }
        println!("{v:?} {} {:.3} {:.3} {:.2} {:?} {:?} {q}", if off { "OFF" } else if place.is_some() { "on " } else { "BAD" }, f.hits[0].score, f.closeness, f.coverage, f.unknown, got);
    }
    println!("first {top1}/{n}, first three {top3}/{n}; kept back {refused}/{offs} off topic, and {lost} real questions");
}
