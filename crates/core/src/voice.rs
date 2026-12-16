//! Dictation to fields. Fixed vocabulary, no language model: the same words always give
//! the same result, in well under a millisecond.
use crate::body::{Limb, Region, Side, View};
use crate::model::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Need {
    /// A limb was named without right or left. Never guessed.
    Side,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Item {
    pub body: Body,
    /// Spoken clock time, HHMM.
    pub hhmm: Option<u16>,
    /// "Ten minutes ago", in minutes.
    #[serde(default)]
    pub ago: Option<u32>,
    pub need: Option<Need>,
    pub warn: Option<String>,
    pub heard: String,
}

impl Item {
    /// When it happened, if a time was said. `offset_min` is the phone's offset from UTC.
    pub fn at(&self, now: Ms, offset_min: i32) -> Option<Ms> {
        self.hhmm.map(|h| crate::timers::resolve_hhmm(h, now, offset_min)).or(self.ago.map(|m| now - i64::from(m) * 60_000))
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Heard {
    pub items: Vec<Item>,
    pub notes: Vec<String>,
    pub command: Option<Command>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Command {
    NextCasualty,
    Casualty(u32),
    ScratchThat,
}

/// Bias text for the speech model. It leans Whisper toward these spellings.
pub const PROMPT: &str = "Glossary: tourniquet, GSW, gunshot wound, amputation, IED blast, shrapnel, chest seal, needle decompression, nasal airway, NPA, packed, splinted, whole blood, ketamine, TXA, mg, IV, IM, pulse, respirations, allergy, evacuation.";

#[derive(Clone, Debug, PartialEq)]
enum Tok {
    W(String),
    N { v: u32, digits: usize },
    /// 2.5, kept exactly as said. Never rounded: half a milligram matters.
    Dec(String),
    /// 90/60 or 14:32
    Pair(u32, u32, char),
    Stop,
}

fn unit(w: &str) -> Option<u32> {
    Some(match w {
        "zero" | "oh" => 0,
        "one" => 1,
        "two" => 2,
        "three" => 3,
        "four" => 4,
        "five" => 5,
        "six" => 6,
        "seven" => 7,
        "eight" => 8,
        "nine" | "niner" => 9,
        _ => return None,
    })
}
fn teen(w: &str) -> Option<u32> {
    Some(match w {
        "ten" => 10,
        "eleven" => 11,
        "twelve" => 12,
        "thirteen" => 13,
        "fourteen" => 14,
        "fifteen" => 15,
        "sixteen" => 16,
        "seventeen" => 17,
        "eighteen" => 18,
        "nineteen" => 19,
        _ => return None,
    })
}
fn tens(w: &str) -> Option<u32> {
    Some(match w {
        "twenty" => 20,
        "thirty" => 30,
        "forty" | "fourty" => 40,
        "fifty" => 50,
        "sixty" => 60,
        "seventy" => 70,
        "eighty" => 80,
        "ninety" => 90,
        _ => return None,
    })
}

/// One spoken two-digit group: (value, digits, words used).
fn group(w: &[String]) -> Option<(u32, usize, usize)> {
    let a = w.first()?;
    if let Some(t) = tens(a) {
        if let Some(u) = w.get(1).and_then(|x| unit(x)).filter(|u| *u > 0) {
            return Some((t + u, 2, 2));
        }
        return Some((t, 2, 1));
    }
    if let Some(t) = teen(a) {
        return Some((t, 2, 1));
    }
    let u = unit(a)?;
    if u == 0 {
        if let Some(n) = w.get(1).and_then(|x| unit(x)) {
            return Some((n, 2, 2));
        }
    }
    Some((u, 1, 1))
}

/// "one twenty" is 120, "fourteen thirty-two" is 1432, "oh nine hundred" is 0900.
fn spoken(w: &[String]) -> Option<(u32, usize, usize)> {
    let (a, da, ua) = group(w)?;
    let rest = &w[ua..];
    if rest.first().is_some_and(|x| x == "hundred") {
        let mut used = ua + 1;
        let mut v = a * 100;
        let after = if w.get(used).is_some_and(|x| x == "and") { used + 1 } else { used };
        if let Some((b, _, ub)) = group(&w[after..]) {
            v += b;
            used = after + ub;
        }
        return Some((v, da + 2, used));
    }
    if let Some((b, db, ub)) = group(rest) {
        if da == 1 && (1..=9).contains(&a) && db == 2 && b >= 10 {
            return Some((a * 100 + b, 3, ua + ub));
        }
        if da == 2 && a <= 23 && db == 2 && b <= 59 {
            return Some((a * 100 + b, 4, ua + ub));
        }
    }
    Some((a, da, ua))
}

fn lex(text: &str) -> Vec<Tok> {
    let lower = text.to_lowercase().replace('\u{2019}', "'");
    let mut words: Vec<String> = Vec::new();
    let chars: Vec<char> = lower.chars().collect();
    let mut cur = String::new();
    for (i, &c) in chars.iter().enumerate() {
        let prev_d = i > 0 && chars[i - 1].is_ascii_digit();
        let next_d = chars.get(i + 1).is_some_and(|c| c.is_ascii_digit());
        match c {
            ':' | '/' | '.' if prev_d && next_d => cur.push(c),
            ',' if prev_d && next_d && chars.get(i + 4).is_none_or(|c| !c.is_ascii_digit()) && chars.get(i + 3).is_some_and(|c| c.is_ascii_digit()) => {}
            '%' | '+' => cur.push(c),
            '\'' => {}
            c if c.is_alphanumeric() => cur.push(c),
            c => {
                if !cur.is_empty() {
                    words.push(std::mem::take(&mut cur));
                }
                if matches!(c, ',' | '.' | ';' | '!' | '?' | '\n') {
                    words.push("\u{1}".into());
                }
            }
        }
    }
    if !cur.is_empty() {
        words.push(cur);
    }
    let mut out = Vec::new();
    let mut i = 0;
    while i < words.len() {
        let w = &words[i];
        if w == "\u{1}" {
            out.push(Tok::Stop);
            i += 1;
            continue;
        }
        if w.starts_with(|c: char| c.is_ascii_digit()) {
            let pair = w.split_once([':', '/']).and_then(|(a, b)| Some((a.parse().ok()?, b.parse().ok()?, if w.contains(':') { ':' } else { '/' })));
            if let Some((a, b, c)) = pair {
                out.push(Tok::Pair(a, b, c));
            } else {
                let d: String = w.chars().take_while(|c| c.is_ascii_digit()).collect();
                let mut tail = &w[d.len()..];
                let part: String = tail.strip_prefix('.').map(|t| t.chars().take_while(|c| c.is_ascii_digit()).collect()).unwrap_or_default();
                if !part.is_empty() {
                    tail = &tail[part.len() + 1..];
                    out.push(Tok::Dec(format!("{d}.{part}")));
                } else if let Ok(v) = d.parse() {
                    out.push(Tok::N { v, digits: d.len() });
                }
                // "50mg", "1432z", "94%"
                if tail == "%" {
                    out.push(Tok::W("percent".into()));
                } else if !tail.is_empty() && !tail.starts_with('.') && !matches!(tail, "z" | "l" | "hours") {
                    out.push(Tok::W(tail.to_string()));
                }
            }
            i += 1;
            continue;
        }
        if w != "a" {
            if let Some((v, digits, used)) = spoken(&words[i..]) {
                out.push(Tok::N { v, digits });
                i += used;
                continue;
            }
        }
        out.push(Tok::W(w.clone()));
        i += 1;
    }
    // "two point five", "point five"
    let mut j = 0;
    while j + 1 < out.len() {
        if let (Tok::W(p), Tok::N { v, digits }) = (&out[j], &out[j + 1]) {
            if p == "point" {
                let mut part = format!("{v:0digits$}");
                let mut end = j + 2;
                // "point two five"
                while let (1, Some(Tok::N { v, digits: 1 })) = (*digits, out.get(end)) {
                    part += &v.to_string();
                    end += 1;
                }
                let (from, whole) = match j.checked_sub(1).map(|k| &out[k]) { Some(Tok::N { v, .. }) => (j - 1, *v), _ => (j, 0) };
                out.splice(from..end, [Tok::Dec(format!("{whole}.{part}"))]);
                j = from;
            }
        }
        j += 1;
    }
    // "ninety over sixty"
    let mut j = 0;
    while j + 2 < out.len() {
        if let (Tok::N { v: a, .. }, Tok::W(o), Tok::N { v: b, .. }) = (&out[j], &out[j + 1], &out[j + 2]) {
            if o == "over" {
                let p = Tok::Pair(*a, *b, '/');
                out.splice(j..j + 3, [p]);
            }
        }
        j += 1;
    }
    out
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Key {
    Tq,
    TqAct(TqAction),
    P(Proc),
    Med(&'static str, MedClass),
    Pills,
    Blood(&'static str),
    Fluid(&'static str),
    Mech(Mechanism),
    Wound(&'static str),
    BurnK,
    Ev(Evac),
    Pulse,
    Bp,
    Resp,
    Sats,
    Pain,
    Etco2,
    Av(Avpu),
    AvpuWord,
    Nkda,
    AllergicTo,
    Allergy(&'static str),
    BloodType,
    InjuryTime,
    Tbi,
    Ok(Step),
}

/// Longest phrase first. Includes the ways speech models commonly mishear these words.
const VOCAB: &[(&str, Key)] = &[
    ("combat pill pack", Key::Pills), ("combat wound medication pack", Key::Pills), ("pill pack", Key::Pills), ("cwmp", Key::Pills),
    ("junctional tourniquet", Key::P(Proc::TqJunctional)), ("junctional tq", Key::P(Proc::TqJunctional)), ("junctional", Key::P(Proc::TqJunctional)), ("truncal tourniquet", Key::P(Proc::TqTruncal)), ("truncal", Key::P(Proc::TqTruncal)),
    ("tourniquet converted", Key::TqAct(TqAction::Converted)), ("converted tourniquet", Key::TqAct(TqAction::Converted)), ("convert tourniquet", Key::TqAct(TqAction::Converted)),
    ("tourniquet removed", Key::TqAct(TqAction::Removed)), ("removed tourniquet", Key::TqAct(TqAction::Removed)), ("tourniquet off", Key::TqAct(TqAction::Removed)),
    ("tourniquet reassessed", Key::TqAct(TqAction::Reassessed)), ("reassessed tourniquet", Key::TqAct(TqAction::Reassessed)), ("tourniquet reapplied", Key::TqAct(TqAction::Reapplied)),
    ("tourniquet", Key::Tq), ("tourniquets", Key::Tq), ("turn a kit", Key::Tq), ("turn the kit", Key::Tq), ("turnkit", Key::Tq), ("turniquet", Key::Tq), ("tornicate", Key::Tq), ("tourniket", Key::Tq), ("tq", Key::Tq), ("a cat on", Key::Tq), ("cat on the", Key::Tq), ("cat on his", Key::Tq), ("cat on her", Key::Tq), ("a cat high", Key::Tq), ("a cat cranked", Key::Tq), ("t q", Key::Tq),
    ("gunshot wound", Key::Mech(Mechanism::Gsw)), ("gun shot wound", Key::Mech(Mechanism::Gsw)), ("shot wound", Key::Mech(Mechanism::Gsw)), ("and shot wound", Key::Mech(Mechanism::Gsw)), ("gunshot", Key::Mech(Mechanism::Gsw)), ("gsw", Key::Mech(Mechanism::Gsw)), ("g s w", Key::Mech(Mechanism::Gsw)), ("shot", Key::Mech(Mechanism::Gsw)),
    ("improvised explosive", Key::Mech(Mechanism::Ied)), ("ied", Key::Mech(Mechanism::Ied)), ("i e d", Key::Mech(Mechanism::Ied)), ("grenade", Key::Mech(Mechanism::Grenade)), ("rocket propelled grenade", Key::Mech(Mechanism::Rpg)), ("rpg", Key::Mech(Mechanism::Rpg)), ("r p g", Key::Mech(Mechanism::Rpg)),
    ("artillery", Key::Mech(Mechanism::Artillery)), ("mortar", Key::Mech(Mechanism::Artillery)), ("land mine", Key::Mech(Mechanism::Landmine)), ("landmine", Key::Mech(Mechanism::Landmine)), ("blunt", Key::Mech(Mechanism::Blunt)), ("fall", Key::Mech(Mechanism::Fall)), ("fell", Key::Mech(Mechanism::Fall)),
    ("motor vehicle", Key::Mech(Mechanism::Mvc)), ("mvc", Key::Mech(Mechanism::Mvc)), ("vehicle rollover", Key::Mech(Mechanism::Mvc)), ("rollover", Key::Mech(Mechanism::Mvc)), ("crash", Key::Mech(Mechanism::Mvc)),
    ("burns", Key::BurnK), ("burn", Key::BurnK), ("burned", Key::BurnK),
    ("traumatic amputation", Key::Wound("Amputation")), ("amputation", Key::Wound("Amputation")), ("amputated", Key::Wound("Amputation")), ("shrapnel", Key::Wound("Fragment wound")), ("fragment wound", Key::Wound("Fragment wound")), ("frag wound", Key::Wound("Fragment wound")), ("laceration", Key::Wound("Laceration")),
    ("stab wound", Key::Wound("Stab wound")), ("puncture", Key::Wound("Puncture")), ("open fracture", Key::Wound("Open fracture")), ("fracture", Key::Wound("Fracture")), ("broken", Key::Wound("Fracture")), ("broke", Key::Wound("Fracture")), ("bleeding", Key::Wound("Bleeding")), ("bleed", Key::Wound("Bleeding")), ("hemorrhage", Key::Wound("Bleeding")), ("cut", Key::Wound("Laceration")), ("gash", Key::Wound("Laceration")), ("stabbed", Key::Wound("Stab wound")), ("fragments", Key::Wound("Fragment wound")), ("frag", Key::Wound("Fragment wound")), ("fragment wounds", Key::Wound("Fragment wound")), ("crushed", Key::Wound("Crush")), ("injury", Key::Wound("Injury")), ("injured", Key::Wound("Injury")), ("wound", Key::Wound("Wound")), ("wounded", Key::Wound("Wound")), ("hit", Key::Wound("Wound")), ("evisceration", Key::Wound("Evisceration")),
    ("needle decompression", Key::P(Proc::NeedleD)), ("needle decompressed", Key::P(Proc::NeedleD)), ("needle d", Key::P(Proc::NeedleD)), ("decompressed", Key::P(Proc::NeedleD)), ("decompression", Key::P(Proc::NeedleD)), ("ndc", Key::P(Proc::NeedleD)), ("darted", Key::P(Proc::NeedleD)), ("needle the chest", Key::P(Proc::NeedleD)),
    ("finger thoracostomy", Key::P(Proc::FingerThoracostomy)), ("chest tube", Key::P(Proc::ChestTube)), ("chest seal", Key::P(Proc::ChestSeal)), ("chess seal", Key::P(Proc::ChestSeal)), ("chest seals", Key::P(Proc::ChestSeal)), ("hyfin", Key::P(Proc::ChestSeal)), ("hyphen on", Key::P(Proc::ChestSeal)), ("bag valve mask", Key::P(Proc::Bvm)), ("bvm", Key::P(Proc::Bvm)), ("bagging", Key::P(Proc::Bvm)),
    ("airway intact", Key::P(Proc::AirwayIntact)), ("airway is intact", Key::P(Proc::AirwayIntact)), ("airway clear", Key::P(Proc::AirwayIntact)), ("airway patent", Key::P(Proc::AirwayIntact)), ("recovery position", Key::P(Proc::AirwayPosition)), ("suction", Key::P(Proc::Suction)),
    ("nasopharyngeal airway", Key::P(Proc::Npa)), ("nasal airway", Key::P(Proc::Npa)), ("nasal trumpet", Key::P(Proc::Npa)), ("npa", Key::P(Proc::Npa)), ("n p a", Key::P(Proc::Npa)), ("cricothyroidotomy", Key::P(Proc::Cric)), ("surgical airway", Key::P(Proc::Cric)), ("cric", Key::P(Proc::Cric)), ("crike", Key::P(Proc::Cric)), ("crick", Key::P(Proc::Cric)),
    ("intubated", Key::P(Proc::EtTube)), ("et tube", Key::P(Proc::EtTube)), ("endotracheal tube", Key::P(Proc::EtTube)), ("supraglottic", Key::P(Proc::Sga)), ("igel", Key::P(Proc::Sga)), ("i gel", Key::P(Proc::Sga)), ("sga", Key::P(Proc::Sga)), ("oxygen", Key::P(Proc::O2)), ("o2", Key::P(Proc::O2)),
    ("combat gauze", Key::P(Proc::DressingHemostatic)), ("celox", Key::P(Proc::DressingHemostatic)), ("chitogauze", Key::P(Proc::DressingHemostatic)), ("xstat", Key::P(Proc::DressingHemostatic)), ("hemostatic", Key::P(Proc::DressingHemostatic)), ("itclamp", Key::P(Proc::DressingHemostatic)),
    ("pressure dressing", Key::P(Proc::DressingPressure)), ("pressure bandage", Key::P(Proc::DressingPressure)), ("israeli", Key::P(Proc::DressingPressure)), ("packed the wound", Key::P(Proc::WoundPacking)), ("wound packing", Key::P(Proc::WoundPacking)), ("wound packed", Key::P(Proc::WoundPacking)), ("packed", Key::P(Proc::WoundPacking)),
    ("dressing", Key::P(Proc::DressingOther)), ("bandage", Key::P(Proc::DressingOther)), ("pelvic binder", Key::P(Proc::PelvicBinder)), ("sam sling", Key::P(Proc::PelvicBinder)), ("eye shield", Key::P(Proc::EyeShield)), ("splint", Key::P(Proc::Splint)), ("splinted", Key::P(Proc::Splint)),
    ("hypothermia", Key::P(Proc::Hypothermia)), ("blizzard blanket", Key::P(Proc::Hypothermia)), ("warming blanket", Key::P(Proc::Hypothermia)), ("hpmk", Key::P(Proc::Hypothermia)), ("disarmed", Key::P(Proc::Disarmed)),
    ("iv access", Key::P(Proc::IvAccess)), ("iv started", Key::P(Proc::IvAccess)), ("started an iv", Key::P(Proc::IvAccess)), ("started iv", Key::P(Proc::IvAccess)), ("saline lock", Key::P(Proc::IvAccess)), ("io access", Key::P(Proc::IoAccess)), ("io started", Key::P(Proc::IoAccess)), ("started an io", Key::P(Proc::IoAccess)), ("ez io", Key::P(Proc::IoAccess)),
    ("ketamine", Key::Med("Ketamine", MedClass::Analgesic)), ("ketamin", Key::Med("Ketamine", MedClass::Analgesic)), ("kettamine", Key::Med("Ketamine", MedClass::Analgesic)), ("keta mean", Key::Med("Ketamine", MedClass::Analgesic)), ("cadamine", Key::Med("Ketamine", MedClass::Analgesic)),
    ("esketamine", Key::Med("Esketamine", MedClass::Analgesic)), ("s ketamine", Key::Med("Esketamine", MedClass::Analgesic)), ("es ketamine", Key::Med("Esketamine", MedClass::Analgesic)), ("fentanyl", Key::Med("Fentanyl", MedClass::Analgesic)), ("morphine", Key::Med("Morphine", MedClass::Analgesic)),
    ("acetaminophen", Key::Med("Acetaminophen", MedClass::Analgesic)), ("tylenol", Key::Med("Acetaminophen", MedClass::Analgesic)), ("meloxicam", Key::Med("Meloxicam", MedClass::Analgesic)), ("suzetrigine", Key::Med("Suzetrigine", MedClass::Analgesic)),
    ("cefadroxil", Key::Med("Cefadroxil", MedClass::Antibiotic)), ("cephalexin", Key::Med("Cephalexin", MedClass::Antibiotic)), ("keflex", Key::Med("Cephalexin", MedClass::Antibiotic)), ("ceftriaxone", Key::Med("Ceftriaxone", MedClass::Antibiotic)), ("rocephin", Key::Med("Ceftriaxone", MedClass::Antibiotic)), ("ertapenem", Key::Med("Ertapenem", MedClass::Antibiotic)), ("moxifloxacin", Key::Med("Moxifloxacin", MedClass::Antibiotic)),
    ("tranexamic acid", Key::Med("TXA", MedClass::Other)), ("txa", Key::Med("TXA", MedClass::Other)), ("t x a", Key::Med("TXA", MedClass::Other)), ("calcium gluconate", Key::Med("Calcium gluconate 10%", MedClass::Other)), ("calcium chloride", Key::Med("Calcium chloride 10%", MedClass::Other)), ("calcium", Key::Med("Calcium", MedClass::Other)),
    ("ondansetron", Key::Med("Ondansetron", MedClass::Other)), ("zofran", Key::Med("Ondansetron", MedClass::Other)), ("midazolam", Key::Med("Midazolam", MedClass::Other)), ("versed", Key::Med("Midazolam", MedClass::Other)), ("narcan", Key::Med("Naloxone", MedClass::Other)), ("naloxone", Key::Med("Naloxone", MedClass::Other)), ("hypertonic saline", Key::Med("Hypertonic saline 3%", MedClass::Other)), ("hypertonic", Key::Med("Hypertonic saline 3%", MedClass::Other)),
    ("low titer whole blood", Key::Blood("Cold LTOWB")), ("whole blood", Key::Blood("Cold LTOWB")), ("fresh whole blood", Key::Blood("Fresh LTOWB")), ("freeze dried plasma", Key::Blood("Dried plasma")), ("dried plasma", Key::Blood("Dried plasma")), ("plasma", Key::Blood("Plasma")), ("red cells", Key::Blood("RBC")), ("packed red cells", Key::Blood("RBC")), ("platelets", Key::Blood("Platelets")),
    ("lactated ringers", Key::Fluid("Lactated Ringer's")), ("normal saline", Key::Fluid("Normal saline")), ("hextend", Key::Fluid("Hextend")),
    ("urgent surgical", Key::Ev(Evac::UrgentSurgical)), ("urgent", Key::Ev(Evac::Urgent)), ("priority", Key::Ev(Evac::Priority)), ("routine", Key::Ev(Evac::Routine)),
    ("heart rate", Key::Pulse), ("pulse ox", Key::Sats), ("pulse", Key::Pulse), ("hr", Key::Pulse), ("blood pressure", Key::Bp), ("bp", Key::Bp), ("b p", Key::Bp), ("respiratory rate", Key::Resp), ("respirations", Key::Resp), ("respiration", Key::Resp), ("resps", Key::Resp), ("resp", Key::Resp), ("breathing at", Key::Resp),
    ("oxygen saturation", Key::Sats), ("saturation", Key::Sats), ("sats", Key::Sats), ("sat", Key::Sats), ("spo2", Key::Sats), ("stats", Key::Sats), ("end tidal", Key::Etco2), ("etco2", Key::Etco2), ("pain scale", Key::Pain), ("pain level", Key::Pain), ("pain is", Key::Pain), ("pain", Key::Pain),
    ("responds to voice", Key::Av(Avpu::V)), ("responding to voice", Key::Av(Avpu::V)), ("responsive to voice", Key::Av(Avpu::V)), ("verbal response", Key::Av(Avpu::V)), ("responds to pain", Key::Av(Avpu::P)), ("responding to pain", Key::Av(Avpu::P)), ("responsive to pain", Key::Av(Avpu::P)),
    ("unresponsive", Key::Av(Avpu::U)), ("unconscious", Key::Av(Avpu::U)), ("alert", Key::Av(Avpu::A)), ("avpu", Key::AvpuWord),
    ("no known drug allergies", Key::Nkda), ("no known allergies", Key::Nkda), ("no allergies", Key::Nkda), ("nkda", Key::Nkda), ("n k d a", Key::Nkda), ("allergic to", Key::AllergicTo), ("allergy to", Key::AllergicTo), ("penicillin allergy", Key::Allergy("Penicillin")), ("sulfa allergy", Key::Allergy("Sulfa")), ("latex allergy", Key::Allergy("Latex")), ("blood type", Key::BloodType),
    ("time of injury", Key::InjuryTime), ("injury time", Key::InjuryTime), ("injured at", Key::InjuryTime), ("wounded at", Key::InjuryTime), ("head injury", Key::Tbi), ("tbi", Key::Tbi), ("t b i", Key::Tbi), ("brain injury", Key::Tbi),
    ("breathing normal", Key::Ok(Step::R)), ("lungs clear", Key::Ok(Step::R)),
];

const REGION_WORDS: &[(&str, &[Region])] = &[
    ("upper arm", &[Region::RUpperArm, Region::LUpperArm]), ("bicep", &[Region::RUpperArm, Region::LUpperArm]), ("shoulder", &[Region::RUpperArm, Region::LUpperArm]), ("forearm", &[Region::RForearm, Region::LForearm]), ("elbow", &[Region::RForearm, Region::LForearm]), ("wrist", &[Region::RHand, Region::LHand]), ("hand", &[Region::RHand, Region::LHand]),
    ("arm", &[Region::RUpperArm, Region::LUpperArm]), ("thigh", &[Region::RThigh, Region::LThigh]), ("upper leg", &[Region::RThigh, Region::LThigh]), ("hip", &[Region::RThigh, Region::LThigh]), ("lower leg", &[Region::RLowerLeg, Region::LLowerLeg]), ("calf", &[Region::RLowerLeg, Region::LLowerLeg]), ("shin", &[Region::RLowerLeg, Region::LLowerLeg]), ("knee", &[Region::RLowerLeg, Region::LLowerLeg]),
    ("ankle", &[Region::RFoot, Region::LFoot]), ("foot", &[Region::RFoot, Region::LFoot]), ("leg", &[Region::RThigh, Region::LThigh]), ("eye", &[Region::REye, Region::LEye]), ("chest", &[Region::RChest, Region::LChest]),
    ("upper back", &[Region::UpperBack]), ("lower back", &[Region::LowerBack]), ("back", &[Region::UpperBack]), ("buttock", &[Region::Buttocks]), ("buttocks", &[Region::Buttocks]), ("abdomen", &[Region::Abdomen]), ("belly", &[Region::Abdomen]), ("stomach", &[Region::Abdomen]), ("pelvis", &[Region::Pelvis]), ("groin", &[Region::Groin]), ("neck", &[Region::Neck]), ("face", &[Region::Face]), ("jaw", &[Region::Face]), ("head", &[Region::Head]), ("scalp", &[Region::Head]),
];

/// What people say on a casualty card, for steering speech recognition toward it.
pub const SAID: &[&str] = &[
    "gunshot wound", "gunshot wound to the", "GSW", "IED", "IED blast", "RPG", "grenade", "mortar", "artillery", "landmine", "rollover", "burn", "burns", "amputation", "shrapnel", "fragment wound", "laceration", "stab wound", "fracture", "open fracture", "evisceration", "puncture",
    "tourniquet", "tourniquet applied", "tourniquet on the", "tourniquet right leg", "tourniquet left leg", "tourniquet right arm", "tourniquet left arm", "tourniquet converted", "tourniquet removed", "tourniquet reassessed", "high and tight", "junctional tourniquet",
    "needle decompression", "chest seal", "chest tube", "finger thoracostomy", "combat gauze", "pressure dressing", "packed the wound", "packed", "wound packed", "pelvic binder", "eye shield", "splint", "splinted", "hypothermia",
    "nasal airway", "nasopharyngeal airway", "airway", "airway intact", "cric", "NPA", "bag valve mask", "supraglottic airway", "intubated", "oxygen", "recovery position", "suction",
    "ketamine", "fentanyl", "morphine", "acetaminophen", "meloxicam", "suzetrigine", "ceftriaxone", "cefadroxil", "cephalexin", "ertapenem", "moxifloxacin", "TXA", "tranexamic acid", "calcium gluconate", "calcium chloride", "ondansetron", "midazolam", "naloxone", "hypertonic saline", "combat pill pack",
    "whole blood", "unit of whole blood", "plasma", "platelets", "lactated ringer's", "normal saline", "milligrams", "micrograms", "grams", "IV", "IO", "IM", "IN", "PO",
    "pulse", "heart rate", "blood pressure", "BP", "respirations", "respiratory rate", "oxygen saturation", "sats", "pain scale", "alert", "responding to voice", "responding to pain", "unresponsive", "casualty",
    "no known drug allergies", "allergic to", "penicillin", "penicillin allergy", "sulfa", "blood type", "urgent", "urgent surgical", "priority", "routine", "evacuation",
    "right", "left", "both", "right leg", "left leg", "right arm", "left arm", "right thigh", "left thigh", "right shoulder", "left shoulder", "right forearm", "left forearm", "right hand", "left hand", "right foot", "left foot", "right knee", "left knee", "below the knee", "above the knee", "right chest", "left chest", "right groin", "left groin", "abdomen", "stomach", "pelvis", "neck", "face", "head", "back", "buttock", "minutes ago",
];

fn match_at<T: Copy>(toks: &[Tok], i: usize, table: &[(&str, T)]) -> Option<(T, usize)> {
    let mut best: Option<(T, usize)> = None;
    for (phrase, k) in table {
        let mut n = 0;
        let hit = phrase.split(' ').all(|p| {
            let ok = matches!(toks.get(i + n), Some(Tok::W(w)) if w == p);
            n += 1;
            ok
        });
        if hit && best.is_none_or(|(_, b)| n > b) {
            best = Some((*k, n));
        }
    }
    best
}

struct Clause<'a> {
    key: Key,
    toks: &'a [Tok],
    heard: String,
}

fn show(t: &[Tok]) -> String {
    t.iter()
        .filter_map(|t| match t {
            Tok::W(w) => Some(w.clone()),
            Tok::N { v, digits } if *digits == 4 => Some(format!("{v:04}")),
            Tok::N { v, .. } => Some(v.to_string()),
            Tok::Dec(d) => Some(d.clone()),
            Tok::Pair(a, b, c) => Some(if *c == ':' { format!("{a:02}:{b:02}") } else { format!("{a}{c}{b}") }),
            Tok::Stop => None,
        })
        .collect::<Vec<_>>()
        .join(" ")
}

impl Clause<'_> {
    fn has(&self, w: &str) -> bool {
        self.toks.iter().any(|t| matches!(t, Tok::W(x) if x == w))
    }
    fn side(&self) -> Option<Side> {
        let (r, l) = (self.has("right"), self.has("left"));
        match (r, l) {
            (true, false) => Some(Side::R),
            (false, true) => Some(Side::L),
            _ => None,
        }
    }
    /// The place named, and the same place on the other side when both were named.
    fn spots(&self, r: Region) -> Vec<Region> {
        let mut v = vec![r];
        if r.side().is_some() && self.both() {
            v.push(flip(r, if r.side() == Some(Side::R) { Side::L } else { Side::R }));
        }
        v
    }
    fn both(&self) -> bool {
        self.has("both") || self.has("bilateral")
    }
    fn region(&self) -> (Option<Region>, bool) {
        let (r, ask) = self.one_region();
        (r, ask && !self.both())
    }
    fn one_region(&self) -> (Option<Region>, bool) {
        // "left leg below the knee" is the lower leg, whatever else is named.
        const NEAR: &[(&str, &[Region])] = &[
            ("below the knee", &[Region::RLowerLeg, Region::LLowerLeg]), ("below knee", &[Region::RLowerLeg, Region::LLowerLeg]), ("above the knee", &[Region::RThigh, Region::LThigh]), ("above knee", &[Region::RThigh, Region::LThigh]),
            ("below the elbow", &[Region::RForearm, Region::LForearm]), ("below elbow", &[Region::RForearm, Region::LForearm]), ("above the elbow", &[Region::RUpperArm, Region::LUpperArm]), ("above elbow", &[Region::RUpperArm, Region::LUpperArm]),
        ];
        if let Some((r, _)) = (0..self.toks.len()).find_map(|i| match_at(self.toks, i, NEAR)) {
            return (Some(r[usize::from(self.side() == Some(Side::L))]), self.side().is_none());
        }
        for i in 0..self.toks.len() {
            if let Some((r, _)) = match_at(self.toks, i, REGION_WORDS) {
                return match (r.len(), self.side()) {
                    (1, _) => (Some(r[0]), false),
                    (_, Some(Side::R)) => (Some(r[0]), false),
                    (_, Some(Side::L)) => (Some(r[1]), false),
                    _ => (Some(r[0]), true),
                };
            }
        }
        (None, false)
    }
    fn time(&self) -> Option<u16> {
        self.time_at().map(|(_, t)| t)
    }
    /// The clock time and where it was said. "2000 mg" and "1000 ml" are amounts, not times.
    fn time_at(&self) -> Option<(usize, u16)> {
        let ok = |v: u32| v / 100 < 24 && v % 100 < 60;
        for (i, t) in self.toks.iter().enumerate() {
            if self.unit_at(i + 1).is_some() {
                continue;
            }
            let cued = i > 0 && matches!(&self.toks[i - 1], Tok::W(w) if w == "at" || w == "time");
            match t {
                Tok::Pair(a, b, ':') if *a < 24 && *b < 60 => return Some((i, (a * 100 + b) as u16)),
                Tok::N { v, digits: 4 } if ok(*v) => return Some((i, *v as u16)),
                Tok::N { v, digits: 3 } if cued && ok(*v) => return Some((i, *v as u16)),
                _ => {}
            }
        }
        None
    }
    fn span(&self, i: usize) -> Option<u32> {
        match self.toks.get(i) {
            Some(Tok::W(w)) if matches!(w.as_str(), "minute" | "minutes" | "min" | "mins" | "mikes") => Some(1),
            Some(Tok::W(w)) if matches!(w.as_str(), "hour" | "hours") => Some(60),
            _ => None,
        }
    }
    /// Minutes since, from "ten minutes ago", "an hour ago", "half an hour ago".
    fn ago(&self) -> Option<u32> {
        let i = self.toks.iter().position(|t| matches!(t, Tok::W(w) if w == "ago"))?;
        let per = self.span(i.checked_sub(1)?)?;
        let mut back = self.toks[..i - 1].iter().rev().filter(|t| !matches!(t, Tok::W(w) if w == "a" || w == "an"));
        let n = match back.next() {
            Some(Tok::N { v, .. }) => v * per,
            Some(Tok::W(w)) if w == "half" => per / 2,
            Some(Tok::W(w)) if matches!(w.as_str(), "few" | "couple" | "several" | "some" | "of") => return None,
            _ if matches!(self.toks.get(i.wrapping_sub(2)), Some(Tok::W(w)) if w == "a" || w == "an") => per,
            _ => return None,
        };
        (n > 0 && n <= 72 * 60).then_some(n)
    }
    /// The amount as it was said: the number next to a unit, or else the first that is not the time.
    fn amount(&self) -> Option<String> {
        self.number(true)
    }
    fn number(&self, skip_percent: bool) -> Option<String> {
        let t = self.time_at().map(|(i, _)| i);
        let at = |i: usize| match &self.toks[i] {
            Tok::N { v, .. } => Some(v.to_string()),
            Tok::Dec(d) => Some(d.clone()),
            _ => None,
        };
        // "3 percent" is a strength, not an amount.
        let strength = |i: &usize| skip_percent && matches!(self.toks.get(i + 1), Some(Tok::W(w)) if w == "percent");
        let n = self.toks.len();
        (0..n).filter(|i| self.unit_at(i + 1).is_some()).find_map(at).or_else(|| (0..n).filter(|i| Some(*i) != t && !strength(i) && self.span(i + 1).is_none()).find_map(at))
    }
    fn num(&self) -> Option<u32> {
        self.number(false)?.parse().ok()
    }
    fn route(&self) -> Option<String> {
        const R: &[(&str, &str)] = &[
            ("iv", "IV"), ("i v", "IV"), ("intravenous", "IV"), ("io", "IO"), ("i o", "IO"), ("intraosseous", "IO"), ("im", "IM"), ("i m", "IM"), ("intramuscular", "IM"), ("intranasal", "IN"), ("nasal", "IN"), ("i n", "IN"), ("po", "PO"), ("p o", "PO"), ("by mouth", "PO"), ("oral", "PO"), ("odt", "ODT"),
        ];
        if let Some((r, _)) = (0..self.toks.len()).find_map(|i| match_at(self.toks, i, R)) {
            return Some(r.to_string());
        }
        // "Ketamine fifty, in" is intranasal. "In the left thigh" and "he's in two grams" are not.
        let is_in = |i: usize| {
            matches!(&self.toks[i], Tok::W(w) if w == "in")
                && self.toks[..i].iter().any(|t| matches!(t, Tok::N { .. } | Tok::Dec(_)))
                && match self.toks.get(i + 1) { None | Some(Tok::Stop) => true, Some(Tok::W(w)) => w == "at" || w == "time", Some(Tok::N { digits, .. }) => *digits == 4, _ => false }
        };
        (0..self.toks.len()).any(is_in).then(|| "IN".into())
    }
    fn unit(&self) -> Option<&'static str> {
        (0..self.toks.len()).find_map(|i| self.unit_at(i))
    }
    fn unit_at(&self, i: usize) -> Option<&'static str> {
        const U: &[(&str, &str)] = &[("mg", "mg"), ("milligrams", "mg"), ("milligram", "mg"), ("migs", "mg"), ("mics", "mcg"), ("micrograms", "mcg"), ("mcg", "mcg"), ("g", "g"), ("grams", "g"), ("gram", "g"), ("gm", "g"), ("ml", "ml"), ("milliliters", "ml"), ("cc", "ml"), ("ccs", "ml"), ("units", "units"), ("unit", "units"), ("liter", "L"), ("liters", "L"), ("litre", "L"), ("litres", "L")];
        match_at(self.toks, i, U).map(|(u, _)| u)
    }
}

/// Largest dose that does not deserve a second look: (drug, unit, max).
const DOSE_MAX: &[(&str, &str, u32)] = &[("Ketamine", "mg", 300), ("Esketamine", "mg", 28), ("TXA", "g", 2), ("Ceftriaxone", "g", 2), ("Cefadroxil", "g", 1), ("Cephalexin", "mg", 500), ("Ondansetron", "mg", 8), ("Midazolam", "mg", 5), ("Morphine", "mg", 10), ("Fentanyl", "mcg", 800)];

/// Compares by weight, so that "fentanyl 50 mg" is caught as well as "fentanyl 5000 mcg".
/// A dose hundreds of times too small is the same slip the other way round.
fn odd_dose(name: &str, dose: f64, unit: &str) -> bool {
    let mcg = |n: f64, u: &str| match u { "mcg" => Some(n), "mg" => Some(n * 1e3), "g" => Some(n * 1e6), _ => None };
    let Some((_, u, max)) = DOSE_MAX.iter().find(|(n, ..)| *n == name) else { return false };
    match (mcg(dose, unit), mcg(*max as f64, u)) {
        (Some(d), Some(m)) => d > m || d < m / 250.0,
        _ => true,
    }
}

fn default_unit(name: &str) -> &'static str {
    match name {
        "TXA" | "Ceftriaxone" | "Cefadroxil" | "Ertapenem" | "Calcium" => "g",
        "Fentanyl" => "mcg",
        n if n.starts_with("Hypertonic") || n.starts_with("Calcium") => "ml",
        _ => "mg",
    }
}

fn back(r: Region) -> View {
    if matches!(r, Region::UpperBack | Region::LowerBack | Region::Buttocks) { View::Back } else { View::Front }
}

const DETAIL: &[&str] = &[
    "right", "left", "side", "at", "time", "the", "on", "of", "and", "is", "to", "mg", "milligrams", "mcg", "micrograms", "g", "grams", "gram", "ml", "cc", "units", "unit", "iv", "io", "im", "in", "po", "odt", "intranasal", "intramuscular", "oral", "radial", "carotid", "femoral", "percent", "upper", "lower", "hours", "cat", "gauze",
    "positive", "negative", "pos", "neg", "voice", "verbal",
];

/// A later sentence stays with a keyword only if it reads like detail for it ("Right leg."
/// "1432."). Anything else is free text and must reach the notes.
fn clause_end(toks: &[Tok], from: usize, limit: usize) -> usize {
    let mut seg = match (from..limit).find(|j| toks[*j] == Tok::Stop) {
        Some(j) => j,
        None => return limit,
    };
    while seg < limit {
        let next = (seg + 1..limit).find(|j| toks[*j] == Tok::Stop).unwrap_or(limit);
        let foreign = (seg + 1..next).any(|j| matches!(&toks[j], Tok::W(w) if !DETAIL.contains(&w.as_str()) && match_at(&toks[j..j + 1], 0, REGION_WORDS).is_none()));
        if foreign {
            return seg;
        }
        seg = next;
    }
    limit
}

/// Turn a transcript into proposed entries.
/// The same word however it is spelled: "turnikit" and "tourniquet" both give "turniket".
fn sound(w: &str) -> String {
    let w = w.to_lowercase().replace("que", "ke").replace("qu", "k").replace("ck", "k").replace("ou", "u").replace("ph", "f").replace('c', "k").replace('z', "s").replace('y', "i");
    let mut out = String::new();
    for c in w.chars().filter(char::is_ascii_alphabetic) {
        if !out.ends_with(c) {
            out.push(c);
        }
    }
    out.trim_end_matches('e').to_string()
}

fn alike(a: &str, b: &str) -> f32 {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for i in 1..=a.len() {
        let mut diag = row[0];
        row[0] = i;
        for j in 1..=b.len() {
            let v = (diag + usize::from(a[i - 1] != b[j - 1])).min(row[j] + 1).min(row[j - 1] + 1);
            diag = std::mem::replace(&mut row[j], v);
        }
    }
    1.0 - row[b.len()] as f32 / a.len().max(b.len()).max(1) as f32
}

/// Words nothing else in English sounds much like. "Decompression" is left out on purpose:
/// chest compressions are not a needle in the chest.
const DISTINCT: &[&str] = &["tourniquet", "gunshot", "amputation", "shrapnel", "ketamine", "penicillin", "ceftriaxone", "fentanyl", "ertapenem", "tranexamic", "ondansetron", "unresponsive", "laceration", "evisceration"];

/// Puts right the words a speech model mangles. Every change is said in `warn` on the entry.
pub fn mend(text: &str) -> (String, Vec<String>) {
    let words: Vec<&str> = text.split_whitespace().collect();
    let bare = |w: &str| w.trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase();
    let (mut out, mut changed, mut i): (Vec<String>, Vec<String>, usize) = (vec![], vec![], 0);
    'next: while i < words.len() {
        let tail = |n: usize| words[i + n - 1].chars().rev().take_while(|c| !c.is_alphanumeric()).collect::<Vec<_>>().into_iter().rev().collect::<String>();
        let at = |n: usize| words.get(i + n).map(|w| bare(w)).unwrap_or_default();
        // "LED blast", "A Ed blast"
        for n in [1, 2, 3] {
            let j: String = (0..n).map(at).collect();
            if matches!(j.as_str(), "led" | "aed" | "ed" | "ide" | "ieds" | "id") && at(n) == "blast" {
                changed.push("IED".into());
                out.push("IED".into());
                i += n;
                continue 'next;
            }
        }
        let num = |w: &str| w.parse::<u32>().is_ok() || tens(w).is_some() || w == "hundred";
        // "NPA 90 over 60" is a blood pressure. No airway is followed by a fraction.
        if matches!(at(0).as_str(), "npa" | "mpa" | "bpa" | "vp" | "pp" | "dp" | "bt") && ((at(2) == "over" && num(&at(1))) || words.get(i + 1).is_some_and(|w| w.contains('/') && w.starts_with(|c: char| c.is_ascii_digit()))) {
            changed.push("BP".into());
            out.push("BP".into());
            i += 1;
            continue 'next;
        }
        // "pulse wound 20" is "pulse one twenty"
        if matches!(at(0).as_str(), "wound" | "won") && i > 0 && matches!(bare(words[i - 1]).as_str(), "pulse" | "rate" | "pressure" | "bp") && at(1).len() == 2 && at(1).parse::<u32>().is_ok() {
            changed.push(format!("1{}", at(1)));
            out.push(format!("1{}{}", at(1), tail(2)));
            i += 2;
            continue 'next;
        }
        // "to grams of TXA"
        if matches!(at(0).as_str(), "to" | "too") && matches!(at(1).as_str(), "grams" | "milligrams" | "liters" | "units") {
            changed.push(format!("2 {}", at(1)));
            out.push("2".into());
            i += 1;
            continue 'next;
        }
        // "headshot wound", "gumshot wound", "head shot wound"
        for n in [1, 2] {
            let j: String = (0..n).map(at).collect();
            if j.len() > 4 && j.ends_with("shot") && matches!(at(n).as_str(), "wound" | "wounds") && (n == 1 || matches!(at(0).as_str(), "head" | "gum" | "guns" | "done" | "can" | "got")) {
                if j != "gunshot" { changed.push("gunshot wound".into()); }
                out.push(format!("gunshot wound{}", tail(n + 1)));
                i += n + 1;
                continue 'next;
            }
        }
        // "back the right groin with gauze"
        if matches!(at(0).as_str(), "back" | "pact" | "hacked" | "backed" | "pack") && matches!(at(1).as_str(), "the" | "his" | "her") && matches!(at(2).as_str(), "right" | "left" | "groin" | "wound") {
            changed.push("packed".into());
            out.push("packed".into());
            i += 1;
            continue 'next;
        }
        // "then shut wound", "and chop wound", "unshot wound"
        for lead in [1, 0] {
            let first = lead == 0 || matches!(at(0).as_str(), "and" | "then" | "gun" | "in" | "un" | "gone" | "con" | "im");
            if first && matches!(at(lead).as_str(), "shot" | "shut" | "shout" | "chop" | "shop" | "shock" | "shoot" | "short" | "unshot" | "gunshop" | "gunshut" | "gutshot") && matches!(at(lead + 1).as_str(), "wound" | "wounds" | "one") && (at(lead + 1) != "one" || matches!(at(lead + 2).as_str(), "to" | "in" | "left" | "right")) {
                if at(lead) != "shot" { changed.push("gunshot wound".into()); }
                out.push(format!("gunshot wound{}", tail(lead + 2)));
                i += lead + 2;
                continue 'next;
            }
        }
        // "try to get right leg", only right in front of a limb
        for (said, n) in [("trytoget", 3), ("turnit", 2), ("turniton", 3), ("pullit", 2)] {
            let mut k = n;
            while matches!(at(k).as_str(), "on" | "the" | "to") { k += 1; }
            if (0..n).map(at).collect::<String>() == said && matches!(at(k).as_str(), "right" | "left") && matches!(at(k + 1).as_str(), "leg" | "arm" | "thigh") {
                changed.push("tourniquet".into());
                out.push("tourniquet".into());
                i += n;
                continue 'next;
            }
        }
        for n in [1, 2] {
            if i + n > words.len() || (n == 2 && (words[i].ends_with([',', '.']) || DISTINCT.contains(&at(1).as_str()) || DISTINCT.contains(&at(0).as_str()))) {
                continue;
            }
            let j: String = (0..n).map(at).collect();
            if j.len() < 6 || DISTINCT.contains(&j.as_str()) || !j.bytes().all(|b| b.is_ascii_alphabetic()) {
                continue;
            }
            let s = sound(&j);
            if ["computation", "reputation", "imputed"].contains(&j.as_str()) {
                continue;
            }
            if let Some(t) = DISTINCT.iter().find(|t| alike(&s, &sound(t)) >= if n == 2 { 0.8 } else { 0.75 }) {
                changed.push((*t).into());
                out.push(format!("{t}{}", tail(n)));
                i += n;
                continue 'next;
            }
        }
        out.push(words[i].to_string());
        i += 1;
    }
    (out.join(" "), changed)
}

/// Words that carry no fact of their own once the entry around them is recorded.
const FILLER: &[&str] = &["a", "an", "the", "of", "to", "on", "in", "at", "and", "or", "he", "she", "him", "her", "his", "hers", "it", "its", "they", "i", "we", "my", "was", "is", "are", "were", "be", "been", "has", "have", "had", "got", "gave", "give", "given", "put", "applied", "placed", "place", "apply", "started", "start", "did", "done", "with", "for", "from", "by", "about", "around", "that", "this", "there", "then", "now", "just", "casualty", "patient", "guy", "soldier", "side", "unit", "units", "time", "good", "badly", "bad", "high", "tight", "ago", "minutes", "minute", "hours", "hour", "percent", "over", "rate", "also", "um", "uh", "okay", "ok", "both", "wound", "wounds", "area", "into", "not", "no", "yes", "some", "one", "below", "above", "upper", "lower", "through", "two", "dose", "oclock", "hundred", "applying", "get", "getting", "push", "pushed", "evacuation", "evac", "reading", "roughly", "approximately", "secured", "treated", "check", "checked"];

pub fn parse(text: &str) -> Heard {
    let (mended, changed) = mend(text);
    let mut h = parse_words(&mended);
    // Say so on the entry that the changed words went into.
    for c in changed {
        let low = c.to_lowercase();
        let n = h.items.iter().position(|i| low.split(' ').any(|w| i.heard.split([' ', ',']).any(|x| x == w))).unwrap_or(0);
        if let Some(i) = h.items.get_mut(n) {
            let w = format!("Sounded like {c}");
            i.warn = Some(i.warn.take().map_or(w.clone(), |x| format!("{x}. {w}")));
        }
    }
    h
}

fn parse_words(text: &str) -> Heard {
    let mut out = Heard::default();
    let mut toks = lex(text);
    for t in &mut toks {
        if let Tok::W(w) = t {
            if matches!(w.as_str(), "legs" | "arms" | "thighs" | "hands" | "shins" | "knees" | "eyes" | "forearms") {
                w.pop();
            } else if w == "feet" {
                *w = "foot".into();
            }
        }
    }
    let plain = show(&toks);
    const CMD: &[(&str, u8)] = &[("next casualty", 0), ("new casualty", 0), ("next patient", 0), ("scratch that", 1), ("undo that", 1), ("casualty", 2)];
    if toks.iter().filter(|t| **t != Tok::Stop).count() <= 3 {
        if let Some((c, n)) = match_at(&toks, 0, CMD) {
            out.command = match (c, toks.get(n)) {
                (0, _) => Some(Command::NextCasualty),
                (1, _) => Some(Command::ScratchThat),
                (2, Some(Tok::N { v, .. })) => Some(Command::Casualty(*v)),
                _ => None,
            };
            if out.command.is_some() {
                return out;
            }
        }
    }

    // Find keywords, then give each the words up to the next keyword. Words that come
    // before the first keyword of a phrase ("right leg, tourniquet") belong to it.
    let mut keys: Vec<(usize, usize, Key)> = Vec::new();
    let mut i = 0;
    while i < toks.len() {
        if let Some((mut k, n)) = match_at(&toks, i, VOCAB) {
            // "oxygen 92 percent" is a reading. "Oxygen" alone, or in liters, is a treatment.
            if k == Key::P(Proc::O2) {
                let at = (i + n..toks.len()).find(|j| !matches!(&toks[*j], Tok::Stop) && !matches!(&toks[*j], Tok::W(w) if w == "is" || w == "at"));
                let percent = |j: usize| matches!(toks.get(j + 1), Some(Tok::W(w)) if w == "percent");
                if at.is_some_and(|j| matches!(toks[j], Tok::N { v: 50..=100, digits } if digits < 4) && (percent(j) || j == i + n) && !matches!(toks.get(j + 1), Some(Tok::W(w)) if w.starts_with("lit"))) {
                    k = Key::Sats;
                }
            }
            keys.push((i, n, k));
            i += n;
        } else {
            i += 1;
        }
    }
    if keys.is_empty() {
        if !plain.trim().is_empty() {
            out.notes.push(text.trim().to_string());
        }
        return out;
    }
    // A clause starts after the previous stop if there is one between two keywords.
    let mut starts: Vec<usize> = Vec::new();
    for (n, (at, _, _)) in keys.iter().enumerate() {
        let floor = if n == 0 { 0 } else { keys[n - 1].0 + keys[n - 1].1 };
        let s = (floor..*at).rev().find(|j| toks[*j] == Tok::Stop).map_or(if n == 0 { 0 } else { *at }, |j| j + 1);
        // "two grams TXA": a leading number belongs to the keyword it precedes.
        starts.push(s);
    }
    let mut vit: Option<(Vitals, Option<u16>, Vec<String>)> = None;
    let mut vit_ago = None;
    let mut last_place: Option<(Region, bool)> = None;
    for n in 0..keys.len() {
        let limit = starts.get(n + 1).copied().unwrap_or(toks.len());
        let end = clause_end(&toks, keys[n].0 + keys[n].1, limit);
        let c = Clause { key: keys[n].2, toks: &toks[starts[n]..end], heard: show(&toks[starts[n]..end]) };
        let (hhmm, ago) = (c.time(), c.ago());
        // "A few minutes ago": say that no time was recorded, so that nobody trusts "now".
        let vague = c.has("ago") && hhmm.is_none() && ago.is_none();
        let first = out.items.len();
        let (mut region, mut need_side) = c.region();
        let side = c.side();
        let mut push = |body: Body, need: bool, warn: Option<String>| out.items.push(Item { body, hhmm, ago, need: need.then_some(Need::Side), warn, heard: c.heard.clone() });
        macro_rules! vital {
            ($($f:ident = $v:expr),*) => {{
                let e = vit.get_or_insert_with(|| (Vitals::default(), None, Vec::new()));
                $( e.0.$f = $v; )*
                e.1 = e.1.or(hhmm);
                vit_ago = vit_ago.or(ago);
                e.2.push(c.heard.clone());
            }};
        }
        match c.key {
            Key::Tq | Key::TqAct(_) => {
                // "GSW right thigh, tourniquet on": use the limb just named.
                if region.is_none() {
                    if let Some((r, ns)) = last_place.filter(|(r, _)| r.limb().is_some()) {
                        region = Some(r);
                        need_side = ns && side.is_none();
                    }
                }
                let action = if let Key::TqAct(a) = c.key { a } else { TqAction::Applied };
                let kind = [("cat", "CAT"), ("softt", "SOF-T"), ("sof", "SOF-T"), ("improvised", "Improvised")].iter().find(|(w, _)| c.has(w)).map(|(_, k)| k.to_string());
                let limb = region.and_then(Region::limb);
                // No tourniquet goes on an eye: "left arm" was said.
                let arm = side.filter(|_| limb.is_none() && matches!(region, Some(Region::REye | Region::LEye)));
                match limb.or(arm.map(|s| Limb::new(s, false))) {
                    Some(l) => {
                        let w = arm.map(|_| "Sounded like \u{201c}eye\u{201d}, arm assumed".to_string());
                        push(Body::Tq { limb: l, action, kind: kind.clone() }, need_side, w);
                        if c.both() && side.is_none() {
                            let leg = matches!(l, Limb::RLeg | Limb::LLeg);
                            push(Body::Tq { limb: Limb::new(if l == Limb::new(Side::R, leg) { Side::L } else { Side::R }, leg), action, kind }, false, None);
                        }
                    }
                    None => out.notes.push(c.heard.clone()),
                }
            }
            Key::P(p) => {
                let kind = [("gauze", "Combat Gauze"), ("celox", "Celox Gauze"), ("chitogauze", "ChitoGauze"), ("xstat", "XStat"), ("itclamp", "iTClamp"), ("israeli", "Israeli"), ("blizzard", "Blizzard"), ("hpmk", "HPMK")].iter().find(|(w, _)| c.has(w)).map(|(_, k)| k.to_string());
                let chest = matches!(p, Proc::NeedleD | Proc::ChestSeal | Proc::ChestTube | Proc::FingerThoracostomy);
                if region.is_none() && chest {
                    region = side.map(|s| if s == Side::R { Region::RChest } else { Region::LChest });
                }
                if region.is_none() && p == Proc::EyeShield {
                    region = side.map(|s| if s == Side::R { Region::REye } else { Region::LEye });
                }
                let wants_side = (chest || p == Proc::EyeShield) && side.is_none();
                let site = if p == Proc::NeedleD {
                    if c.has("axillary") || c.has("aal") || c.has("fifth") || c.has("lateral") { Some("5th ICS AAL".into()) } else if c.has("clavicular") || c.has("mcl") || c.has("second") { Some("2nd ICS MCL".into()) } else { None }
                } else { None };
                let place = matches!(p, Proc::DressingHemostatic | Proc::DressingPressure | Proc::DressingOther | Proc::WoundPacking | Proc::Splint);
                if region.is_none() && place {
                    if let Some((r, ns)) = last_place {
                        region = Some(r);
                        need_side = ns;
                    }
                }
                push(Body::Proc { proc: p, region: if wants_side { None } else { region }, side: side.or(region.and_then(Region::side)).filter(|_| !wants_side && !need_side), kind, site, worked: None }, wants_side || (need_side && place), None);
            }
            Key::Med(name, class) => {
                let dose = c.amount();
                let (said, route) = (c.unit(), c.route());
                let unit = said.unwrap_or(default_unit(name));
                let mut warn = vec![];
                // The two strengths are given in very different amounts.
                let strong = c.toks.iter().any(|t| matches!(t, Tok::Dec(d) if d == "23.4"));
                let name = if name.starts_with("Hypertonic") && strong { "Hypertonic saline 23.4%" } else { name };
                if name == "Hypertonic saline 3%" && !c.toks.windows(2).any(|w| matches!(w, [Tok::N { v: 3, .. }, Tok::W(p)] if p == "percent")) {
                    warn.push("Strength not heard, 3% assumed".into());
                }
                match &dose {
                    None => warn.push("No dose heard".to_string()),
                    Some(d) if odd_dose(name, d.parse().unwrap_or(0.0), unit) => warn.push(format!("{d} {unit} is unusual for {name}")),
                    _ => {}
                }
                if dose.is_some() && said.is_none() {
                    warn.push(format!("Unit not heard, {unit} assumed"));
                }
                if route.is_none() {
                    warn.push("No route heard".into());
                }
                push(Body::Med { class, name: name.into(), unit: dose.as_ref().map(|_| unit.into()), dose, route }, false, (!warn.is_empty()).then(|| warn.join(". ")));
            }
            Key::Pills => {
                for p in crate::content::PILL_PACK {
                    push(Body::Med { class: p.class, name: p.name.into(), dose: Some(p.dose.into()), unit: Some(p.unit.into()), route: Some(p.route.into()) }, false, None);
                }
            }
            Key::Blood(name) | Key::Fluid(name) => {
                let blood = matches!(c.key, Key::Blood(_));
                let per = crate::content::BLOOD.iter().chain(crate::content::FLUIDS).find(|(n, _)| *n == name).map_or(0, |(_, v)| *v);
                let vol = match (c.num(), c.unit()) {
                    (_, Some("L")) => c.amount().and_then(|n| n.parse::<f64>().ok()).map(|n| (n * 1000.0).round() as u32),
                    (Some(n), Some("ml")) => Some(n),
                    (Some(n), _) if n <= 10 => Some(n * per),
                    (Some(n), _) => Some(n),
                    _ => None,
                };
                let warn = vol.is_none().then(|| "No volume heard".to_string());
                push(Body::Fluid { blood, name: name.into(), volume_ml: vol, route: c.route() }, false, warn);
            }
            Key::Mech(m) => {
                push(Body::Mechanism { value: m, on: true, text: None }, false, None);
                for r in region.map(|r| c.spots(r)).unwrap_or_default() {
                    push(Body::Wound { region: r, view: back(r), mechanism: Some(m), kind: Some(m.wound_word().into()) }, need_side, None);
                }
                // "Gunshot wound to the left ..." and the rest was lost.
                if region.is_none() && side.is_some() {
                    out.notes.push(c.heard.clone());
                }
            }
            Key::Wound(k) => match region {
                Some(r) => c.spots(r).into_iter().for_each(|r| push(Body::Wound { region: r, view: back(r), mechanism: None, kind: Some(k.into()) }, need_side, None)),
                None => out.notes.push(c.heard.clone()),
            },
            Key::BurnK => {
                push(Body::Mechanism { value: Mechanism::Burn, on: true, text: None }, false, None);
                for r in region.map(|r| c.spots(r)).unwrap_or_default() {
                    push(Body::Burn { region: r, view: back(r) }, need_side, None);
                }
            }
            Key::Ev(e) => push(Body::Evac { value: e }, false, None),
            Key::Pulse => {
                let site = ["radial", "carotid", "femoral"].iter().find(|s| c.has(s)).map(|s| s.to_string());
                match c.num().filter(|n| (20..=260).contains(n)) {
                    Some(n) => vital!(pulse = Some(n as u16), pulse_site = site),
                    None => out.notes.push(c.heard.clone()),
                }
            }
            Key::Bp => {
                let pair = c.toks.iter().find_map(|t| if let Tok::Pair(a, b, '/') = t { Some((*a, *b)) } else { None });
                match pair.filter(|(a, b)| (40..=280).contains(a) && (20..=180).contains(b) && a > b) {
                    Some((a, b)) => vital!(sys = Some(a as u16), dia = Some(b as u16)),
                    None => match c.num().filter(|n| (40..=280).contains(n)) {
                        Some(n) => vital!(sys = Some(n as u16)),
                        None => out.notes.push(c.heard.clone()),
                    },
                }
            }
            Key::Resp => match c.num().filter(|n| *n <= 80) {
                Some(n) => vital!(resp = Some(n as u16)),
                None => out.notes.push(c.heard.clone()),
            },
            Key::Sats => match c.num().filter(|n| (30..=100).contains(n)) {
                Some(n) => vital!(spo2 = Some(n as u16)),
                None => out.notes.push(c.heard.clone()),
            },
            Key::Pain => match c.num().filter(|n| *n <= 10) {
                Some(n) => vital!(pain = Some(n as u8)),
                None => out.notes.push(c.heard.clone()),
            },
            Key::Etco2 => match c.num().filter(|n| *n <= 120) {
                Some(n) => vital!(etco2 = Some(n as u16)),
                None => out.notes.push(c.heard.clone()),
            },
            Key::Av(a) => vital!(avpu = Some(a)),
            Key::AvpuWord => {
                let a = [("a", Avpu::A), ("v", Avpu::V), ("voice", Avpu::V), ("verbal", Avpu::V), ("p", Avpu::P), ("u", Avpu::U)].iter().find(|(w, _)| c.has(w)).map(|(_, a)| *a);
                if let Some(a) = a {
                    vital!(avpu = Some(a));
                }
            }
            Key::Nkda => push(Body::Identity { id: Identity { allergies: Some("NKDA".into()), ..Default::default() } }, false, None),
            Key::Allergy(a) => push(Body::Identity { id: Identity { allergies: Some(a.into()), ..Default::default() } }, false, None),
            Key::AllergicTo => {
                let after = keys[n].0 + keys[n].1;
                let stop = (after..end).find(|i| matches!((&toks[*i], toks.get(i + 1)), (Tok::W(a), Some(Tok::W(b))) if matches!(a.as_str(), "and" | "but") && matches!(b.as_str(), "he" | "she" | "his" | "her" | "the" | "i" | "we" | "they" | "then" | "gave" | "put"))).unwrap_or(end);
                let what = show(&toks[after..stop]);
                if !what.is_empty() {
                    let mut t = what;
                    t[..1].make_ascii_uppercase();
                    push(Body::Identity { id: Identity { allergies: Some(t), ..Default::default() } }, false, None);
                }
            }
            Key::BloodType => {
                let abo = ["ab", "a", "b", "o"].iter().find(|w| c.has(w));
                let sign = if c.has("positive") || c.has("pos") { Some('+') } else if c.has("negative") || c.has("neg") { Some('-') } else { None };
                match (abo, sign) {
                    (Some(a), Some(s)) => push(Body::Identity { id: Identity { blood: Some(format!("{}{s}", a.to_uppercase())), ..Default::default() } }, false, None),
                    _ => out.notes.push(c.heard.clone()),
                }
            }
            Key::InjuryTime => match hhmm.map(u32::from).or(ago) {
                Some(_) => push(Body::InjuryTime, false, None),
                None => out.notes.push(c.heard.clone()),
            },
            Key::Tbi => push(Body::Tbi { on: true }, false, None),
            Key::Ok(s) => push(Body::StepClear { step: s }, false, None),
        }
        // The speech model often writes "eye" for "thigh". Never let that pass without a look.
        if matches!(region, Some(Region::REye | Region::LEye)) && !matches!(c.key, Key::Tq | Key::TqAct(_) | Key::P(Proc::EyeShield)) {
            for i in &mut out.items[first..] {
                if matches!(i.body, Body::Wound { .. } | Body::Burn { .. } | Body::Proc { .. }) {
                    i.warn = Some(i.warn.take().map_or("Eye or thigh?".into(), |w| format!("{w}. Eye or thigh?")));
                }
            }
        }
        if vague {
            for i in &mut out.items[first..] {
                i.warn = Some(i.warn.take().map_or("Time not heard".into(), |w| format!("{w}. Time not heard")));
            }
        }
        if let (Some(r), _) = c.region() {
            last_place = Some((r, c.region().1));
        }
    }
    if let Some((v, hhmm, heard)) = vit {
        out.items.push(Item { body: Body::Vitals { v }, hhmm, ago: vit_ago, need: None, warn: None, heard: heard.join(", ") });
    }
    let allergic: Vec<String> = out.items.iter().filter_map(|i| if let Body::Identity { id } = &i.body { id.allergies.as_deref() } else { None }).flat_map(|a| a.to_lowercase().split_whitespace().map(String::from).collect::<Vec<_>>()).collect();
    // Whole phrases between stops that held no keyword go to notes.
    let mut seg = 0;
    for j in 0..=toks.len() {
        if j == toks.len() || toks[j] == Tok::Stop {
            let used = keys.iter().any(|(a, _, _)| (seg..j).contains(a)) || (starts.iter().zip(&keys).any(|(s, (a, _, _))| (*s..*a).contains(&seg)));
            let words = toks[seg..j].iter().filter(|t| matches!(t, Tok::W(_))).count();
            let only_number_after_key = seg > 0 && words == 0;
            // Something was recorded from this phrase, but not all of it. Keep it as spoken too.
            let left = toks[seg..j].iter().enumerate().filter(|(n, t)| match t {
                Tok::W(w) => !allergic.contains(w) && !FILLER.contains(&w.as_str()) && !DETAIL.contains(&w.as_str()) && !keys.iter().any(|(a, l, _)| (*a..a + l).contains(&(seg + n))) && !REGION_WORDS.iter().any(|(r, _)| r.split(' ').any(|x| x == w)),
                _ => false,
            }).count();
            if used && left >= 3 {
                let whole = show(&toks[seg..j]);
                if !out.notes.contains(&whole) {
                    out.notes.push(whole);
                }
            }
            let filler = toks[seg..j].iter().all(|t| !matches!(t, Tok::W(w) if !FILLER.contains(&w.as_str())));
            if !used && words >= 1 && !only_number_after_key && !(filler && words <= 2) {
                let covered = out.items.iter().any(|i| i.heard.contains(&show(&toks[seg..j])));
                if !covered {
                    out.notes.push(show(&toks[seg..j]));
                }
            }
            seg = j + 1;
        }
    }
    out
}

/// The same place on the given side of the body.
fn flip(r: Region, side: Side) -> Region {
    if r.side() == Some(side) || r.side().is_none() {
        return r;
    }
    let want = r.label().replacen(if side == Side::R { "L " } else { "R " }, if side == Side::R { "R " } else { "L " }, 1);
    Region::ALL.iter().copied().find(|x| x.label() == want).unwrap_or(r)
}

/// Put the chosen side into an item that was waiting for one.
pub fn set_side(item: &mut Item, side: Side) {
    match &mut item.body {
        Body::Tq { limb, .. } => *limb = Limb::new(side, matches!(limb, Limb::RLeg | Limb::LLeg)),
        Body::Wound { region, .. } | Body::Burn { region, .. } => *region = flip(*region, side),
        Body::Proc { proc, region, side: s, .. } => {
            *s = Some(side);
            *region = match (*region, *proc) {
                (Some(r), _) => Some(flip(r, side)),
                (None, Proc::EyeShield) => Some(if side == Side::R { Region::REye } else { Region::LEye }),
                (None, Proc::NeedleD | Proc::ChestSeal | Proc::ChestTube | Proc::FingerThoracostomy) => Some(if side == Side::R { Region::RChest } else { Region::LChest }),
                (None, _) => None,
            };
        }
        _ => {}
    }
    item.need = None;
}
