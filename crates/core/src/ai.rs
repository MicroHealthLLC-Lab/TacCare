//! What Gemma is asked, and what is accepted from it. It only ever picks from a list it is
//! given: which findings a note holds, which passage a question is about, which answer was
//! meant, what a column is. Everything it says is checked here, and dropped if it does not
//! hold. It is never asked what to do for a casualty; `advice` does that from written rules.
use crate::finding::{plain, read, Finding};
use crate::model::Body;
use crate::roster::Field;
use crate::voice::{self, Need};
use serde::{Deserialize, Serialize};

/// Something a note seems to say. Not on the card until a person takes it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Offer {
    pub body: Body,
    /// The words in the note it comes from.
    pub words: String,
    pub need: Option<Need>,
    /// A time written on a tourniquet in a photo.
    #[serde(default)]
    pub hhmm: Option<u16>,
}

/// Treatments, the word dictation knows them by, and what the AI is told they mean.
/// Doses are left out: a number must come from the person.
const DONE: &[(&str, &str, &str)] = &[
    ("Tourniquet", "tourniquet", "a tourniquet, CAT or strap was tightened on an arm or leg"),
    ("Packed", "packed", "gauze was packed, stuffed or shoved into a wound"),
    ("PressureDressing", "pressure dressing", "a tight pressure or elastic bandage was put on"),
    ("Dressing", "dressing", "a wound was covered or bandaged"),
    ("ChestSeal", "chest seal", "a chest seal or hyfin was stuck on the chest"),
    ("NeedleChest", "needle decompression", "a needle or dart was put in the chest"),
    ("NoseAirway", "npa", "a nose airway was put in"),
    ("Cric", "cric", "a surgical airway was cut"),
    ("Bagging", "bvm", "they are being breathed for with a bag"),
    ("RecoveryPosition", "recovery position", "they were rolled onto the side"),
    ("PelvicBinder", "pelvic binder", "a pelvic binder was put on"),
    ("EyeShield", "eye shield", "a hard shield was put over the eye"),
    ("Splint", "splint", "a limb was splinted"),
    ("Warmed", "hypothermia", "they were wrapped up or warmed"),
    ("Disarmed", "disarmed", "their weapon was taken"),
    ("IV", "iv access", "an IV line was started"),
    ("IO", "io access", "an IO line was drilled into a bone"),
];

/// Whether the card already says this, so that it is not offered again.
pub fn already(c: &crate::card::Card, b: &Body) -> bool {
    match b {
        Body::Tq { limb, .. } => c.tqs.contains_key(limb),
        Body::Proc { proc, region, .. } => c.procs.iter().any(|p| p.proc == *proc && (region.is_none() || p.region.is_none() || p.region == *region)),
        Body::Wound { region, .. } => c.wounds.iter().any(|w| w.region == *region),
        Body::Burn { region, .. } => c.burns.iter().any(|x| x.1 == *region),
        Body::Mechanism { value, .. } => c.mechanisms.contains(value),
        Body::Note { text } => read(text).first().is_some_and(|f| crate::finding::standing(&c.notes).iter().any(|x| x.0 == *f)),
        _ => false,
    }
}

/// The code for a treatment, for the tests.
pub fn code(b: &Body) -> Option<&'static str> {
    use crate::model::Proc::*;
    Some(match b {
        Body::Tq { .. } => "Tourniquet",
        Body::Proc { proc, .. } => match proc {
            WoundPacking => "Packed", DressingPressure => "PressureDressing", DressingOther => "Dressing", ChestSeal => "ChestSeal", NeedleD => "NeedleChest", Npa => "NoseAirway", Cric => "Cric", Bvm => "Bagging",
            AirwayPosition => "RecoveryPosition", PelvicBinder => "PelvicBinder", EyeShield => "EyeShield", Splint => "Splint", Hypothermia => "Warmed", Disarmed => "Disarmed", IvAccess => "IV", IoAccess => "IO",
            _ => return None,
        },
        _ => return None,
    })
}

/// Findings that are themselves a "no", so that "no" in the words does not deny them.
/// "Not controlled" and "not clear" are findings; "no bleeding" is not.
fn negative(f: Finding, words: &str) -> bool {
    use Finding::*;
    matches!(f, RadialNone | NotObeying | QuietSide | NoLife | CannotSwallow | BleedingStopped) || matches!(f, Bleeding | AirwayBlocked) && !format!(" {words} ").contains(" no ")
}

/// The note cut where one thing ends and the next begins. The AI answers by number, so it
/// never has to copy words and cannot change them.
pub fn parts(note: &str) -> Vec<String> {
    let t = note.replace(['\n', ';'], ". ").replace(", ", ". ").replace(" and then ", ". ").replace(" but ", ". but ");
    t.split(". ").map(|p| p.trim().trim_end_matches('.').to_string()).filter(|p| p.len() > 2).take(12).collect()
}
pub fn notes_prompt(note: &str) -> String {
    let f: Vec<String> = Finding::all().map(|f| format!("{}: {}", f.key(), f.means())).collect();
    let d: Vec<String> = DONE.iter().map(|d| format!("{}: {}", d.0, d.2)).collect();
    let p: Vec<String> = parts(note).iter().enumerate().map(|(i, p)| format!("{}) {p}", i + 1)).collect();
    format!("You sort a medic's field note about a casualty. Field notes use slang. Give each numbered part of the note the one code that fits, or NONE.\n\nWHAT IS WRONG WITH THE CASUALTY\n{}\n\nWHAT THE MEDIC DID\n{}\n\nUse NONE when the part says something is absent or normal, is only planned, tried or asked for, is about someone else, or when no code fits. Small talk is NONE.\nWrite one line for each part: its number, what it tells you in plain words, and the code, with | between.\n\nNote:\n1) wrist feels faint\n2) cranked a CAT on his arm\n3) no trouble breathing\nAnswer:\n1 | the wrist pulse is faint | RadialWeak\n2 | a tourniquet was put on the arm | Tourniquet\n3 | breathing is fine | NONE\n\nNote:\n1) his dog tags are in his boot\nAnswer:\n1 | not medical | NONE\n\nNote:\n1) kneecap is smashed\nAnswer:\n1 | a bone in the leg is broken | Fracture\n\nNote:\n{}\nAnswer:\n", f.join("\n"), d.join("\n"), p.join("\n"))
}

/// A finding about a part of the body needs that part in the words. "Hurts when he laughs" is
/// not about the pelvis, whatever the AI thinks.
fn anchored(code: &str, t: &str) -> bool {
    let w: &[&str] = match code {
        "RadialWeak" | "RadialNone" | "RadialStrong" => &["wrist", "wrists", "radial", "pulse"],
        "PelvisHurt" | "PelvicBinder" => &["hip", "hips", "pelvis", "pelvic", "waist"],
        "EyeHurt" | "EyeShield" => &["eye", "eyes", "eyeball", "eyelid", "see", "vision", "blind"],
        "Pupils" => &["pupil", "pupils", "eye", "eyes", "stiff", "stiffened", "rigid", "posturing"],
        "HeadHit" => &["head", "helmet", "skull", "face", "forehead", "temple", "bell", "kevlar", "knocked", "concussion", "scalp"],
        "FaceBurn" => &["face", "facial", "nose", "nostrils", "eyebrows", "eyelashes", "mouth", "lips", "smoke", "soot", "fumes", "beard"],
        "GutsOut" => &["guts", "gut", "bowel", "bowels", "intestine", "intestines", "insides", "belly", "stomach", "abdomen"],
        "OpenChest" | "QuietSide" | "ChestSeal" => &["chest", "side", "lung", "lungs", "collarbone", "ribs", "rib", "back", "armpit", "sounds", "seal", "hyfin"],
        "NeedleChest" => &["needle", "needled", "dart", "darted", "decompressed", "ndc"],
        "NoseAirway" => &["nose", "nostril", "nasal", "npa", "trumpet"],
        "Amputation" => &["arm", "leg", "hand", "foot", "finger", "fingers", "toes", "knee", "ankle", "wrist", "elbow", "limb", "thigh", "shin", "stump"],
        _ => return true,
    };
    w.iter().any(|w| t.contains(&format!(" {w} ")))
}

/// Planned or only wished for.
const LATER: &[&str] = &["need", "needs", "needed", "should", "will", "going to", "consider", "considering", "plan", "planning", "want", "wants", "request", "requesting", "tried", "ready to", "about to", "if", "are out of", "ran out of", "asked for", "waiting for", "try to", "failed", "could not", "couldn't"];

/// What can be kept of an answer. A denial or a plan is dropped whatever the AI makes of it,
/// and a side is only taken from the note itself.
pub fn notes_read(answer: &str, note: &str) -> Vec<Offer> {
    let parts = parts(note);
    let known = read(note);
    let mut out: Vec<Offer> = vec![];
    for l in answer.lines() {
        let l = l.trim().trim_start_matches(['-', '*', ' ']);
        let n: String = l.chars().take_while(char::is_ascii_digit).collect();
        let code = l[n.len()..].rsplit('|').next().unwrap_or("").trim_matches(|c: char| !c.is_alphanumeric());
        let Some(words) = n.parse::<usize>().ok().and_then(|n| n.checked_sub(1)).and_then(|n| parts.get(n)) else { continue };
        let t = plain(words);
        let has = |list: &[&str]| list.iter().any(|n| t.contains(&format!(" {n} ")));
        let (ahead, no) = (has(LATER), has(&["no", "not", "couldn't", "denies", "denied", "without", "never", "nor", "isn't", "wasn't", "nothing"]));
        let other = has(&["other guy", "another casualty", "his buddy", "not him", "not her"]);
        let name = Finding::from_key(code).map(Finding::key).or_else(|| DONE.iter().find(|d| d.0.eq_ignore_ascii_case(code)).map(|d| d.0.to_string())).unwrap_or_default();
        if other || !anchored(&name, &t) {
            continue;
        }
        if let Some(f) = Finding::from_key(code) {
            if known.contains(&f) || no && !negative(f, t.trim()) || ahead && !negative(f, t.trim()) {
                continue;
            }
            out.push(Offer { body: Body::Note { text: f.note().into() }, words: words.clone(), need: None, hhmm: None });
        } else if let Some(d) = DONE.iter().find(|d| d.0.eq_ignore_ascii_case(code)) {
            if no || ahead {
                continue;
            }
            // Where it went comes from the note's own words, read the same way as dictation.
            let place: Vec<&str> = t.split_whitespace().filter(|w| PLACES.contains(w)).collect();
            // Two sides in one breath cannot be told apart.
            let two = t.contains(" left ") && t.contains(" right ");
            let place = if two { place.into_iter().filter(|w| *w != "left" && *w != "right").collect() } else { place };
            if let Some(i) = voice::parse(&format!("{} {}", d.1, place.join(" "))).items.into_iter().next() {
                out.push(Offer { body: i.body, words: words.clone(), need: i.need, hhmm: None });
            }
        }
    }
    let mut seen: Vec<Body> = vec![];
    out.retain(|o| { let new = !seen.contains(&o.body); seen.push(o.body.clone()); new });
    out
}
const PLACES: &[&str] = &["left", "right", "arm", "leg", "thigh", "hand", "foot", "forearm", "shin", "calf", "knee", "chest", "groin", "armpit", "neck", "head", "face", "eye", "back", "belly", "abdomen", "stomach", "pelvis", "shoulder", "hip"];

/// Whether a question is about looking after a person at all. Asked first, because the AI
/// will find a passage for anything, "how do I fix my radio" included.
pub fn about_prompt(question: &str) -> String {
    format!("A soldier says something to a medical app. Is it about the body, wounds, treatment, medical gear, or moving or reporting an injured person? Slang and half sentences are normal. \"He\" or \"she\" is usually the injured person. Reply yes or no.\n\n\"how do I clean my rifle\" no\n\"he went grey on me\" yes\n\"what's the wifi password\" no\n\"does this thing go on his arm\" yes\n\"tell me a story\" no\n\"what do I say to the helicopter crew\" yes\n\nNow only this one, in one word:\n\"{}\"", question.replace(['\n', '"'], " "))
}
/// It sometimes answers for the examples as well. The question comes last, so the last word counts.
pub fn about_read(answer: &str) -> bool {
    plain(answer).split_whitespace().rfind(|w| matches!(*w, "yes" | "no")) == Some("yes")
}

/// Which passages a question is about, out of all of them.
pub fn pick_prompt(question: &str, titles: &[String], about: &str) -> String {
    let l: Vec<String> = titles.iter().enumerate().map(|(i, t)| format!("{}. {t}", i + 1)).collect();
    format!("A combat medic asks a question. Below is the table of contents of a battlefield first aid guideline. Which entries answer the question?\nReply with the numbers only, best first, at most 3, such as: 12, 4\nIf the guideline does not cover it, or it is not about a casualty, reply 0.\n\n{}\n\n{}QUESTION: {}\nNUMBERS:", l.join("\n"), if about.is_empty() { String::new() } else { format!("THE CASUALTY: {about}\n") }, question.replace('\n', " "))
}

/// Numbers from 1 to `most`, in the order given, each once. Empty for 0, words or anything else.
pub fn numbers(answer: &str, most: usize) -> Vec<usize> {
    let mut out = vec![];
    let line = answer.trim().lines().next().unwrap_or("").trim().trim_start_matches("NUMBERS:").trim_start_matches("LINES:").trim();
    if line.split(|c: char| c == ',' || c.is_whitespace()).any(|w| !w.is_empty() && w.trim_matches('.').parse::<usize>().is_err()) {
        return out;
    }
    for n in line.split(|c: char| !c.is_ascii_digit()).filter_map(|w| w.parse::<usize>().ok()) {
        if n == 0 {
            break;
        }
        if n <= most && !out.contains(&n) {
            out.push(n);
        }
    }
    out
}

/// Which lines of a passage answer the question.
pub fn lines_prompt(question: &str, title: &str, lines: &[&str]) -> String {
    let l: Vec<String> = lines.iter().enumerate().map(|(i, t)| format!("{}) {t}", i + 1)).collect();
    format!("Which one line of this guideline answers the question best? Reply with its number only. If none does, reply 0.\n\n{title}\n{}\n\nQUESTION: {}\nNUMBER:", l.join("\n"), question.replace('\n', " "))
}

/// Which of the answers on screen a person meant.
pub fn answer_prompt(asked: &str, choices: &[String], said: &str) -> String {
    let l: Vec<String> = choices.iter().enumerate().map(|(i, t)| format!("{}. {t}", i + 1)).collect();
    format!("A medic was asked: {asked}\nThe possible answers:\n{}\nThe medic said: \"{}\"\nWhich answer is that? Reply with its number only. If it is about something else, or could be more than one of them, reply 0.\nNUMBER:", l.join("\n"), said.replace('\n', " "))
}

/// What one unknown column of a roster is. The AI sees its heading and a few values, and chooses
/// from the fields those values could be. `None`: they could be nothing we keep.
pub fn column_prompt(head: &str, values: &[String], taken: &[Field]) -> Option<(String, Vec<Field>)> {
    let f: Vec<Field> = Field::PICKABLE.into_iter().filter(|f| !taken.contains(f) && fits(*f, values)).collect();
    if f.is_empty() {
        return None;
    }
    let l: Vec<String> = f.iter().enumerate().map(|(i, f)| format!("{}. {}", i + 1, match f {
        Field::Name => "Full name, first and last together",
        Field::Last => "Last name, the family name",
        Field::First => "First name, the given name",
        Field::Mi => "Middle initial",
        Field::Rank => "Rank or pay grade",
        Field::Service => "Branch of service",
        Field::Unit => "Unit: company, platoon, squad or team",
        Field::DodId => "DoD ID number, EDIPI",
        Field::Ssn => "Last 4 of the social security number",
        Field::Blood => "Blood type",
        Field::Allergies => "Allergies or drug reactions",
        Field::Weight => "Body weight",
        Field::LowTiter => "Low titer O blood donor, yes or no",
        Field::TiterDate => "Date of the blood titer test",
        f => f.label(),
    })).collect();
    Some((format!("A column in a military unit roster has the heading \"{head}\" and values like: {}\nWhat is in that column?\n{}\n{}. Something else\nReply with one number only.\nNUMBER:", values.join("; "), l.join("\n"), f.len() + 1), f))
}

/// Whether the values in a column can be that field at all. The AI only names it.
fn fits(f: Field, v: &[String]) -> bool {
    let each = |t: &dyn Fn(&str) -> bool| !v.is_empty() && v.iter().all(|x| t(x.trim()));
    let digits = |x: &str| x.chars().filter(char::is_ascii_digit).count();
    let name = |x: &str| x.chars().filter(|c| c.is_alphabetic()).count() > 1 && x.chars().all(|c| c.is_alphabetic() || " -'.,".contains(c));
    match f {
        Field::Blood => each(&|x| crate::ident::blood(&x.to_uppercase()).is_some()),
        Field::Mi => each(&|x| { let x = x.trim_end_matches('.'); x.chars().count() <= 2 && !x.is_empty() && x.chars().all(char::is_alphabetic) }),
        Field::Sex => each(&|x| matches!(x.to_lowercase().as_str(), "m" | "f" | "male" | "female")),
        Field::DodId => each(&|x| digits(x) == 10),
        Field::Ssn => each(&|x| matches!(digits(x), 4 | 9) && !x.contains(char::is_alphabetic)),
        Field::Service => each(&|x| { let x = x.to_uppercase(); ["ARMY", "USA", "NAVY", "USN", "MARINE", "USMC", "AIR FORCE", "USAF", "SPACE", "USSF", "COAST", "USCG", "CIV"].iter().any(|s| x.starts_with(s)) }),
        Field::Weight => each(&|x| { let n: f32 = x.split(|c: char| !c.is_ascii_digit() && c != '.').next().unwrap_or("").parse().unwrap_or(0.0); (35.0..400.0).contains(&n) && !x.contains('/') }),
        Field::LowTiter => each(&|x| matches!(x.to_lowercase().as_str(), "y" | "n" | "yes" | "no" | "x" | "lt" | "lto" | "lowo" | "low" | "high" | "pos" | "neg" | "true" | "false")),
        Field::TiterDate => each(&|x| x.len() < 20 && digits(x) >= 4 && (x.contains(char::is_alphabetic) || x.split(|c: char| !c.is_ascii_digit()).count() >= 3) && x.starts_with(|c: char| c.is_ascii_digit())),
        Field::Name | Field::Last | Field::First => each(&name),
        Field::Rank => each(&|x| x.contains(char::is_alphabetic) && x.len() <= 24),
        _ => each(&|x| x.contains(char::is_alphabetic)),
    }
}
pub fn column_read(answer: &str, offered: &[Field]) -> Option<Field> {
    numbers(answer, offered.len() + 1).first().and_then(|n| offered.get(n - 1)).copied()
}

/// What is asked about a photo of an ID card or dog tag. The phone's own text reading goes
/// along, because it is better at digits and the AI is better at knowing what is what.
pub fn id_prompt(read: &[String]) -> String {
    let r = read.iter().map(|l| l.trim()).filter(|l| !l.is_empty()).take(40).collect::<Vec<_>>().join("\n").chars().take(900).collect::<String>();
    format!("This photo shows an identity card or a military dog tag. Copy what is printed on it. Do not guess: use \"\" for anything that is not there or that you cannot read.\nA dog tag usually has the last name, then the first name and middle initial, then a 10 digit DoD ID number or a 9 digit social security number, then the blood type with POS or NEG, then the religion. Religion is not a name. Keep both parts of a double name.\n{}Answer with JSON only, in exactly this shape:\n{{\"last\":\"\",\"first\":\"\",\"middle\":\"\",\"rank\":\"\",\"service\":\"\",\"number\":\"\",\"blood\":\"\",\"allergies\":\"\",\"sex\":\"\"}}", if r.is_empty() { String::new() } else { format!("A text reader saw this, with mistakes:\n{r}\n") })
}

/// An ID as read by the phone, by the AI, or by both.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct IdRead {
    pub identity: crate::model::Identity,
    /// Where it was read from, and whether a barcode or check digit proved it.
    pub source: String,
    pub strong: bool,
    /// Fields only one reader saw, or on which they differ: last, first, dod_id, last4, blood, allergies, rank.
    pub check: Vec<String>,
    /// The AI has looked at it too.
    pub ai: bool,
}

/// Puts the two readings together. A value both agree on, or that stands in the text reading,
/// is plain. Anything else is kept but marked to check. A full social security number never
/// leaves this function.
pub fn id_read(answer: &str, text: &[String], rules: Option<&crate::ident::Found>) -> Option<IdRead> {
    let text: Vec<String> = text.iter().map(|l| crate::ident::tidy(l)).collect();
    let v: serde_json::Value = serde_json::from_str(answer.get(answer.find('{')?..=answer.rfind('}')?)?).ok()?;
    let squash = |s: &str| s.to_uppercase().chars().filter(|c| c.is_alphanumeric()).collect::<String>();
    let seen = squash(&text.concat());
    let get = |k: &str| v[k].as_str().map(str::trim).filter(|s| !s.is_empty() && s.len() < 60 && !matches!(s.to_lowercase().as_str(), "unknown" | "n/a" | "none" | "null" | "not visible")).map(str::to_uppercase);
    let mut out = IdRead { source: rules.map_or("Card or tag, read by the AI".into(), |r| r.source.clone()), strong: false, ai: true, ..Default::default() };
    let base = rules.map(|r| r.identity.clone()).unwrap_or_default();
    // Whole printed words. "PIKE" in "HOLLOWAY-PIKE" is only part of one.
    let words: Vec<String> = text.iter().flat_map(|l| l.split(|c: char| c.is_whitespace() || ",:;/".contains(c))).map(str::to_uppercase).filter(|w| !w.is_empty()).collect();
    let full = |n: String| if n.contains('-') || words.contains(&n) { n } else { words.iter().find(|w| w.contains('-') && w.split('-').any(|p| p == n)).cloned().unwrap_or(n) };
    let whole = |n: &str| n.split_whitespace().all(|p| words.iter().any(|w| squash(w) == squash(p)));
    let letters = |s: &String| s.chars().filter(|c| c.is_alphabetic()).count() * 10 >= s.len() * 7;
    // Stands for a value the text reading does not hold.
    const NEW: &str = "QQQQ";
    let mut swapped = false;
    let mut take = |name: &str, ai: Option<String>, rule: Option<String>, trust_rule: bool| -> Option<String> {
        match (ai, rule) {
            (Some(a), Some(r)) if squash(&a) == squash(&r) => Some(r),
            (Some(a), Some(r)) => { out.check.push(name.into()); Some(if trust_rule { r } else { a }) }
            (Some(a), None) => { if !seen.contains(&squash(&a)) || matches!(name, "last" | "first") && !whole(&a) { out.check.push(name.into()) } Some(a) }
            // The text rules found it and the AI did not: for a name that is often a heading.
            (None, Some(r)) => { if !trust_rule { out.check.push(name.into()) } Some(r) }
            (None, None) => None,
        }
    };
    // A tag has no headings, so only the order says which name is which. The rules read in order.
    let (mut ai_last, mut ai_first) = (get("last").filter(letters).map(|n| full(crate::ident::tidy(&n))), get("first").filter(letters));
    if ai_last.is_some() && ai_first.is_some() && ai_last.as_ref().map(|s| squash(s)) == base.first.as_ref().map(|s| squash(s)) && ai_first.as_ref().map(|s| squash(s)) == base.last.as_ref().map(|s| squash(s)) {
        std::mem::swap(&mut ai_last, &mut ai_first);
        swapped = true;
    }
    let last = take("last", ai_last, base.last, false);
    let first = take("first", ai_first, base.first, false);
    let d: String = get("number").unwrap_or_default().chars().filter(char::is_ascii_digit).collect();
    let dod = take("dod_id", (d.len() == 10).then(|| d.clone()), base.dod_id, true);
    let four = if d.len() == 9 { let whole = seen.contains(&d); let f = d[5..].to_string(); match &base.last4 { Some(r) if *r == f => Some(f), Some(r) => { take("last4", Some(f), Some(r.clone()), true) } None => { if whole { Some(f) } else { take("last4", Some(NEW.into()), None, true); Some(f) } } } } else { base.last4 };
    let blood = get("blood").map(|b| b.replace("POSITIVE", "+").replace("NEGATIVE", "-").replace("POS", "+").replace("NEG", "-").replace([' ', '.'], "").replace('0', "O")).filter(|b| crate::content::BLOOD_TYPES.contains(&b.as_str()));
    let blood = match (blood, base.blood) { (Some(a), Some(b)) if a == b => Some(a), (Some(_), Some(b)) => take("blood", Some(NEW.into()), Some(b), true), (Some(a), None) => { take("blood", Some(NEW.into()), None, true); Some(a) } (None, b) => b };
    let allergies = get("allergies").map(|a| if a.contains("NKDA") || a.contains("NO KNOWN") { crate::content::NKDA.to_string() } else { a }).filter(|a| seen.contains(&squash(a.split([',', ' ']).next().unwrap_or("-"))));
    let rank = get("rank").filter(|r| r.len() <= 6 && seen.contains(&squash(r)));
    let service = base.service.or_else(|| get("service").and_then(|s| [("MARINE", "USMC"), ("USMC", "USMC"), ("AIR FORCE", "USAF"), ("USAF", "USAF"), ("SPACE", "USSF"), ("COAST", "USCG"), ("NAVY", "USN"), ("USN", "USN"), ("ARMY", "USA")].iter().find(|x| s.contains(x.0)).map(|x| x.1.to_string())));
    let sex = base.sex.or_else(|| get("sex").and_then(|s| match s.chars().next() { Some('M') => Some("M".to_string()), Some('F') => Some("F".to_string()), _ => None }));
    let mi = get("middle").and_then(|m| m.chars().find(|c| c.is_alphabetic())).map(|c| c.to_string()).or(base.mi);
    out.identity = crate::model::Identity { last, first, mi, rank, service, sex, dod_id: dod, last4: four, blood, allergies, ..Default::default() };
    if swapped {
        out.check.extend(["last".to_string(), "first".into()]);
    }
    let mut once = std::collections::HashSet::new();
    out.check.retain(|c| once.insert(c.clone()));
    (out.identity.last.is_some() || out.identity.dod_id.is_some() || out.identity.last4.is_some()).then_some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::body::{Limb, Side};
    use crate::model::*;

    #[test]
    fn only_what_the_note_says_is_kept() {
        let note = "Wrist pulse is real thready, CAT is on his left thigh, no trouble breathing, will need a splint, the other guy has a blown pupil";
        let o = notes_read("1 RadialWeak\n2 Tourniquet\n3 BreathHard\n4 Splint\n5 Pupils\n9 Cold\n1 MadeUp", note);
        assert_eq!(o.len(), 2, "{o:?}");
        assert_eq!(o[0].body, Body::Note { text: "Radial pulse weak".into() });
        assert!(matches!(o[1].body, Body::Tq { limb: Limb::LLeg, action: TqAction::Applied, .. }) && o[1].need.is_none(), "{o:?}");
    }
    #[test]
    fn a_side_is_never_made_up() {
        let o = notes_read("1 Tourniquet", "strap cranked down on the leg");
        assert_eq!(o[0].need, Some(Need::Side));
        let o = notes_read("1) ChestSeal", "covered the hole in his right chest");
        assert!(matches!(o[0].body, Body::Proc { proc: Proc::ChestSeal, side: Some(Side::R), .. }), "{o:?}");
        let o = notes_read("1 Tourniquet", "hit in the left arm strap on the right leg after");
        assert_eq!(o[0].need, Some(Need::Side), "{o:?}");
    }
    #[test]
    fn what_fixed_words_already_found_is_not_offered_again() {
        assert!(notes_read("1 BreathHard", "trouble breathing").is_empty());
        assert!(notes_read("NONE", "quiet night").is_empty() && notes_read("I think he is in shock.", "pale").is_empty());
    }
    #[test]
    fn numbers_are_read_strictly() {
        assert_eq!(numbers("12, 4", 50), [12, 4]);
        assert_eq!(numbers("NUMBERS: 3\nbecause", 50), [3]);
        for a in ["0", "", "Entry 3 says to give 50 mg", "99", "0, 4"] { assert!(numbers(a, 50).is_empty(), "{a}"); }
    }
    #[test]
    fn a_column_is_only_what_its_values_can_be() {
        let v = |x: &[&str]| x.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let (p, f) = column_prompt("Bld Grp", &v(&["O+", "A-"]), &[]).unwrap();
        assert!(f.contains(&Field::Blood) && !f.contains(&Field::Mi) && !f.contains(&Field::Last) && !f.contains(&Field::DodId), "{f:?}");
        let n = f.iter().position(|x| *x == Field::Blood).unwrap() + 1;
        assert!(p.contains(&format!("{n}. Blood type")));
        assert_eq!(column_read(&n.to_string(), &f), Some(Field::Blood));
        assert_eq!(column_read(&(f.len() + 1).to_string(), &f), None);
        assert!(!column_prompt("Bld Grp", &v(&["O+"]), &[Field::Blood]).unwrap().1.contains(&Field::Blood));
        assert!(column_prompt("Empty", &[], &[]).is_none());
    }
    #[test]
    fn an_id_is_put_together_from_both_readings() {
        let t = |s: &str| s.lines().map(String::from).collect::<Vec<_>>();
        // The text rules took the religion for a first name; the AI did not.
        let text = t("TEST-ADAMS JORDAN A\n9999900001\nO POS\nPAGAN");
        let rules = crate::ident::from_text(&text);
        let r = id_read("```json\n{\"last\":\"Test-Adams\",\"first\":\"Jordan\",\"middle\":\"A\",\"rank\":\"\",\"service\":\"\",\"number\":\"9999900001\",\"blood\":\"O POS\",\"allergies\":\"\",\"sex\":\"\"}\n```", &text, rules.as_ref()).unwrap();
        let i = &r.identity;
        assert_eq!((i.last.as_deref(), i.first.as_deref(), i.mi.as_deref(), i.dod_id.as_deref(), i.blood.as_deref()), (Some("TEST-ADAMS"), Some("JORDAN"), Some("A"), Some("9999900001"), Some("O+")));
        assert!(!r.check.contains(&"dod_id".to_string()) && !r.check.contains(&"blood".to_string()), "{:?}", r.check);
        // A digit the two readers see differently is marked, and so is a name nobody else saw.
        let r = id_read("{\"last\":\"TEST-WOLF\",\"first\":\"\",\"number\":\"9999900007\",\"blood\":\"A NEG\"}", &t("9999900001"), crate::ident::from_text(&t("9999900001")).as_ref()).unwrap();
        assert_eq!(r.identity.dod_id.as_deref(), Some("9999900001"));
        for f in ["last", "dod_id", "blood"] { assert!(r.check.contains(&f.to_string()), "{f}: {:?}", r.check); }
        // Never a full social security number, and no invented allergy.
        let r = id_read("{\"last\":\"TEST-BAKER\",\"number\":\"000-00-2280\",\"allergies\":\"SULFA\"}", &t("TEST-BAKER"), None).unwrap();
        assert_eq!((r.identity.last4.as_deref(), r.identity.allergies.as_deref()), (Some("2280"), None));
        assert!(!serde_json::to_string(&r).unwrap().contains("00000"));
        // A double name is kept whole, and half of one is not a first name.
        let r = id_read("{\"last\":\"PIKE\",\"first\":\"HOLLOWAY\",\"number\":\"\"}", &t("ID CARD 4\nName HOLLOWAY-PIKE"), None).unwrap();
        assert_eq!(r.identity.last.as_deref(), Some("HOLLOWAY-PIKE"));
        assert!(r.check.contains(&"first".to_string()) && !r.check.contains(&"last".to_string()), "{:?}", r.check);
        // As one phone read it: a zero for the O, and a gap after the hyphen.
        let text = t("0STROM\nMORGAN\n0295831746 USMC\nAB POS");
        let r = id_read("{\"last\":\"MORGAN\",\"first\":\"OSTROM\",\"number\":\"0295831746\"}", &text, crate::ident::from_text(&text).as_ref()).unwrap();
        assert_eq!((r.identity.last.as_deref(), r.identity.first.as_deref()), (Some("OSTROM"), Some("MORGAN")));
        assert!(r.check.contains(&"last".to_string()) && r.check.contains(&"first".to_string()));
        let text = t("HOLLOWAY- PIKE\nJORDAN R\n0483920175");
        let r = id_read("{\"last\":\"HOLLOWAY- PIKE\",\"first\":\"JORDAN\"}", &text, crate::ident::from_text(&text).as_ref()).unwrap();
        assert_eq!(r.identity.last.as_deref(), Some("HOLLOWAY-PIKE"));
        assert!(id_read("I cannot read this.", &[], None).is_none());
    }
}
