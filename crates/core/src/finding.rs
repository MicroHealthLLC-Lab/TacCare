//! Findings that have no box on the card but change what should be done next: a weak wrist
//! pulse, a blocked airway. They are kept as notes in fixed words, so that the rules in
//! `advice` can read them, whoever wrote them.
use crate::model::{Ms, Step};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Finding {
    RadialStrong,
    RadialWeak,
    RadialNone,
    Bleeding,
    BleedingStopped,
    Amputation,
    AirwayBlocked,
    AirwayClear,
    BreathHard,
    BreathEasy,
    QuietSide,
    HeadHit,
    NotObeying,
    Obeying,
    Pupils,
    FaceBurn,
    PelvisHurt,
    Fracture,
    EyeHurt,
    GutsOut,
    OpenChest,
    Vomiting,
    CannotSwallow,
    PillsTaken,
    NoLife,
    LifeBack,
    Cold,
}
use Finding::*;

/// The finding, the note that records it, what the AI is told it means, and other ways people write it.
type Row = (Finding, &'static str, &'static str, &'static [&'static str]);
const ROWS: &[Row] = &[
    (RadialStrong, "Radial pulse strong", "wrist pulse strong or normal", &["radial pulse strong", "strong radial", "good radial", "radial strong", "radial present", "radial pulse present", "wrist pulse strong", "strong wrist pulse", "strong pulse at the wrist", "radial pulse back"]),
    (RadialWeak, "Radial pulse weak", "wrist pulse weak, faint, thready or hard to feel", &["radial pulse weak", "weak radial", "radial weak", "thready radial", "radial thready", "faint radial", "wrist pulse weak", "weak wrist pulse", "weak pulse at the wrist", "wrist pulse is weak", "pulse is weak", "weak pulse", "thready pulse"]),
    (RadialNone, "No radial pulse", "no pulse at the wrist", &["no radial pulse", "no radial", "absent radial", "radial absent", "radial pulse absent", "no pulse at the wrist", "no wrist pulse", "cannot feel a radial", "can't feel a radial", "lost radial"]),
    (Bleeding, "Bleeding not controlled", "still bleeding, bleeding again, or blood soaking the bandage", &["bleeding not controlled", "uncontrolled bleeding", "still bleeding", "bleeding again", "bleeding through", "soaking through", "soaked through", "rebleeding", "won't stop bleeding", "will not stop bleeding", "heavy bleeding from", "heavy bleeding:", "spurting"]),
    (BleedingStopped, "Bleeding stopped", "bleeding is stopped or controlled", &["bleeding stopped", "bleeding controlled", "bleeding is controlled", "bleeding has stopped", "bleeding is stopped", "stopped the bleeding", "no longer bleeding", "hemostasis"]),
    (Amputation, "Amputation, full or partial", "arm, hand, leg or foot torn off or hanging", &["amputation", "amputated", "blown off", "torn off", "leg is gone", "arm is gone"]),
    (AirwayBlocked, "Airway not clear", "airway blocked: gurgling, bubbling, snoring or choking", &["airway not clear", "airway blocked", "airway obstructed", "gurgling", "snoring", "choking", "blood in the mouth", "blood in his mouth", "blood in her mouth"]),
    (AirwayClear, "Airway clear", "airway open and clear", &["airway clear", "airway is clear", "airway intact", "airway patent", "airway open"]),
    (BreathHard, "Breathing hard, or getting worse", "struggling to breathe, gasping, or too breathless to talk", &["breathing hard", "breathing worse", "breathing no better", "trouble breathing", "difficulty breathing", "struggling to breathe", "short of breath", "shortness of breath", "respiratory distress", "gasping", "labored breathing", "breathing is labored", "can't breathe", "cannot breathe", "hard to breathe"]),
    (BreathEasy, "Breathing easily", "breathing is easy, normal or better", &["breathing easily", "breathing easy", "breathing better", "breathing normally", "breathing normal", "breathing is normal", "easier to breathe", "breathing improved"]),
    (QuietSide, "No breath sounds on one side", "breath sounds missing or much quieter on one side", &["no breath sounds", "absent breath sounds", "breath sounds absent", "decreased breath sounds", "diminished breath sounds", "breath sounds decreased", "breath sounds diminished"]),
    (HeadHit, "Blow or wound to the head", "head or helmet hit, or head wounded", &["blow or wound to the head", "hit his head", "hit her head", "hit their head", "struck in the head", "blow to the head", "head wound", "head trauma", "head injury", "skull fracture"]),
    (NotObeying, "Does not follow simple commands", "does not do what they are asked, such as squeeze a hand", &["not following commands", "does not follow simple commands", "doesn't follow commands", "not obeying", "can't follow commands", "cannot follow commands", "unable to follow commands"]),
    (Obeying, "Follows simple commands", "does what they are asked, such as a thumbs up", &["follows commands", "follows simple commands", "following commands", "obeys commands"]),
    (Pupils, "Unequal or fixed pupils, or posturing", "pupils of different size, or arms and legs going stiff", &["unequal pupils", "unequal or fixed pupils", "pupils unequal", "blown pupil", "fixed pupil", "dilated pupil", "one pupil bigger", "posturing"]),
    (FaceBurn, "Face burned, or burned in a closed space", "face burned, or breathed smoke or fire in a closed space", &["face burned", "facial burn", "facial burns", "burned face", "burns to the face", "singed nose", "soot in the mouth", "soot in his mouth", "smoke inhalation", "inhalation injury"]),
    (PelvisHurt, "Pelvis hurts or looks broken", "pelvis or hips painful, unstable or broken", &["pelvis hurts", "pelvic pain", "pelvis unstable", "unstable pelvis", "pelvic fracture", "broken pelvis", "fractured pelvis", "hips hurt"]),
    (Fracture, "Suspected fracture", "broken or bent arm or leg, or bone showing", &["suspected fracture", "broken arm", "broken leg", "fractured", "fracture", "deformed leg", "deformed arm", "bone sticking out"]),
    (EyeHurt, "Eye hurt", "eye injured or something in it", &["eye hurt", "eye injury", "eye wound", "hurt eye", "something in his eye", "something in her eye", "fragment in the eye", "can't see out of", "cannot see out of"]),
    (GutsOut, "Guts showing", "guts or bowel outside the belly", &["guts showing", "guts out", "bowel showing", "bowel exposed", "exposed bowel", "eviscerated", "evisceration", "intestines"]),
    (OpenChest, "Open chest wound", "air going through a hole in the chest", &["open chest wound", "sucking chest wound", "hole in the chest", "hole in his chest", "hole in her chest"]),
    (Vomiting, "Vomiting", "vomiting or very sick to the stomach", &["vomiting", "vomited", "throwing up", "threw up", "nauseous", "nausea"]),
    (CannotSwallow, "Cannot swallow", "cannot swallow or take pills", &["cannot swallow", "can't swallow", "unable to swallow", "can't take pills", "cannot take pills"]),
    (PillsTaken, "Pill pack taken", "already took the wound pill pack", &["pill pack taken", "took the pill pack", "took his pill pack", "took her pill pack", "taken the pill pack", "took his pills", "took her pills"]),
    (NoLife, "No breathing, no pulse, no response", "no pulse at all and not breathing", &["no breathing, no pulse", "no breathing no pulse", "no signs of life", "cardiac arrest", "no pulse and not breathing", "not breathing, no pulse", "not breathing no pulse"]),
    (LifeBack, "Pulse or breathing came back", "pulse or breathing came back after it had stopped", &["pulse or breathing came back", "pulse came back", "pulse is back", "got a pulse back", "breathing came back", "breathing again"]),
    (Cold, "Cold or wet", "cold, wet or shivering", &["shivering", "soaking wet", "wet clothes", "very cold", "cold or wet", "hypothermic"]),
];

/// Findings of one kind: the newest is the one that counts.
const GROUPS: &[&[Finding]] = &[&[RadialStrong, RadialWeak, RadialNone], &[Bleeding, BleedingStopped], &[AirwayBlocked, AirwayClear], &[BreathHard, BreathEasy], &[NotObeying, Obeying], &[NoLife, LifeBack]];

impl Finding {
    pub fn all() -> impl Iterator<Item = Finding> {
        ROWS.iter().map(|r| r.0)
    }
    fn row(self) -> &'static Row {
        ROWS.iter().find(|r| r.0 == self).expect("every finding has a row")
    }
    /// The note that records it.
    pub fn note(self) -> &'static str {
        self.row().1
    }
    pub fn means(self) -> &'static str {
        self.row().2
    }
    /// One word for the AI to answer with, such as "RadialWeak".
    pub fn key(self) -> String {
        format!("{self:?}")
    }
    pub fn from_key(k: &str) -> Option<Finding> {
        Finding::all().find(|f| f.key().eq_ignore_ascii_case(k.trim()))
    }
    pub fn step(self) -> Option<Step> {
        Some(match self {
            Bleeding | BleedingStopped | Amputation => Step::M,
            AirwayBlocked | AirwayClear | FaceBurn => Step::A,
            BreathHard | BreathEasy | QuietSide | OpenChest => Step::R,
            RadialStrong | RadialWeak | RadialNone | PelvisHurt => Step::C,
            HeadHit | NotObeying | Obeying | Pupils | Cold => Step::H,
            PillsTaken => Step::P,
            EyeHurt | GutsOut => Step::W,
            Fracture => Step::S,
            Vomiting | CannotSwallow | NoLife | LifeBack => return None,
        })
    }
}

/// Lower case, plain apostrophes, single spaces, a space at each end.
pub fn plain(t: &str) -> String {
    format!(" {} ", t.to_lowercase().replace('\u{2019}', "'").split(|c: char| !(c.is_alphanumeric() || c == '\'' || c == ':' || c == ',')).filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" "))
}

/// Not a finding: it is denied, planned, or only to be watched for.
const NOT: &[&str] = &["no", "not", "never", "denies", "denied", "without", "isn't", "wasn't", "doesn't", "don't", "didn't", "if", "in case", "watch for", "check for", "look for", "monitor for", "looking for", "risk of", "rule out", "prevent", "stopped", "resolved", "any", "nor"];
pub fn denied(before: &str) -> bool {
    // Only the last few words, and not across a comma: "no pain, gurgling" is gurgling.
    let near = before.rsplit([',', ':']).next().unwrap_or("");
    let w: Vec<&str> = near.split_whitespace().rev().take(4).collect::<Vec<_>>().into_iter().rev().collect();
    let t = format!(" {} ", w.join(" "));
    NOT.iter().any(|n| t.contains(&format!(" {n} ")))
}

/// What one note says, by fixed words alone.
pub fn read(note: &str) -> Vec<Finding> {
    let t = plain(note);
    let mut out: Vec<Finding> = Vec::new();
    for (f, label, _, ways) in ROWS {
        let l = plain(label);
        let hit = t == l || ways.iter().any(|w| {
            let w = plain(w);
            let w = w.trim();
            t.match_indices(w).any(|(i, m)| {
                let edge = |c: Option<char>| c.is_none_or(|c| !c.is_alphanumeric());
                edge(t[..i].chars().last()) && edge(t[i + m.len()..].chars().next()) && !denied(&t[..i])
            })
        });
        if hit {
            out.push(*f);
        }
    }
    // "No radial pulse" also holds "radial pulse"; "unable to follow commands" holds "follow commands".
    if out.contains(&RadialNone) {
        out.retain(|f| !matches!(f, RadialStrong | RadialWeak));
    }
    if out.contains(&BleedingStopped) {
        out.retain(|f| *f != Bleeding);
    }
    if out.contains(&NotObeying) {
        out.retain(|f| *f != Obeying);
    }
    out
}

/// What all the notes say now, and when each was noted. Of two that disagree the newest counts.
pub fn standing(notes: &[(String, Ms, String, bool)]) -> Vec<(Finding, Ms)> {
    let mut out: Vec<(Finding, Ms)> = Vec::new();
    // Places that bleed, where the notes name them. One that stopped does not speak for the rest.
    let mut wet: Vec<String> = vec![];
    for (_, at, text, _) in notes {
        let place = text.split_once(": ").filter(|(h, _)| matches!(*h, "Heavy bleeding" | "Bleeding stopped")).map(|p| p.1.trim().to_lowercase());
        for f in read(text) {
            match (f, &place) {
                (Finding::Bleeding, Some(p)) if !wet.contains(p) => wet.push(p.clone()),
                (Finding::BleedingStopped, Some(p)) => {
                    wet.retain(|w| w != p);
                    if !wet.is_empty() { continue }
                }
                (Finding::BleedingStopped, None) => wet.clear(),
                _ => {}
            }
            let rivals = GROUPS.iter().find(|g| g.contains(&f));
            out.retain(|(o, _)| *o != f && !rivals.is_some_and(|g| g.contains(o)));
            out.push((f, *at));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn one_wound_that_stopped_does_not_hide_another() {
        let say = |v: &[&str]| standing(&v.iter().enumerate().map(|(i, t)| (i.to_string(), i as Ms, t.to_string(), true)).collect::<Vec<_>>()).into_iter().map(|f| f.0).collect::<Vec<_>>();
        assert_eq!(say(&["Heavy bleeding: left leg", "Bleeding stopped: left leg"]), [BleedingStopped]);
        assert_eq!(say(&["Heavy bleeding: groin", "Heavy bleeding: left leg", "Bleeding stopped: left leg"]), [Bleeding]);
        assert_eq!(say(&["Heavy bleeding: groin", "Heavy bleeding: left leg", "Bleeding stopped"]), [BleedingStopped]);
        assert_eq!(say(&["Heavy bleeding: groin", "Bleeding stopped: groin", "Bleeding again at recheck"]), [Bleeding]);
    }
    #[test]
    fn notes_are_read_and_denials_are_not() {
        for (n, want) in [
            ("Radial pulse weak", vec![RadialWeak]),
            ("No radial pulse", vec![RadialNone]),
            ("he has no trouble breathing", vec![]),
            ("watch for trouble breathing", vec![]),
            ("trouble breathing, no vomiting", vec![BreathHard]),
            ("not vomiting, gurgling", vec![AirwayBlocked]),
            ("bleeding is controlled", vec![BleedingStopped]),
            ("Heavy bleeding: left leg", vec![Bleeding]),
            ("Head injury, not following commands. Check again at 10 minutes.", vec![HeadHit, NotObeying]),
            ("No breathing, no pulse, no response", vec![NoLife]),
            ("Weapons cleared and secured", vec![]),
            ("He was choking on smoke, airway clear now", vec![AirwayBlocked, AirwayClear]),
        ] {
            assert_eq!(read(n), want, "{n}");
        }
        for f in Finding::all() {
            assert_eq!(read(f.note()), vec![f], "{f:?} must read back as itself");
            assert_eq!(Finding::from_key(&f.key()), Some(f));
        }
    }
    #[test]
    fn the_newest_of_two_that_disagree_counts() {
        let n = |at, t: &str| (String::new(), at, t.to_string(), true);
        let s = standing(&[n(1, "Radial pulse weak"), n(2, "Vomiting"), n(5, "Radial pulse strong")]);
        assert_eq!(s, vec![(Vomiting, 2), (RadialStrong, 5)]);
    }
}
