//! What the photo model is asked, and how its answer becomes suggestions. The model only
//! reports what can be seen. It is never asked how bad it is, what it means or what to do.
use crate::body::Region;
use serde_json::Value;

pub const PROMPT: &str = r#"You describe a casualty photo for a medic. Report only what is clearly visible. Use "unknown" whenever you are not sure. Do not guess. Do not give a diagnosis, severity or treatment.
Left and right mean the casualty's own left and right, not the viewer's.
Answer with JSON only, in exactly this shape:
{"person":true,"wounds":[{"type":"gunshot|laceration|burn|amputation|puncture|abrasion|unknown","region":"head|face|neck|chest|abdomen|pelvis|groin|back|buttocks|upper arm|forearm|hand|thigh|lower leg|foot|unknown","side":"left|right|unknown"}],"tourniquets":[{"limb":"arm|leg|unknown","side":"left|right|unknown","time_written":"HHMM or unknown"}],"dressing":false,"chest_seal":false,"airway_device":false}
Use [] when there are none."#;

fn word<'a>(v: &'a Value, k: &str) -> Option<&'a str> {
    let s = v[k].as_str()?.trim();
    (!s.is_empty() && !matches!(s.to_ascii_lowercase().as_str(), "unknown" | "none" | "n/a" | "unsure" | "hhmm" | "can't tell")).then_some(s)
}

/// Only words from the list are used. Anything else the model says is dropped.
fn known<'a>(v: &Value, k: &str, list: &[(&str, &'a str)]) -> Option<&'a str> {
    let w = word(v, k)?.to_ascii_lowercase();
    list.iter().find(|(a, _)| *a == w).map(|(_, b)| *b)
}

const TYPES: &[(&str, &str)] = &[("gunshot", "gunshot wound"), ("laceration", "laceration"), ("burn", "burn"), ("amputation", "amputation"), ("puncture", "puncture wound"), ("abrasion", "abrasion")];
const PLACES: &[(&str, &str)] = &[
    ("head", "head"), ("face", "face"), ("neck", "neck"), ("chest", "chest"), ("abdomen", "abdomen"), ("pelvis", "pelvis"), ("groin", "groin"), ("back", "back"), ("buttocks", "buttocks"),
    ("upper arm", "upper arm"), ("forearm", "forearm"), ("hand", "hand"), ("thigh", "thigh"), ("lower leg", "lower leg"), ("foot", "foot"),
];
const SIDES: &[(&str, &str)] = &[("left", "left"), ("right", "right")];
const LIMBS: &[(&str, &str)] = &[("arm", "arm"), ("leg", "leg")];

/// `None` when the answer is not usable at all. An empty list means nothing was seen.
pub fn parse(answer: &str) -> Option<Vec<String>> {
    let v: Value = serde_json::from_str(answer.get(answer.find('{')?..=answer.rfind('}')?)?).ok()?;
    v.as_object()?;
    if v["person"] == false {
        return Some(vec![]);
    }
    let mut out: Vec<String> = Vec::new();
    for w in v["wounds"].as_array().into_iter().flatten().take(8) {
        let (t, p, s) = (known(w, "type", TYPES), known(w, "region", PLACES), known(w, "side", SIDES));
        if t.is_none() && p.is_none() {
            continue;
        }
        // Side only where the body part has one, so "left neck" never appears.
        let sided = p.is_some_and(|p| p == "chest" || Region::ALL.iter().any(|r| r.side().is_some() && r.words().ends_with(p) && p != "chest"));
        let place = match (p, s) {
            (Some(p), Some(s)) if sided => format!(", {s} {p}"),
            (Some(p), None) if sided => format!(", {p}, side not clear"),
            (Some(p), _) => format!(", {p}"),
            _ => String::new(),
        };
        out.push(format!("Possible {}{place}", t.unwrap_or("wound")));
    }
    for t in v["tourniquets"].as_array().into_iter().flatten().take(4) {
        let limb = match (known(t, "limb", LIMBS), known(t, "side", SIDES)) {
            (Some(l), Some(s)) => format!(", {s} {l}"),
            (Some(l), None) => format!(", {l}, side not clear"),
            _ => String::new(),
        };
        let digits: String = word(t, "time_written").unwrap_or("").chars().filter(char::is_ascii_digit).collect();
        let ok = digits.len() == 4 && digits[..2] < *"24" && digits[2..] < *"60";
        out.push(format!("Tourniquet visible{limb}{}", if ok { format!(", {digits} written on it") } else { String::new() }));
    }
    for (k, t) in [("dressing", "Dressing visible"), ("chest_seal", "Chest seal visible"), ("airway_device", "Airway device visible")] {
        if v[k] == true {
            out.push(t.into());
        }
    }
    out.dedup();
    Some(out)
}

/// What a photo finding means for the card, once a person has agreed with it. `need` is set
/// when the picture did not show which side.
pub fn to_card(text: &str) -> Vec<crate::ai::Offer> {
    let t = text.to_lowercase().replace("possible ", "").replace(", side not clear", "").replace(" visible", "").replace(" written on it", "");
    // "Airway device" does not say which one.
    if t.starts_with("airway device") {
        return vec![];
    }
    crate::voice::parse(&t).items.into_iter().map(|i| crate::ai::Offer { body: i.body, words: text.into(), need: i.need, hhmm: i.hhmm }).collect()
}

#[cfg(test)]
mod tests {
    use super::{parse, to_card};
    #[test]
    fn a_confirmed_finding_lands_on_the_body() {
        use crate::{body::*, voice::Need, Body, Proc, TqAction};
        let f = |s: &str| to_card(s).into_iter().map(|o| (o.body, o.need)).rfind(|o| !matches!(o.0, Body::Mechanism { .. }));
        assert!(matches!(f("Possible gunshot wound, right thigh"), Some((Body::Wound { region: Region::RThigh, .. }, None))));
        assert!(matches!(f("Possible burn, forearm, side not clear"), Some((Body::Burn { .. }, Some(Need::Side)))));
        assert!(matches!(f("Tourniquet visible, right leg, 1432 written on it"), Some((Body::Tq { limb: Limb::RLeg, action: TqAction::Applied, .. }, None))));
        assert!(matches!(f("Tourniquet visible, arm, side not clear"), Some((Body::Tq { .. }, Some(Need::Side)))));
        assert!(matches!(f("Chest seal visible"), Some((Body::Proc { proc: Proc::ChestSeal, .. }, _))));
        assert!(matches!(f("Possible amputation, left lower leg"), Some((Body::Wound { region: Region::LLowerLeg, .. }, None))));
        assert!(f("Airway device visible").is_none());
        for t in ["Dressing visible", "Possible wound, abdomen", "Possible laceration, neck", "Possible puncture wound, back", "Possible abrasion, left hand"] { eprintln!("{t}: {:?}", f(t)); }
    }
    #[test]
    fn only_listed_words_become_suggestions() {
        let a = "```json\n{\"person\":true,\"wounds\":[{\"type\":\"gunshot\",\"region\":\"thigh\",\"side\":\"right\"},{\"type\":\"burn\",\"region\":\"forearm\",\"side\":\"unknown\"},{\"type\":\"fatal hemorrhage\",\"region\":\"soul\",\"side\":\"left\"},{\"type\":\"laceration\",\"region\":\"neck\",\"side\":\"left\"}],\"tourniquets\":[{\"limb\":\"leg\",\"side\":\"right\",\"time_written\":\"14:32\"},{\"limb\":\"arm\",\"side\":\"unknown\",\"time_written\":\"9999\"}],\"dressing\":true,\"chest_seal\":false}\n```";
        assert_eq!(parse(a).unwrap(), ["Possible gunshot wound, right thigh", "Possible burn, forearm, side not clear", "Possible laceration, neck", "Tourniquet visible, right leg, 1432 written on it", "Tourniquet visible, arm, side not clear", "Dressing visible"]);
    }
    #[test]
    fn nothing_seen_and_nonsense_are_different() {
        assert_eq!(parse(r#"{"person":false,"wounds":[{"type":"burn","region":"hand","side":"left"}]}"#), Some(vec![]));
        assert_eq!(parse(r#"{"person":true,"wounds":[],"tourniquets":[]}"#), Some(vec![]));
        assert_eq!(parse("I cannot help with that."), None);
        assert_eq!(parse("}{"), None);
    }
}
