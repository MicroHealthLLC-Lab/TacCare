//! One spelling for each unit, however it was typed.
//!
//! "1st Battalion, 75th Ranger Regiment", "1/75 RGR" and "1-75 rgr" are one unit. `key`
//! reduces a name to what identifies it; `canon` turns it into the spelling on the list.

/// How a battalion is written in front of its parent: 1-75 RGR, but 1/5 MAR.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Parts {
    None,
    Dash,
    Slash,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Unit {
    pub name: &'static str,
    pub full: &'static str,
    pub service: &'static str,
    pub parts: Parts,
}

const fn u(service: &'static str, name: &'static str, full: &'static str, parts: Parts) -> Unit {
    Unit { name, full, service, parts }
}
use Parts::{Dash, None as Whole, Slash};

/// A starter list so a new phone is not empty. It is not an official order of battle: the
/// unit's own roster is the authority, and its units are listed first once loaded.
pub const STARTER: &[Unit] = &[
    u("USA", "75 RGR", "75th Ranger Regiment", Dash),
    u("USA", "1 SFG", "1st Special Forces Group", Slash),
    u("USA", "3 SFG", "3rd Special Forces Group", Slash),
    u("USA", "5 SFG", "5th Special Forces Group", Slash),
    u("USA", "7 SFG", "7th Special Forces Group", Slash),
    u("USA", "10 SFG", "10th Special Forces Group", Slash),
    u("USA", "19 SFG", "19th Special Forces Group", Slash),
    u("USA", "20 SFG", "20th Special Forces Group", Slash),
    u("USA", "160 SOAR", "160th Special Operations Aviation Regiment", Slash),
    u("USA", "82 ABN", "82nd Airborne Division", Whole),
    u("USA", "101 ABN", "101st Airborne Division", Whole),
    u("USA", "11 ABN", "11th Airborne Division", Whole),
    u("USA", "173 ABN BDE", "173rd Airborne Brigade", Whole),
    u("USA", "10 MTN", "10th Mountain Division", Whole),
    u("USA", "1 AD", "1st Armored Division", Whole),
    u("USA", "1 CD", "1st Cavalry Division", Whole),
    u("USA", "1 ID", "1st Infantry Division", Whole),
    u("USA", "2 ID", "2nd Infantry Division", Whole),
    u("USA", "3 ID", "3rd Infantry Division", Whole),
    u("USA", "4 ID", "4th Infantry Division", Whole),
    u("USA", "7 ID", "7th Infantry Division", Whole),
    u("USA", "25 ID", "25th Infantry Division", Whole),
    u("USA", "28 ID", "28th Infantry Division", Whole),
    u("USA", "29 ID", "29th Infantry Division", Whole),
    u("USA", "34 ID", "34th Infantry Division", Whole),
    u("USA", "35 ID", "35th Infantry Division", Whole),
    u("USA", "36 ID", "36th Infantry Division", Whole),
    u("USA", "38 ID", "38th Infantry Division", Whole),
    u("USA", "40 ID", "40th Infantry Division", Whole),
    u("USA", "42 ID", "42nd Infantry Division", Whole),
    u("USA", "325 IN", "325th Infantry Regiment", Dash),
    u("USA", "501 PIR", "501st Parachute Infantry Regiment", Dash),
    u("USA", "504 PIR", "504th Parachute Infantry Regiment", Dash),
    u("USA", "505 PIR", "505th Parachute Infantry Regiment", Dash),
    u("USA", "508 PIR", "508th Parachute Infantry Regiment", Dash),
    u("USA", "503 IN", "503rd Infantry Regiment", Dash),
    u("USA", "509 IN", "509th Infantry Regiment", Dash),
    u("USA", "187 IN", "187th Infantry Regiment", Dash),
    u("USA", "327 IN", "327th Infantry Regiment", Dash),
    u("USA", "502 IN", "502nd Infantry Regiment", Dash),
    u("USA", "506 IN", "506th Infantry Regiment", Dash),
    u("USA", "14 IN", "14th Infantry Regiment", Dash),
    u("USA", "22 IN", "22nd Infantry Regiment", Dash),
    u("USA", "31 IN", "31st Infantry Regiment", Dash),
    u("USA", "87 IN", "87th Infantry Regiment", Dash),
    u("USA", "7 IN", "7th Infantry Regiment", Dash),
    u("USA", "15 IN", "15th Infantry Regiment", Dash),
    u("USA", "16 IN", "16th Infantry Regiment", Dash),
    u("USA", "18 IN", "18th Infantry Regiment", Dash),
    u("USA", "27 IN", "27th Infantry Regiment", Dash),
    u("USA", "35 IN", "35th Infantry Regiment", Dash),
    u("USA", "5 CAV", "5th Cavalry Regiment", Dash),
    u("USA", "7 CAV", "7th Cavalry Regiment", Dash),
    u("USA", "8 CAV", "8th Cavalry Regiment", Dash),
    u("USA", "12 CAV", "12th Cavalry Regiment", Dash),
    u("USA", "2 CR", "2nd Cavalry Regiment", Whole),
    u("USA", "3 CR", "3rd Cavalry Regiment", Whole),
    u("USA", "1 MED BDE", "1st Medical Brigade", Whole),
    u("USA", "30 MED BDE", "30th Medical Brigade", Whole),
    u("USA", "44 MED BDE", "44th Medical Brigade", Whole),
    u("USA", "62 MED BDE", "62nd Medical Brigade", Whole),
    u("USA", "65 MED BDE", "65th Medical Brigade", Whole),
    u("USMC", "1 MAR", "1st Marine Regiment", Slash),
    u("USMC", "2 MAR", "2nd Marine Regiment", Slash),
    u("USMC", "4 MAR", "4th Marine Regiment", Slash),
    u("USMC", "5 MAR", "5th Marine Regiment", Slash),
    u("USMC", "6 MAR", "6th Marine Regiment", Slash),
    u("USMC", "7 MAR", "7th Marine Regiment", Slash),
    u("USMC", "10 MAR", "10th Marine Regiment", Slash),
    u("USMC", "11 MAR", "11th Marine Regiment", Slash),
    u("USMC", "3 MLR", "3rd Marine Littoral Regiment", Whole),
    u("USMC", "12 MLR", "12th Marine Littoral Regiment", Whole),
    u("USMC", "MRR", "Marine Raider Regiment", Whole),
    u("USMC", "1 MARDIV", "1st Marine Division", Whole),
    u("USMC", "2 MARDIV", "2nd Marine Division", Whole),
    u("USMC", "3 MARDIV", "3rd Marine Division", Whole),
    u("USMC", "1 MLG", "1st Marine Logistics Group", Whole),
    u("USMC", "2 MLG", "2nd Marine Logistics Group", Whole),
    u("USMC", "3 MLG", "3rd Marine Logistics Group", Whole),
    u("USMC", "11 MEU", "11th Marine Expeditionary Unit", Whole),
    u("USMC", "13 MEU", "13th Marine Expeditionary Unit", Whole),
    u("USMC", "15 MEU", "15th Marine Expeditionary Unit", Whole),
    u("USMC", "22 MEU", "22nd Marine Expeditionary Unit", Whole),
    u("USMC", "24 MEU", "24th Marine Expeditionary Unit", Whole),
    u("USMC", "26 MEU", "26th Marine Expeditionary Unit", Whole),
    u("USMC", "31 MEU", "31st Marine Expeditionary Unit", Whole),
    u("USN", "SEAL TEAM 1", "Naval Special Warfare", Whole),
    u("USN", "SEAL TEAM 2", "Naval Special Warfare", Whole),
    u("USN", "SEAL TEAM 3", "Naval Special Warfare", Whole),
    u("USN", "SEAL TEAM 4", "Naval Special Warfare", Whole),
    u("USN", "SEAL TEAM 5", "Naval Special Warfare", Whole),
    u("USN", "SEAL TEAM 7", "Naval Special Warfare", Whole),
    u("USN", "SEAL TEAM 8", "Naval Special Warfare", Whole),
    u("USN", "SEAL TEAM 10", "Naval Special Warfare", Whole),
    u("USN", "NMCB 1", "Naval Mobile Construction Battalion 1", Whole),
    u("USN", "NMCB 3", "Naval Mobile Construction Battalion 3", Whole),
    u("USN", "NMCB 4", "Naval Mobile Construction Battalion 4", Whole),
    u("USN", "NMCB 5", "Naval Mobile Construction Battalion 5", Whole),
    u("USN", "NMCB 11", "Naval Mobile Construction Battalion 11", Whole),
    u("USN", "NMCB 133", "Naval Mobile Construction Battalion 133", Whole),
    u("USAF", "1 SOW", "1st Special Operations Wing", Whole),
    u("USAF", "24 SOW", "24th Special Operations Wing", Whole),
    u("USAF", "27 SOW", "27th Special Operations Wing", Whole),
    u("USAF", "352 SOW", "352nd Special Operations Wing", Whole),
    u("USAF", "353 SOW", "353rd Special Operations Wing", Whole),
    u("USAF", "21 STS", "21st Special Tactics Squadron", Whole),
    u("USAF", "22 STS", "22nd Special Tactics Squadron", Whole),
    u("USAF", "23 STS", "23rd Special Tactics Squadron", Whole),
    u("USAF", "24 STS", "24th Special Tactics Squadron", Whole),
    u("USAF", "38 RQS", "38th Rescue Squadron", Whole),
    u("USAF", "48 RQS", "48th Rescue Squadron", Whole),
    u("USAF", "58 RQS", "58th Rescue Squadron", Whole),
    u("USAF", "23 WG", "23rd Wing", Whole),
];

pub const COMPANIES: &[&str] = &["HHC", "A Co", "B Co", "C Co", "D Co", "E Co", "F Co", "G Co", "H Co"];

const LETTERS: &[(&str, &str)] = &[("ALPHA", "A"), ("ALFA", "A"), ("BRAVO", "B"), ("CHARLIE", "C"), ("DELTA", "D"), ("ECHO", "E"), ("FOXTROT", "F"), ("GOLF", "G"), ("HOTEL", "H"), ("INDIA", "I"), ("KILO", "K"), ("LIMA", "L")];

fn word(w: &str) -> Option<&str> {
    Some(match w {
        "THE" | "OF" | "AND" | "BATTALION" | "BN" | "BATT" | "REGIMENT" | "REGT" | "RGT" | "REG" => return None,
        "COMPANY" | "COY" => "CO",
        "RANGER" | "RANGERS" => "RGR",
        "INFANTRY" | "INF" => "IN",
        "AIRBORNE" => "ABN",
        "MOUNTAIN" => "MTN",
        "ARMOR" | "ARMORED" | "ARMOUR" => "AR",
        "CAVALRY" => "CAV",
        "BRIGADE" => "BDE",
        "DIVISION" => "DIV",
        "SQUADRON" => "SQDN",
        "PLATOON" => "PLT",
        "MEDICAL" => "MED",
        "MARINE" | "MARINES" => "MAR",
        "PARACHUTE" => "PARA",
        w => w,
    })
}

/// What identifies a unit, with spelling, order and punctuation taken out.
pub fn key(s: &str) -> Vec<String> {
    let up = s.to_uppercase();
    let mut t: Vec<String> = up
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(|w| {
            let n = w.trim_end_matches(|c: char| c.is_ascii_alphabetic());
            if !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()) && matches!(&w[n.len()..], "ST" | "ND" | "RD" | "TH" | "D") { n } else { w }
        })
        .filter_map(word)
        .map(|w| if w.bytes().all(|b| b.is_ascii_digit()) { w.trim_start_matches('0').to_string() } else { w.to_string() })
        .filter(|w| !w.is_empty())
        .collect();
    for i in 1..t.len() {
        if let Some((_, l)) = LETTERS.iter().find(|(p, _)| t[i] == "CO" && *p == t[i - 1]) {
            t[i - 1] = (*l).into();
        }
    }
    let swap = |t: &mut Vec<String>, from: &[&str], to: &str| {
        if let Some(i) = t.windows(from.len()).position(|w| w == from) {
            t.splice(i..i + from.len(), (!to.is_empty()).then(|| to.to_string()));
        }
    };
    for (from, to) in [(&["PARA", "IN"][..], "PIR"), (&["SPECIAL", "FORCES", "GROUP"], "SFG"), (&["SF", "GROUP"], "SFG"), (&["SPECIAL", "OPERATIONS", "AVIATION"], "SOAR"), (&["IN", "DIV"], "ID"), (&["AR", "DIV"], "AD"), (&["CAV", "DIV"], "CD"), (&["MAR", "DIV"], "MARDIV"), (&["ABN", "DIV"], "ABN"), (&["MTN", "DIV"], "MTN")] {
        swap(&mut t, from, to);
    }
    // A company may be written before or after its battalion.
    let co = t.iter().position(|w| w == "HHC").map(|i| (i, 1)).or_else(|| t.windows(2).position(|w| w[1] == "CO" && w[0].len() == 1).map(|i| (i, 2)));
    if let Some((i, n)) = co.filter(|c| c.0 > 0) {
        let c: Vec<String> = t.drain(i..i + n).collect();
        t.splice(0..0, c);
    }
    t
}

pub fn same(a: &str, b: &str) -> bool {
    let k = key(a);
    !k.is_empty() && k == key(b)
}

/// "A Co, 1-75 RGR"
pub fn build(parent: &Unit, battalion: Option<u8>, company: Option<&str>) -> String {
    let base = match (battalion, parent.parts) {
        (Some(n), Dash) => format!("{n}-{}", parent.name),
        (Some(n), Slash) => format!("{n}/{}", parent.name),
        _ => parent.name.to_string(),
    };
    company.map_or(base.clone(), |c| format!("{c}, {base}"))
}

/// The list's spelling of this unit, or the text tidied up if the unit is not known.
pub fn canon<'a>(raw: &str, known: impl IntoIterator<Item = &'a str>) -> String {
    let k = key(raw);
    if k.is_empty() {
        return String::new();
    }
    if let Some(n) = known.into_iter().find(|n| key(n) == k) {
        return n.to_string();
    }
    let (co, rest) = match k.as_slice() {
        [h, r @ ..] if h == "HHC" => (Some("HHC".to_string()), r),
        [l, c, r @ ..] if c == "CO" && l.len() == 1 => (Some(format!("{l} Co")), r),
        r => (None, r),
    };
    if let (Some(c), []) = (&co, rest) {
        return c.clone();
    }
    for p in STARTER {
        let pk = key(p.name);
        if rest == pk {
            return build(p, None, co.as_deref());
        }
        if p.parts != Whole && rest.len() == pk.len() + 1 && rest[1..] == pk[..] {
            if let Ok(n) = rest[0].parse::<u8>() {
                return build(p, Some(n), co.as_deref());
            }
        }
    }
    raw.split_whitespace().collect::<Vec<_>>().join(" ").to_uppercase()
}

/// Every word typed starts a word of the unit's short or full name.
pub fn matches(query: &str, name: &str, full: &str) -> bool {
    let (q, mut n) = (key(query), key(name));
    n.extend(key(full));
    n.extend(full.to_uppercase().split_whitespace().map(str::to_string));
    q.iter().all(|w| n.iter().any(|x| x.starts_with(w.as_str())))
}

/// Battalions and companies the typed text spells out: "c co 1-75" gives "C Co, 1-75 RGR".
pub fn spelled(query: &str) -> Vec<String> {
    let k = key(query);
    let (co, rest) = match k.as_slice() {
        [h, r @ ..] if h == "HHC" => (Some("HHC".to_string()), r),
        [l, c, r @ ..] if c == "CO" && l.len() == 1 => (Some(format!("{l} Co")), r),
        [l, r @ ..] if l.len() == 1 && l.as_bytes()[0].is_ascii_alphabetic() => (Some(format!("{l} Co")), r),
        r => (None, r),
    };
    let [bn, num, more @ ..] = rest else { return vec![] };
    let Some(n) = bn.parse::<u8>().ok().filter(|n| (1..=9).contains(n)) else { return vec![] };
    if !num.bytes().all(|b| b.is_ascii_digit()) {
        return vec![];
    }
    STARTER.iter().filter(|p| p.parts != Whole).filter(|p| { let pk = key(p.name); pk[0] == *num && more.iter().all(|m| pk[1..].iter().any(|x| x.starts_with(m.as_str()))) }).map(|p| build(p, Some(n), co.as_deref())).collect()
}

/// Units on the list that the typed one may be a second spelling of.
pub fn near<'a>(raw: &str, known: impl IntoIterator<Item = &'a str>) -> Vec<String> {
    let k = key(raw);
    let nums = |k: &[String]| k.iter().filter(|w| w.bytes().all(|b| b.is_ascii_digit())).cloned().collect::<Vec<_>>();
    let n = nums(&k);
    if n.is_empty() {
        return vec![];
    }
    known.into_iter().filter(|x| { let y = key(x); y != k && nums(&y) == n && (y.starts_with(&k) || k.starts_with(&y) || y.iter().zip(&k).filter(|(a, b)| a != b).count() <= 1) }).map(str::to_string).take(3).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_spelling() {
        for s in ["1-75 RGR", "1/75 rgr", "1st Battalion, 75th Ranger Regiment", "1 BN 75 RGR RGT", "1ST BN, 75TH RANGERS", "01-75 RGR"] {
            assert_eq!(canon(s, []), "1-75 RGR", "{s}");
        }
        for s in ["C Co, 1-75 RGR", "Charlie Company 1-75 Ranger Regiment", "1-75 RGR, C CO", "C COY 1/75 RGR"] {
            assert_eq!(canon(s, []), "C Co, 1-75 RGR", "{s}");
        }
        for (s, want) in [("82nd Airborne Division", "82 ABN"), ("82d ABN DIV", "82 ABN"), ("1st Cavalry Division", "1 CD"), ("1st Infantry Division", "1 ID"), ("1st Cav", "1ST CAV"), ("2nd Battalion 504th Parachute Infantry Regiment", "2-504 PIR"), ("1st Battalion, 5th Marines", "1/5 MAR"), ("3rd Battalion, 160th SOAR", "3/160 SOAR"), ("2nd Bn, 3rd Special Forces Group", "2/3 SFG"), ("HHC 1-501 PIR", "HHC, 1-501 PIR"), ("test  platoon 9", "TEST PLATOON 9"), ("1st Marine Division", "1 MARDIV")] {
            assert_eq!(canon(s, []), want, "{s}");
        }
    }

    #[test]
    fn different_units_stay_apart() {
        for (a, b) in [("1-75 RGR", "2-75 RGR"), ("A Co, 1-75 RGR", "B Co, 1-75 RGR"), ("1 ID", "1 CD"), ("7 IN", "7 CAV"), ("1 MAR", "1 MARDIV"), ("1-7 IN", "1/7 MAR"), ("75 RGR", "1-75 RGR"), ("1 ID", "1-1 ID")] {
            assert!(!same(a, b), "{a} / {b}");
        }
        for (i, a) in STARTER.iter().enumerate() {
            for b in &STARTER[i + 1..] {
                assert!(!same(a.name, b.name), "{} / {}", a.name, b.name);
            }
            assert_eq!(canon(a.name, []), a.name);
            assert!(same(a.name, &canon(a.name, ["X"])));
        }
    }

    #[test]
    fn the_list_wins_and_search_finds() {
        assert_eq!(canon("test detachment 4", ["Test Det 4", "TEST DETACHMENT-4"]), "TEST DETACHMENT-4");
        assert_eq!(spelled("1-75"), ["1-75 RGR"]);
        assert_eq!(spelled("c co 1-75"), ["C Co, 1-75 RGR"]);
        assert_eq!(spelled("c 1-75 r"), ["C Co, 1-75 RGR"]);
        assert_eq!(spelled("1/7"), ["1/7 SFG", "1-7 IN", "1-7 CAV", "1/7 MAR"]);
        assert!(matches("rang", "75 RGR", "75th Ranger Regiment") && matches("75th", "75 RGR", "75th Ranger Regiment") && matches("airb", "82 ABN", "82nd Airborne Division"));
        assert!(!matches("76", "75 RGR", "75th Ranger Regiment"));
        assert_eq!(near("1-75", ["1-75 RGR", "2-75 RGR"]), ["1-75 RGR"]);
        assert_eq!(canon("  ", []), "");
    }
}
