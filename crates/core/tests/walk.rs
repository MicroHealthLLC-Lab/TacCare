//! Every way through the walk must end, say where it comes from, and stay inside what the
//! guidelines and the person's training allow.
use std::collections::{HashMap, HashSet};
use taccare_core::walk::{self, hear, Heard, Kind, Number, Prompt, Walk};
use taccare_core::*;

struct Rng(u64);
impl Rng {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % n as u64) as usize
    }
}

fn ev(n: usize, body: Body) -> Event {
    Event { id: format!("e{n}"), casualty: "c".into(), at: n as i64 * 1000, recorded: n as i64 * 1000, author: Author::default(), device: "d".into(), method: Method::Tap, confirmed: true, check: None, body }
}
fn clock(_: Ms) -> String {
    "14:32".into()
}
struct Run {
    log: Vec<Event>,
    role: &'static str,
}
impl Run {
    fn new(role: &'static str, before: Vec<Body>) -> Run {
        let mut r = Run { log: vec![], role };
        before.into_iter().for_each(|b| r.add(b));
        r.add(Body::Walk { ask: walk::START.into(), pick: String::new(), wrote: vec![] });
        r
    }
    fn add(&mut self, b: Body) {
        self.log.push(ev(self.log.len(), b));
    }
    fn at(&self) -> Walk {
        walk::state(&self.log, self.role, self.log.len() as i64 * 1000, &clock)
    }
    fn prompt(&self) -> Prompt {
        self.at().now.expect("a walk always has a next question")
    }
    fn pick(&mut self, p: &Prompt, k: &str) {
        assert!(p.accepts(k), "{} has no {k}", p.id);
        p.writes(k).into_iter().for_each(|b| self.add(b));
        self.add(Body::Walk { ask: p.id.clone(), pick: k.into(), wrote: vec![] });
    }
    /// Answer by question id; anything not listed gets `no`, `done` or the first choice.
    fn go(&mut self, answers: &[(&str, &str)], until: &str) -> Vec<Prompt> {
        let a: HashMap<_, _> = answers.iter().copied().collect();
        let mut seen = vec![];
        for _ in 0..200 {
            let p = self.prompt();
            if p.id == until {
                return seen;
            }
            let k = a.get(p.id.as_str()).map(|s| s.to_string()).unwrap_or_else(|| ["no", "done", "next", "none"].iter().find(|k| p.accepts(k)).map_or_else(|| p.choices[0].key.clone(), |k| k.to_string()));
            self.pick(&p, &k);
            seen.push(p);
        }
        panic!("never reached {until}, at {}", self.prompt().id);
    }
}
fn ids(v: &[Prompt]) -> Vec<&str> {
    v.iter().map(|p| p.id.as_str()).collect()
}

const ROLES: [&str; 4] = ["asm", "cls", "medic", "physician"];

#[test]
fn every_path_ends_cites_its_source_and_stays_within_training() {
    let mut r = Rng(0x9e37_79b9_7f4a_7c15);
    let mut seen: HashMap<&str, HashSet<String>> = HashMap::new();
    let mut longest = 0;
    for i in 0..1600 {
        let role = ROLES[i % 4];
        let mut run = Run::new(role, vec![]);
        let (mut asked, mut n) = (HashSet::new(), 0);
        loop {
            let p = run.prompt();
            n += 1;
            assert!(n < 230, "does not end: {}", p.id);
            assert!(asked.insert(p.id.clone()), "asked twice: {}", p.id);
            assert!(!p.title.is_empty() && !p.choices.is_empty(), "{}", p.id);
            let (phase, sec) = p.cite.rsplit_once(' ').unwrap();
            let num: u8 = sec.trim_end_matches(char::is_alphabetic).parse().unwrap();
            assert!(phase == "Under Fire" && (1..=7).contains(&num) || phase == "Field Care" && (1..=20).contains(&num), "{}", p.cite);
            seen.entry(role).or_default().insert(p.id.trim_start_matches(|c: char| c.is_alphabetic()).to_string() + &p.id);
            if p.id == "n2" {
                break;
            }
            let k = match p.number {
                Some(k) if r.below(3) > 0 => (k.range().0 as usize + r.below((k.range().1 - k.range().0 + 1) as usize)).to_string(),
                _ => p.choices[r.below(p.choices.len())].key.clone(),
            };
            run.pick(&p, &k);
        }
        longest = longest.max(n);
        let c = Card::build(&run.log);
        let has = |p: Proc| c.procs.iter().any(|x| x.proc == p);
        let med = |n: &str| c.meds.iter().any(|m| m.name == n);
        if matches!(role, "asm" | "cls") {
            for p in [Proc::PelvicBinder, Proc::TqJunctional, Proc::Cric, Proc::IvAccess, Proc::IoAccess] {
                assert!(!has(p), "{role} was walked through {p:?}");
            }
            assert!(!med("TXA") && !med("Ketamine") && !med("Ceftriaxone"));
        }
        if role == "asm" {
            assert!(!has(Proc::NeedleD) && !has(Proc::ChestSeal) && !has(Proc::Npa) && !has(Proc::Splint) && !med("Cefadroxil"));
        }
        let gut = c.wounds.iter().any(|w| w.kind.as_deref() == Some("Evisceration"));
        let first_mind = c.vitals.iter().find_map(|v| v.2.avpu);
        let allergic = c.notes.iter().any(|n| n.2.starts_with("Has a drug allergy"));
        let oral = c.meds.iter().any(|m| m.route.as_deref() == Some("PO"));
        assert!(!(oral && (gut || c.tbi || first_mind != Some(Avpu::A))), "gave pills to someone who must not swallow");
        assert!(!(allergic && !c.meds.iter().all(|m| m.name == "TXA")), "gave a drug after an allergy");
        // Nobody in shock has a tourniquet changed to a dressing.
        let shock = first_mind != Some(Avpu::A) || c.notes.iter().any(|n| n.2 == "Radial pulse weak" || n.2 == "Radial pulse absent");
        assert!(!(shock && c.tqs.values().any(|t| t.last == TqAction::Converted)));
    }
    eprintln!("longest walk {longest}, questions per role {:?}", seen.iter().map(|(k, v)| (*k, v.len())).collect::<Vec<_>>());
}

#[test]
fn a_leg_wound_the_usual_way() {
    let mut w = Run::new("cls", vec![]);
    let v = w.go(&[("m1", "yes"), ("m1.where", "LLeg"), ("m1.tqok", "yes"), ("avpu", "A"), ("radial", "strong"), ("mech", "Gsw"), ("a.clear", "yes"), ("p.pain", "6"), ("z.evac", "Priority")], "n1");
    assert_eq!(&ids(&v)[..7], ["fire", "m1", "m1.where", "m1.tq", "m1.tqok", "m2", "m.mark"]);
    let c = Card::build(&w.log);
    assert!(c.tqs[&body::Limb::LLeg].on());
    assert_eq!(c.evac, Some(Evac::Priority));
    assert!(c.mechanisms.contains(&Mechanism::Gsw));
    assert_eq!(c.meds.iter().map(|m| m.name.as_str()).collect::<Vec<_>>(), ["Acetaminophen", "Meloxicam", "Suzetrigine", "Cefadroxil"]);
    assert!(v.len() < 45, "{} questions is too many for one leg wound", v.len());
    eprintln!("{} steps: {:?}", v.len(), ids(&v));
}

#[test]
fn it_reads_the_card_first() {
    let mut w = Run::new("cls", vec![Body::Tq { limb: body::Limb::RLeg, action: TqAction::Applied, kind: None }, Body::Mechanism { value: Mechanism::Ied, on: true, text: None }, Body::Identity { id: Identity { allergies: Some("Penicillin".into()), ..Default::default() } }]);
    w.go(&[], "m.had.RLeg");
    assert!(w.prompt().title.contains("right leg since 14:32"), "{}", w.prompt().title);
    let v = w.go(&[("m.had.RLeg", "yes"), ("avpu", "A"), ("radial", "strong"), ("a.clear", "yes"), ("p.pain", "8")], "n1");
    assert!(!ids(&v).contains(&"mech"), "asked what the card already says");
    assert!(ids(&v).contains(&"p.allergy"));
    assert!(Card::build(&w.log).meds.is_empty());
}

#[test]
fn a_stopped_walk_goes_on_where_it_was_and_back_takes_one_answer_away() {
    let mut w = Run::new("medic", vec![]);
    w.go(&[("m1", "yes"), ("m1.where", "groin")], "m1.junc");
    assert_eq!(w.at().trail.last().unwrap().1, "Groin");
    let last = w.at().trail.last().unwrap().2.clone();
    w.add(Body::Void { target: last });
    assert_eq!(w.prompt().id, "m1.where");
    // The next person, with less training, picks it up.
    w.role = "cls";
    let p = w.prompt();
    w.pick(&p, "groin");
    assert_eq!(w.prompt().id, "m1.pack");
    assert_eq!(w.prompt().timer, Some(180));
}

#[test]
fn no_signs_of_life() {
    let mut w = Run::new("cls", vec![]);
    let v = w.go(&[("avpu", "U"), ("radial", "none"), ("life", "no"), ("k.torso", "yes"), ("k.back", "no")], "n1");
    assert!(ids(&v).contains(&"k.both") && ids(&v).contains(&"k.stop") && !ids(&v).contains(&"h.warm"));
    assert_eq!(Card::build(&w.log).procs.iter().filter(|p| p.proc == Proc::NeedleD).count(), 2);
}

#[test]
fn saying_a_button_picks_it() {
    let mut r = Rng(77);
    let mut bad = HashSet::new();
    for i in 0..200 {
        let mut run = Run::new(ROLES[i % 4], vec![]);
        for _ in 0..200 {
            let p = run.prompt();
            if p.id == "n2" {
                break;
            }
            for c in &p.choices {
                for said in [c.label.clone(), format!("Uh, {}.", c.label.to_lowercase())] {
                    if hear(&p, &said) != Heard::Pick(c.key.clone()) {
                        bad.insert(format!("{}: \"{said}\" gave {:?}", p.id, hear(&p, &said)));
                    }
                }
            }
            let k = p.choices[r.below(p.choices.len())].key.clone();
            run.pick(&p, &k);
        }
    }
    assert!(bad.is_empty(), "{bad:#?}");
}

#[test]
fn people_do_not_speak_like_buttons() {
    let mut w = Run::new("cls", vec![]);
    w.go(&[], "m1");
    let p = w.prompt();
    let pick = |p: &Prompt, t: &str| match hear(p, t) { Heard::Pick(k) => k, h => format!("{h:?}") };
    for (t, k) in [("Yes, lots of it.", "yes"), ("Yeah there is", "yes"), ("No.", "no"), ("I don't know", "unsure"), ("Not sure.", "unsure"), ("Nope, nothing", "no"), ("yes no", "Other"), ("How do I check?", "Other"), ("Go back", "Back"), ("Say again", "Repeat"), ("Stop", "Stop"), ("", "Other")] {
        assert_eq!(pick(&p, t), k, "{t}");
    }
    w.pick(&p, "yes");
    let p = w.prompt();
    for (t, k) in [("his left thigh", "LLeg"), ("It's the right arm", "RArm"), ("in the groin", "groin"), ("left leg and right arm", "Other"), ("the leg", "Other"), ("left shoulder", "armpit")] {
        assert_eq!(pick(&p, t), k, "{t}");
    }
    w.pick(&p, "LLeg");
    let p = w.prompt();
    for (t, k) in [("Okay, it's on", "done"), ("Done", "done"), ("I can't find one", "cant"), ("I don't have one", "cant")] {
        assert_eq!(pick(&p, t), k, "{t}");
    }
    w.pick(&p, "done");
    let p = w.prompt();
    for (t, k) in [("It's still bleeding", "no"), ("It stopped", "yes"), ("It has not stopped", "no"), ("No, it hasn't stopped", "no"), ("yes it stopped", "yes")] {
        assert_eq!(pick(&p, t), k, "{t}");
    }
    w.go(&[("avpu", "A"), ("radial", "strong"), ("a.clear", "yes")], "r.ox");
    let p = w.prompt();
    assert_eq!(p.number, Some(Number::Spo2));
    for (t, k) in [("ninety four", "94"), ("94 percent", "94"), ("It says 88", "88"), ("I have no clip", "none"), ("12", "Other")] {
        assert_eq!(pick(&p, t), k, "{t}");
    }
}

#[test]
fn medic_steps_are_marked() {
    let mut w = Run::new("asm", vec![]);
    let v = w.go(&[("r.hole", "L"), ("radial", "weak")], "n1");
    assert!(v.iter().filter(|p| p.kind == Kind::Medic).count() >= 3);
}

#[test]
fn numbers_as_whisper_writes_them() {
    let p = |n| Prompt { number: Some(n), id: "x".into(), step: None, kind: Kind::Ask, title: String::new(), more: String::new(), cite: "", choices: vec![], timer: None };
    for (n, said, want) in [(walk::Number::Spo2, "Niney four.", "94"), (walk::Number::Pain, "Seven. Seven.", "7"), (walk::Number::Spo2, "94%", "94"), (walk::Number::Pulse, "One hundred and eighteen.", "118"), (walk::Number::Pulse, "118.", "118"), (walk::Number::Pain, "ten", "10"), (walk::Number::Pain, "0", "0")] {
        assert_eq!(walk::hear(&p(n), said), walk::Heard::Pick(want.into()), "{said}");
    }
    assert_eq!(walk::hear(&p(walk::Number::Spo2), "Seven. Eight."), walk::Heard::Pick("78".into()));
    assert_eq!(walk::hear(&p(walk::Number::Pain), "Seventy."), walk::Heard::Other);
}

#[test]
fn the_walk_says_which_category_the_card_points_to() {
    let mut w = Run::new("cls", vec![]);
    w.go(&[("m1", "yes"), ("m1.where", "LLeg"), ("m1.tqok", "yes"), ("avpu", "A"), ("radial", "strong"), ("mech", "Gsw"), ("a.clear", "yes"), ("p.pain", "6")], "z.evac");
    let more = w.prompt().more;
    assert!(more.contains("The card points to Priority: a tourniquet is on"), "{more}");
}
