use taccare_guide::embed::{passage, question};

/// The scores printed on the model's own page. Eight-bit weights move them a little.
#[test]
fn the_published_examples_come_out_the_same() {
    let dot = |a: [f32; 384], b: [f32; 384]| a.iter().zip(&b).map(|(x, y)| x * y).sum::<f32>();
    for (q, d, want) in [("what is snowflake?", "The Data Cloud!", 0.57515126), ("what is snowflake?", "Mexico City of Course!", 0.45798576), ("Where can I get the best tacos?", "Mexico City of Course!", 0.5636022), ("Where can I get the best tacos?", "The Data Cloud!", 0.5044898)] {
        let got = dot(question(q), passage(d));
        println!("{got:.4} {want:.4} {q} / {d}");
        assert!((got - want).abs() < 0.02, "{q} / {d}: {got}, published {want}");
    }
}

use taccare_guide::{lead, cited, index_is_current, passages, search, Verdict};

#[test]
fn the_vectors_belong_to_this_text() {
    assert!(index_is_current(), "run: cargo run --release -p taccare-guide --example index");
    // 50 cut from the guidelines, 3 from Supplement A.
    assert_eq!(passages().len(), 53);
}

/// Right passage in the first three, real questions answered, the rest kept out.
fn grade(file: &str, right: f32, answered: f32, refused: f32) {
    let (mut on, mut hit, mut ans, mut off, mut kept) = (0, 0, 0, 0, 0);
    for l in file.lines().filter(|l| !l.starts_with('#')) {
        let (q, want) = l.split_once(" | ").unwrap();
        let f = search(q);
        if want.trim() == "-" {
            off += 1;
            kept += (f.verdict() != Verdict::Answer) as i32;
        } else {
            on += 1;
            hit += f.hits.iter().take(3).any(|h| want.split(", ").any(|w| w.trim() == h.passage.section)) as i32;
            ans += (f.verdict() == Verdict::Answer) as i32;
        }
    }
    let p = |a: i32, b: i32| a as f32 / b as f32;
    println!("right {hit}/{on}, answered {ans}/{on}, refused {kept}/{off}");
    assert!(p(hit, on) >= right && p(ans, on) >= answered && p(kept, off) >= refused);
}
#[test]
fn questions_find_their_passage_and_the_rest_are_refused() {
    grade(include_str!("questions.txt"), 0.97, 0.97, 0.95);
    grade(include_str!("heldout.txt"), 0.95, 0.9, 0.88);
    grade(include_str!("fresh.txt"), 0.95, 0.75, 0.78);
}

#[test]
fn what_is_put_forward_as_the_answer_is_nearly_always_right() {
    let (mut n, mut right) = (0, 0);
    for l in [include_str!("questions.txt"), include_str!("heldout.txt"), include_str!("fresh.txt"), include_str!("second.txt")].iter().flat_map(|f| f.lines()).filter(|l| !l.starts_with('#') && !l.ends_with("| -")) {
        let (q, want) = l.split_once(" | ").unwrap();
        let f = search(q);
        if f.clear() {
            n += 1;
            right += want.split(", ").any(|w| w.trim() == f.hits[0].passage.section) as i32;
        }
    }
    println!("{right} of {n}");
    assert!(n > 120 && right as f32 / n as f32 > 0.97);
}

#[test]
fn a_drug_the_guidelines_do_not_have_never_gets_a_dose() {
    for d in ["fentanyl", "morphine", "ibuprofen", "aspirin", "epinephrine", "naloxone", "atropine", "insulin", "percocet", "adenosine", "oxycodone", "zofranol", "vancomycin", "haloperidol"] {
        for q in [format!("How much {d} do I give?"), format!("What is the dose of {d}?"), format!("{d} dose IV")] {
            let f = search(&q);
            assert_ne!(f.verdict(), Verdict::Answer, "{q} gave {}", f.hits[0].passage.title);
        }
    }
}

#[test]
fn every_step_of_the_walk_opens_its_passage() {
    let src = include_str!("../../core/src/walk.rs");
    let mut n = 0;
    for c in src.split('"').filter(|s| (s.starts_with("Field Care ") || s.starts_with("Under Fire ")) && s.len() < 16) {
        n += 1;
        assert!(!cited(c).is_empty(), "{c} opens nothing");
    }
    assert!(n > 80, "{n}");
    assert_eq!(cited("Field Care 6a").len(), 4);
    assert_eq!(cited("Field Care 8f")[0].section, "8e-f");
    assert_eq!(cited("Field Care 15b")[0].section, "14-15d");
}

#[test]
fn a_dose_is_shown_with_its_condition_and_alternatives() {
    for q in ["Can I give ketamine for pain?", "ketamine dose IM"] {
        let f = search(q);
        let l = taccare_guide::lead(q, f.hits[0].passage);
        println!("{l}\n");
        assert!(l.contains("cannot stay in the fight") && l.contains("100 mg IM") && l.contains("IV or IO"), "{l}");
    }
}

#[test]
fn every_suggestion_opens_its_passage() {
    let src = include_str!("../../core/src/advice.rs");
    let cites: std::collections::BTreeSet<&str> = src.split('"').filter(|s| s.len() < 24 && (s.starts_with("Field Care ") || s.starts_with("Under Fire ") || s.starts_with("Evacuation Care ") || s.starts_with("Supplement "))).collect();
    assert!(cites.len() > 15, "{cites:?}");
    for c in cites.into_iter().chain(["Supplement A2"]) {
        assert!(!cited(c).is_empty(), "{c} opens nothing");
    }
    assert!(cited("Supplement A2")[0].text.contains("will only survive with immediate surgery"));
}

#[test]
fn triage_questions_find_the_supplement() {
    for (q, want) in [("What does urgent mean for evacuation?", "A2"), ("Who do I evacuate first?", "A2"), ("What is the difference between priority and routine?", "A2"), ("How do I triage several casualties?", "A1"), ("How often do I check the evacuation category again?", "A3-5")] {
        let f = search(q);
        assert!(f.verdict() == Verdict::Answer && f.hits.iter().take(3).any(|h| h.passage.section == want), "{q}: {:?}", f.hits.iter().take(3).map(|h| h.passage.section).collect::<Vec<_>>());
    }
}

#[test]
fn a_heading_is_never_the_answer() {
    for (q, want) in [("How much TXA do I give?", "2 gm"), ("When is it too late for TXA?", "3 hours"), ("I did the needle and he is not better", "second NDC")] {
        let l = lead(q, search(q).hits[0].passage);
        assert!(l.contains(want), "{q}: {l}");
    }
}
