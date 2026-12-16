//! Tests what Gemma is asked, off the phone. Writes prompts, and marks the answers that tests/ai/run.py brings back.
//! cargo run --release -p taccare-guide --example ai -- make|grade notes|pick|about|lines <file>
use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::Write;
use taccare_core::{ai, ask, finding, Body};
use taccare_guide::{lines, passages, search, Verdict};

const SETS: [(&str, &str); 6] = [("unseen", include_str!("../tests/unseen.txt")), ("questions", include_str!("../tests/questions.txt")), ("heldout", include_str!("../tests/heldout.txt")), ("fresh", include_str!("../tests/fresh.txt")), ("second", include_str!("../tests/second.txt")), ("messy", include_str!("../tests/messy.txt"))];
fn rows(t: &'static str) -> Vec<(&'static str, &'static str)> {
    t.lines().filter(|l| !l.starts_with('#')).filter_map(|l| l.split_once(" | ")).map(|(a, b)| (a, b.trim())).collect()
}
fn read(file: &str) -> HashMap<String, String> {
    std::fs::read_to_string(file).unwrap().lines().map(|l| serde_json::from_str::<Value>(l).unwrap()).map(|v| (v["id"].as_str().unwrap().into(), v["answer"].as_str().unwrap().into())).collect()
}
/// The AI is asked only when search is not sure, and not about a drug or word the guidelines do not have.
fn asks(q: &str) -> bool {
    let f = search(q);
    !(f.verdict() == Verdict::Answer && f.clear()) && f.verdict() != Verdict::NotMentioned
}
const COLS: &str = include_str!("../../../tests/ai/columns.txt");
const SAID: &str = include_str!("../../../tests/ai/answers.txt");
fn fields(t: &'static str) -> impl Iterator<Item = Vec<&'static str>> { t.lines().filter(|l| !l.starts_with('#')).map(|l| l.split(" | ").collect()) }
fn cols() -> impl Iterator<Item = (&'static str, Vec<String>, &'static str)> { fields(COLS).map(|f| (f[0], f[1].split("; ").map(String::from).collect(), f[2])) }

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let (how, what, file) = (a[0].as_str(), a[1].as_str(), &a[2]);
    let notes = rows(if what == "notes2" { include_str!("../../../tests/ai/unseen.txt") } else { include_str!("../../../tests/ai/notes.txt") });
    let what = what.trim_end_matches('2');
    let mut ask: Vec<(String, String)> = vec![];
    match what {
        "notes" => ask.extend(notes.iter().map(|n| (n.0.to_string(), ai::notes_prompt(n.0)))),
        "cols" => ask.extend(cols().filter_map(|(h, v, _)| Some((h.to_string(), ai::column_prompt(h, &v, &[])?.0)))),
        "said" => ask.extend(fields(SAID).map(|f| (format!("{} {}", f[0], f[2]), ai::answer_prompt(f[0], &f[1].split("; ").map(String::from).collect::<Vec<_>>(), f[2])))),
        "pick" => { let titles: Vec<String> = passages().iter().map(|p| p.contents()).collect(); for (s, t) in SETS.into_iter().filter(|s| s.0 == "unseen" || !file.contains("new")) { ask.extend(rows(t).iter().filter(|q| asks(q.0)).map(|q| (format!("{s}|{}", q.0), ai::pick_prompt(q.0, &titles, "")))) } }
        "about" => for (s, t) in SETS.into_iter().filter(|s| s.0 == "unseen" || !file.contains("new")) { ask.extend(rows(t).iter().filter(|q| asks(q.0)).map(|q| (format!("{s}|{}", q.0), ai::about_prompt(q.0)))) },
        _ => for (s, t) in SETS { ask.extend(rows(t).iter().filter(|q| q.1 != "-").filter_map(|q| { let p = search(q.0).hits[0].passage; let l = lines(p); (l.len() > 1 && q.1.split(", ").any(|w| w == p.section)).then(|| (format!("{s}|{}", q.0), ai::lines_prompt(q.0, p.title, &l))) })) },
    }
    if how == "make" {
        let mut f = std::fs::File::create(file).unwrap();
        for (id, prompt) in ask { writeln!(f, "{}", json!({"id": id, "prompt": prompt})).unwrap(); }
        return;
    }
    let said = read(file);
    let picked = if what == "about" { read(&file.replace("about", "pick")) } else { HashMap::new() };
    match what {
        "cols" => {
            let (mut right, mut wrong, mut missed) = (0, 0, 0);
            for (h, v, want) in cols() {
                let is = ai::column_prompt(h, &v, &[]).and_then(|(_, f)| ai::column_read(&said[h], &f)).map_or("Other", |f| f.label());
                if is == want { right += 1 } else { if is == "Other" { missed += 1 } else { wrong += 1 } println!("{h}: {is}, should be {want}") }
            }
            println!("{right} right, {missed} left for the person, {wrong} wrong");
        }
        "said" => {
            let (mut right, mut wrong, mut missed) = (0, 0, 0);
            for f in fields(SAID) {
                let is = ai::numbers(&said[&format!("{} {}", f[0], f[2])], f[1].split("; ").count()).first().copied().unwrap_or(0);
                if is.to_string() == f[3] { right += 1 } else { if is == 0 { missed += 1 } else { wrong += 1 } println!("{} \"{}\": {is}, should be {}", f[0], f[2], f[3]) }
            }
            println!("{right} right, {missed} asked again, {wrong} wrong guesses");
        }
        "notes" => {
            let (mut want, mut got, mut wrong, mut clean, mut none) = (0, 0, 0, 0, 0);
            for (n, w) in &notes {
                let (must, also) = w.split_once(" + ").unwrap_or((w, ""));
                let must: Vec<&str> = must.split(' ').filter(|x| *x != "-").collect();
                let raw = said.get(*n).cloned().unwrap_or_default();
                let o = ai::notes_read(&raw, n);
                let name = |b: &Body| match b {
                    Body::Note { text } => finding::read(text).first().map_or("?".into(), |f| f.key()),
                    b => ai::code(b).unwrap_or("?").to_string(),
                };
                let codes: Vec<String> = o.iter().map(|o| name(&o.body)).collect();
                // What the fixed words find in the note is on the card already.
                let known: Vec<String> = finding::read(n).iter().map(|f| f.key()).collect();
                let hit = must.iter().any(|m| codes.iter().chain(&known).any(|c| c == m)) || must.is_empty();
                let bad: Vec<&String> = codes.iter().filter(|c| !must.contains(&c.as_str()) && !also.contains(c.as_str())).collect();
                if must.is_empty() { none += 1; clean += bad.is_empty() as i32 } else { want += 1; got += hit as i32 }
                wrong += bad.len();
                if !hit || !bad.is_empty() { println!("{} {n}\n    want {w}  got {codes:?}  raw {:?}", if bad.is_empty() { "missed" } else { "WRONG " }, raw) }
            }
            println!("found {got} of {want}; nothing offered for {clean} of {none} notes with nothing in them; {wrong} wrong in all");
        }
        "about" => for (s, t) in SETS {
            // Put forward as the answer, right; offered among three, right; refused.
            let (mut n, mut off, mut a, mut b) = (0, 0, [0; 4], [0; 4]);
            for (q, w) in rows(t) {
                let ok = |x: &str| w.split(", ").any(|y| y == x);
                let f = search(q);
                let one = f.verdict() == Verdict::Answer && f.clear();
                let three = f.verdict() == Verdict::Answer;
                let was: (bool, Vec<&str>) = (one, if three { f.hits.iter().take(if one { 1 } else { 3 }).map(|h| h.passage.section).collect() } else { vec![] });
                let new = match (said.get(&format!("{s}|{q}")), picked.get(&format!("{s}|{q}"))) {
                    (Some(r), Some(p)) if ai::about_read(r) => { let n: Vec<usize> = ai::numbers(p, 99).iter().map(|n| n - 1).collect(); let (one, v) = taccare_guide::settle(&f, &n); (one, v.iter().map(|h| h.section).collect()) }
                    _ => was.clone(),
                };
                if w == "-" { off += 1 } else { n += 1 }
                for (x, c) in [(&was, &mut a), (&new, &mut b)] {
                    if w == "-" { c[3] += x.1.is_empty() as i32 } else if x.0 { c[0] += 1; c[1] += ok(x.1[0]) as i32 } else { c[2] += x.1.iter().any(|y| ok(y)) as i32 }
                }
                if let Some(r) = said.get(&format!("{s}|{q}")) { println!("  {} {q} [{w}] {:?} -> {:?}  {:?}", if w == "-" { if new.1.is_empty() { "ok   " } else { "TAKEN" } } else if new.1.iter().any(|y| ok(y)) { "ok   " } else { "miss " }, was.1, new.1, r) }
            }
            println!("{s}: {n} asked, {off} off-topic. Search alone: {} put forward, {} right, {} more among three, {} off-topic refused. With the AI: {}, {} right, {} more among three, {} refused", a[0], a[1], a[2], a[3], b[0], b[1], b[2], b[3]);
        },
        _ => for (id, _) in ask {
            let q = id.split_once('|').unwrap().1;
            let p = search(q).hits[0].passage;
            let n = ai::numbers(&said[&id], lines(p).len());
            let (now, ai) = (taccare_guide::lead(q, p), n.first().map(|n| taccare_guide::around(p, n - 1)));
            if ai.as_deref() != Some(&now) { println!("Q {q} [{}]\n  NOW {}\n  AI  {}\n", p.section, now.replace('\n', " / "), ai.map_or("none".into(), |a| a.replace('\n', " / "))) }
        },
    }
    let _ = ask::NOT_THERE;
}
