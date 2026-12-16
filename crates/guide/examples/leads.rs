//! Prints what Chat reads aloud for every test question, to be read by a person.
fn main() {
    for (name, f) in [("questions", include_str!("../tests/questions.txt")), ("heldout", include_str!("../tests/heldout.txt")), ("fresh", include_str!("../tests/fresh.txt")), ("second", include_str!("../tests/second.txt"))] {
        let (mut n, mut top, mut clear, mut sure, mut three) = (0, 0, 0, 0, 0);
        for l in f.lines().filter(|l| !l.starts_with('#') && !l.ends_with("| -")) {
            let Some((q, want)) = l.split_once(" | ") else { continue };
            let r = taccare_guide::search(q);
            let p = r.hits[0].passage;
            let ok = want.split(", ").any(|w| w.trim() == p.section);
            n += 1;
            top += ok as i32;
            clear += r.clear() as i32;
            sure += (r.clear() && ok) as i32;
            three += r.hits.iter().take(3).any(|h| want.split(", ").any(|w| w.trim() == h.passage.section)) as i32;
            let next: Vec<f32> = r.hits.iter().take(2).map(|h| h.score).collect();
            println!("{} {q}\n     [{} {}] {next:.3?} {}", match (ok, r.clear()) { (true, true) => "+", (true, false) => "+ asks", (false, false) => "asks", _ => "WRONG" }, p.section, p.title, taccare_guide::lead(q, p).replace('\n', " / ").chars().take(230).collect::<String>());
        }
        println!("{name}: {n} questions, right in first three {three}, first {top}, put forward as the answer {clear}, of those right {sure}");
    }
}
