//! The TCCC Guidelines (01 May 2026) as passages, searched by meaning and by word, entirely on
//! the phone. `data/guide.txt` is the guideline's own text; `data/guide.vec` holds its vectors,
//! made before the app ships by `examples/index.rs`.
pub mod embed;
use embed::D;
use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

pub const EDITION: &str = "TCCC Guidelines, 01 May 2026";
static TEXT: &str = include_str!("../data/guide.txt");
static VECS: &[u8] = include_bytes!("../data/guide.vec");

#[derive(Clone, Debug, PartialEq)]
pub struct Passage {
    /// Such as "Tactical Field Care".
    pub phase: &'static str,
    /// Such as "6a(3)".
    pub section: &'static str,
    pub title: &'static str,
    /// What people call it.
    pub words: &'static str,
    pub text: &'static str,
}
impl Passage {
    /// Its line in the table of contents the AI chooses from.
    pub fn contents(&self) -> String {
        let w: Vec<&str> = self.words.split(',').next().map(|w| w.split_whitespace().take(12).collect()).unwrap_or_default();
        if w.is_empty() { self.title.into() } else { format!("{} ({})", self.title, w.join(" ")) }
    }
    pub fn cite(&self) -> String {
        format!("{} {}", self.phase, self.section)
    }
}

pub fn passages() -> &'static [Passage] {
    static P: OnceLock<Vec<Passage>> = OnceLock::new();
    P.get_or_init(|| {
        TEXT.split("@@").skip(1).map(|s| {
            let (head, text) = s.split_once('\n').unwrap_or((s, ""));
            let mut h = head.split('|');
            let mut n = || h.next().unwrap_or("");
            Passage { phase: n(), section: n(), title: n(), words: n(), text: text.trim() }
        }).collect()
    })
}

/// The passage a step of the walk points at: "Field Care 6a" gives every passage under 6a.
pub fn cited(cite: &str) -> Vec<&'static Passage> {
    let Some((phase, sec)) = cite.rsplit_once(' ') else { return vec![] };
    // Supplement A, Triage in TCCC: "Supplement A2".
    if phase == "Supplement" {
        return passages().iter().filter(|p| p.phase == phase && p.section.starts_with(sec)).collect();
    }
    let want = |p: &&Passage| p.phase.ends_with(phase) || phase == "Under Fire" && p.phase == "Care Under Fire";
    let (num, letter) = (sec.trim_end_matches(char::is_alphabetic), sec.chars().last().filter(|c| c.is_alphabetic()));
    let fits = |p: &&Passage| {
        let s = p.section;
        // "14-15d" covers 14 and 15a to 15d; "4a-e" covers 4a to 4e.
        let (from, to) = s.split_once('-').filter(|_| !s.contains('(')).unwrap_or((s, s));
        let split = |x: &str| -> (u32, Option<char>) { let d: String = x.chars().take_while(char::is_ascii_digit).collect(); (d.parse().unwrap_or(0), x[d.len()..].chars().next().filter(|c| c.is_alphabetic())) };
        let (fs, ts) = (split(from), split(to));
        let ts = if ts.0 == 0 { (fs.0, to.chars().next()) } else { ts };
        let n: u32 = num.parse().unwrap_or(0);
        let at = (n, letter);
        n >= fs.0 && n <= ts.0 && (letter.is_none() || (n > fs.0 || fs.1.is_none() || fs.1 <= at.1) && (n < ts.0 || ts.1.is_none() || at.1 <= ts.1))
    };
    passages().iter().filter(want).filter(fits).collect()
}

/// Search and the AI together. `picked` are places in `passages()`, best first.
/// True: both name the first one, and that is the answer. False: one of these, and the person
/// says which. Nothing the AI finds alone is ever put forward as the answer.
pub fn settle(f: &Found, picked: &[usize]) -> (bool, Vec<&'static Passage>) {
    let ai: Vec<&'static Passage> = picked.iter().filter_map(|i| passages().get(*i)).take(3).collect();
    let found: Vec<&'static Passage> = if f.verdict() == Verdict::Answer { f.hits.iter().take(3).map(|h| h.passage).collect() } else { vec![] };
    let same = |a: &&'static Passage, b: &&'static Passage| std::ptr::eq(*a, *b);
    let sure = matches!((ai.first(), found.first()), (Some(a), Some(b)) if same(a, b));
    let mut v: Vec<&'static Passage> = vec![];
    for p in [ai.first(), found.first(), ai.get(1), found.get(1), ai.get(2), found.get(2)].into_iter().flatten() {
        if v.len() < 3 && !v.iter().any(|x| same(x, p)) {
            v.push(*p);
        }
    }
    (sure, v)
}

/// The pieces of one passage that get their own vector.
pub fn pieces(p: &Passage) -> Vec<String> {
    let mut v = vec![format!("{}. {}", p.title, p.words)];
    let mut cur = String::new();
    for l in p.text.lines() {
        if !cur.is_empty() && cur.split_whitespace().count() + l.split_whitespace().count() > 60 {
            v.push(format!("{}: {cur}", p.title));
            cur.clear();
        }
        cur = format!("{cur} {l}").trim().to_string();
    }
    if !cur.is_empty() {
        v.push(format!("{}: {cur}", p.title));
    }
    v
}

/// Ties the vectors to the exact text and cutting they were made from.
pub fn stamp() -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for b in passages().iter().flat_map(pieces).flat_map(|s| s.into_bytes()) {
        h = (h ^ b as u64).wrapping_mul(0x0100_0000_01b3);
    }
    h
}

/// The file: stamp, then for each piece its passage number and a vector of signed bytes.
pub fn index_bytes() -> Vec<u8> {
    let mut out = stamp().to_le_bytes().to_vec();
    for (i, p) in passages().iter().enumerate() {
        for s in pieces(p) {
            out.push(i as u8);
            out.extend(embed::passage(&s).iter().map(|v| (v * 254.0).round().clamp(-127.0, 127.0) as i8 as u8));
        }
    }
    out
}
pub fn index_is_current() -> bool {
    VECS.get(..8) == Some(&stamp().to_le_bytes()[..])
}

fn dense(q: &[f32; D]) -> Vec<f32> {
    let mut best = vec![0f32; passages().len()];
    for row in VECS.get(8..).unwrap_or_default().chunks_exact(D + 1) {
        let s: f32 = row[1..].iter().zip(q).map(|(a, b)| *a as i8 as f32 / 254.0 * b).sum();
        let b = &mut best[row[0] as usize];
        *b = b.max(s);
    }
    best
}

/// Words that carry no subject of their own.
const PLAIN: &str = "a about after again all also always am an and any are as at be because been before being best big but by can could did do does doing done down each either else ever every few first for from get getting give given go going good got had happen happens has have having he her here hers him his how i if in into is it its just keep kind know last left let like look make many may me might mine more most much must my need needs never next no not now of off ok on once one only or other our out over patient patients person please put right same say see she should show so some something soon start still stop such sure take tell than that the their them then there these they thing things this those through time to too try two under until up use used using very want was way we well were what when where which while who whole why will with without work would yes you your casualty casualties someone somebody guy soldier marine long often step steps treat treated treatment treating care mean means explain work works working help hurt bad really right away dose doses drug minute minutes hour hours day days number amount life worry worried stuck soak soaked hang hanging fall fell falling hold push notice seem seems wonder forget forgot remember ready finish finished wait quick quickly fast slow slowly already yet enough almost maybe okay tired sit stand turn show showing guys dude buddy friend team together currently possible able allowed correct best safe dangerous problem trouble issue case situation thing idea chance called name term both many couple few extra another kind sort type types size piece ten twenty thirty forty fifty sixty seventy eighty ninety hundred think worse late later serious emergency run running throw throwing goes making move moving touch aim aiming";

fn stem(w: &str) -> String {
    let w = match w {
        "tq" | "tourniquets" => "tourniquet",
        "bp" => "pressure",
        "o2" => "oxygen",
        "sats" | "sat" | "spo2" => "saturation",
        "guts" | "intestine" | "intestines" | "bowels" => "bowel",
        "antibiotics" => "antibiotic",
        "bleeds" | "bled" | "bleed" | "hemorrhaging" | "hemorrhage" => "bleeding",
        "feet" => "foot",
        "breathe" | "breathes" | "breath" | "breaths" => "breathing",
        "unresponsive" | "unconsciousness" => "unconscious",
        "evac" | "medevac" | "casevac" | "evacuate" | "evacuated" => "evacuation",
        "broke" | "break" => "broken",
        "shots" | "gunshot" | "bullet" | "bullets" | "gsw" => "shot",
        "recheck" | "rechecking" => "reassess",
        "unconsciously" => "unconscious",
        "belly" | "stomach" | "tummy" => "belly",
        "med" | "meds" | "medicine" | "medication" | "medications" => "drug",
        w => w,
    };
    let n = w.len();
    let cut = |s: &str| w.ends_with(s) && n > s.len() + 3;
    if cut("ies") { return format!("{}y", &w[..n - 3]) }
    for s in ["ing", "ed", "es", "s", "e"] {
        if cut(s) && w.is_ascii() && !w.ends_with("ss") && !w.ends_with("us") {
            return w[..n - s.len()].into();
        }
    }
    w.into()
}
fn words(s: &str) -> Vec<String> {
    s.to_lowercase().replace('\u{2019}', "'").split(|c: char| !c.is_alphanumeric()).filter(|w| w.len() > 1).map(stem).collect()
}

struct Lex {
    /// For each word, the passages that have it.
    has: HashMap<String, HashSet<usize>>,
    plain: HashSet<String>,
}
fn lex() -> &'static Lex {
    static L: OnceLock<Lex> = OnceLock::new();
    L.get_or_init(|| {
        let mut has: HashMap<String, HashSet<usize>> = HashMap::new();
        for (i, p) in passages().iter().enumerate() {
            for w in words(&format!("{} {} {}", p.title, p.words, p.text)) {
                has.entry(w).or_default().insert(i);
            }
        }
        Lex { has, plain: PLAIN.split(' ').flat_map(|w| [w.to_string(), stem(w)]).collect() }
    })
}

#[derive(Clone, Debug)]
pub struct Hit {
    pub passage: &'static Passage,
    pub score: f32,
}

#[derive(Clone, Debug, Default)]
pub struct Found {
    pub hits: Vec<Hit>,
    /// Subjects asked about that the guidelines never mention.
    pub unknown: Vec<String>,
    pub closeness: f32,
    pub coverage: f32,
    /// The question asks for a dose or an amount.
    pub dose: bool,
}

/// The best passages for a question, best first. Not yet a judgement on whether they answer it.
pub fn search(q: &str) -> Found {
    let l = lex();
    let d = dense(&embed::question(q));
    let low = q.to_lowercase().replace('\u{2019}', "'");
    let dose = ["how much", "dose", "how many mg", "milligram", " mg"].iter().any(|w| low.contains(w));
    // "isn't" and "he's" carry no subject.
    let low: String = low.split_whitespace().filter(|w| !w.contains("n't")).map(|w| w.split('\'').next().unwrap_or("")).collect::<Vec<_>>().join(" ");
    let raw: Vec<String> = low.split(|c: char| !c.is_alphanumeric()).filter(|w| w.len() > 1 && !w.chars().all(|c| c.is_ascii_digit())).map(String::from).collect();
    let asked: Vec<(String, String)> = raw.into_iter().map(|w| (stem(&w), w)).filter(|w| !l.plain.contains(&w.0) && !l.plain.contains(&w.1)).collect();
    let n = passages().len() as f32;
    let weight = |w: &str| l.has.get(w).map_or((n + 1.0).ln(), |h| ((n + 1.0) / (h.len() as f32 + 0.5)).ln());
    let total: f32 = asked.iter().map(|w| weight(&w.0)).sum();
    let cover = |i: usize| if total == 0.0 { 0.0 } else { asked.iter().filter(|w| l.has.get(&w.0).is_some_and(|h| h.contains(&i))).map(|w| weight(&w.0)).sum::<f32>() / total };
    // Evacuation Care mostly says "same as Tactical Field Care". Point there only when asked.
    let moving = ["evac", "helicopter", "flight", "transport", "on the way", "in the air"].iter().any(|w| q.to_lowercase().contains(w));
    let mut hits: Vec<Hit> = passages().iter().enumerate().map(|(i, p)| Hit { passage: p, score: d[i] + 0.18 * cover(i) - if moving || !(p.phase.starts_with("Evac") && p.text.contains("same as Tactical")) { 0.0 } else { 0.08 } }).collect();
    hits.sort_by(|a, b| b.score.total_cmp(&a.score));
    let top = passages().iter().position(|p| std::ptr::eq(p, hits[0].passage)).unwrap_or(0);
    hits.truncate(12);
    Found { dose, closeness: d[top], coverage: cover(top), unknown: asked.into_iter().filter(|w| !l.has.contains_key(&w.0)).map(|w| w.1).collect(), hits }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    /// The guidelines speak to this.
    Answer,
    /// It names something the guidelines never mention. Say so; show the nearest passages only as that.
    NotMentioned,
    /// Nothing to do with the guidelines.
    No,
}

/// Conditions, drugs and subjects people ask a medic about that these guidelines do not cover.
/// Only used for words the guidelines never use themselves.
const ELSEWHERE: &str = "fentanyl morphine oxycodone hydrocodone hydromorphone codeine tramadol opium heroin meth methamphetamine cocaine ibuprofen motrin aspirin naproxen toradol ketorolac naloxone narcan epinephrine adrenaline epipen atropine pralidoxime diazepam valium lorazepam benadryl diphenhydramine amoxicillin penicillin ertapenem moxifloxacin doxycycline ciprofloxacin azithromycin insulin albuterol inhaler steroid steroids prednisone dexamethasone melatonin vitamin vitamins supplement supplements creatine caffeine vaccine vaccines propofol etomidate rocuronium fluoxetine viagra \
snake snakebite spider scorpion bite bites sting stings stung jellyfish tick ticks leech bee wasp rabies dog dogs cat cats animal horse \
malaria cholera typhoid dengue ebola flu influenza covid corona pneumonia tuberculosis hepatitis hiv aids std sti sexually disease diseases virus viral fungal fungus parasite worms lice scabies diarrhea constipation gastroenteritis poisoning poison ivy rash acne eczema hives urinary urine bladder kidney catheter uti prostate menstrual period pregnant pregnancy baby birth labor deliver child children infant toddler pediatric \
heart cardiac coronary attack stroke seizure seizures epilepsy diabetes diabetic sugar hypoglycemia asthma copd cancer tumor arthritis gout appendicitis appendix hernia ulcer gallbladder pancreatitis anemia hemophilia thyroid migraine anaphylaxis anaphylactic peanuts peanut \
heatstroke frostbite frostnip trench dehydration dehydrated drowning drowned altitude sickness radiation nuclear nerve agent sarin chlorine mustard gas chemical biological anthrax cbrn monoxide carbon electrocution lightning \
tooth teeth dental dentist sprain sprained ankle strain blister blisters hangover suicidal suicide depressed depression anxiety ptsd psychiatric mental therapy alcohol drunk addiction glasgow gcs ecg ekg ultrasound xray mri stitch stitches suture";

impl Found {
    /// One passage stands well clear of the rest. Only then is it put forward as the answer:
    /// a lead this wide was right for 115 of 115 test questions and 27 of 30 unseen ones, and
    /// without it one in six was wrong. Otherwise the person picks from three.
    pub fn clear(&self) -> bool {
        self.hits.len() > 1 && self.hits[0].score - self.hits[1].score >= 0.05
    }
    /// Decided before any model is asked, so a model cannot talk its way past it.
    pub fn verdict(&self) -> Verdict {
        static E: OnceLock<HashSet<&'static str>> = OnceLock::new();
        let out = E.get_or_init(|| ELSEWHERE.split_whitespace().collect());
        let elsewhere = self.unknown.iter().any(|w| out.contains(w.as_str()));
        if self.unknown.is_empty() {
            return if self.coverage > 0.0 && self.closeness >= 0.47 || self.closeness >= 0.64 { Verdict::Answer } else { Verdict::No };
        }
        // A dose of something unknown is never answered with the dose of something else.
        if elsewhere || self.dose && self.coverage < 0.45 {
            return Verdict::NotMentioned;
        }
        if self.coverage >= 0.19 && self.closeness >= 0.585 || self.coverage >= 0.35 && self.closeness >= 0.53 { Verdict::Answer } else { Verdict::No }
    }
    /// The subjects to name when the guidelines do not cover them.
    pub fn missing(&self) -> String {
        let out: HashSet<&str> = ELSEWHERE.split_whitespace().collect();
        let v: Vec<&str> = self.unknown.iter().map(String::as_str).filter(|w| out.contains(w)).collect();
        if v.is_empty() { self.unknown.join(" ") } else { v.join(" ") }
    }
}

/// The line of a passage that speaks to the question most directly, in the guideline's words.
/// A line from a list comes with the whole list and the line above it, so that a dose never
/// stands without its condition and its alternatives.
pub fn lead(q: &str, p: &Passage) -> String {
    let v = embed::question(q);
    let want: HashSet<String> = words(q).into_iter().filter(|w| !lex().plain.contains(w)).collect();
    let lines = lines(p);
    let mut best = (f32::MIN, None);
    // "d. Tranexamic Acid (TXA)" names the subject and answers nothing.
    let heading = |l: &str| l.split_whitespace().count() < 7 && l.as_bytes().get(1) == Some(&b'.') && l.as_bytes()[0].is_ascii_lowercase() && !l.ends_with(['.', '!', ':', ',', ';']);
    for (i, l) in lines.iter().enumerate().filter(|(_, l)| l.split_whitespace().count() > 3 && !heading(l) && !l.contains("(same as") && !(l.ends_with(':') && l.split_whitespace().count() < 7)) {
        let d: f32 = embed::passage(&format!("{}: {l}", p.title)).iter().zip(&v).map(|(a, b)| a * b).sum();
        let has: HashSet<String> = words(l).into_iter().collect();
        let s = d + 0.12 * want.intersection(&has).count() as f32 / want.len().max(1) as f32;
        if s > best.0 {
            best = (s, Some(i));
        }
    }
    let Some(i) = best.1 else { return p.text.to_string() };
    around(p, i)
}

/// The lines of a passage, as `around` counts them.
pub fn lines(p: &Passage) -> Vec<&'static str> {
    p.text.lines().collect()
}

/// One line with what it cannot be read without: its whole list, the line the list hangs on
/// and the condition above it.
pub fn around(p: &Passage, i: usize) -> String {
    let lines = lines(p);
    let item = |l: &str| l.starts_with(['−', '§', '•']) || matches!(l.trim(), "or" | "OR" | "AND" | "and");
    let (mut a, mut b) = (i, i);
    if item(lines[i]) {
        while a > 0 && item(lines[a]) { a -= 1 }
    }
    if lines[b].ends_with(':') && b + 1 < lines.len() { b += 1 }
    while b + 1 < lines.len() && item(lines[b + 1]) { b += 1 }
    let mut out = lines[a..=b].join("\n");
    // The condition the list hangs on: "b. Casualty cannot stay in the fight".
    if b > a {
        if let Some(c) = lines[..a].iter().find(|l| l.as_bytes().get(1) == Some(&b'.') && l.as_bytes()[0].is_ascii_lowercase()) {
            out = format!("{c}\n{out}");
        }
    }
    out
}
