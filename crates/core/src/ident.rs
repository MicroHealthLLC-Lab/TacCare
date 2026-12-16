//! Reading identity from an ID barcode, or from text recognized on a card or dog tag.
use crate::model::Identity;

#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Found {
    pub identity: Identity,
    /// True when a check digit or fixed layout proved the read.
    pub strong: bool,
    pub source: String,
}

fn kv<'a>(s: &'a str, key: &str) -> Option<&'a str> {
    s.lines().find_map(|l| {
        let l = l.trim();
        let l = l.strip_prefix("DL").filter(|r| r.starts_with(key)).unwrap_or(l);
        l.strip_prefix(key).map(str::trim).filter(|v| !v.is_empty() && *v != "NONE" && *v != "unavl")
    })
}

/// Barcodes. Driver's licences use a published layout (AAMVA). A bare 10-digit code is
/// treated as a DoD ID number. Current military ID barcodes are not decoded beyond that:
/// their layout is controlled, so the number is matched against the roster instead.
pub fn barcode(raw: &str) -> Option<Found> {
    let t = raw.trim();
    if t.contains("ANSI ") || t.starts_with("@") {
        let mut id = Identity { last: kv(t, "DCS").map(up), first: kv(t, "DAC").map(up), mi: kv(t, "DAD").and_then(|s| s.chars().next()).map(|c| c.to_string()), ..Default::default() };
        id.sex = kv(t, "DBC").and_then(|s| match s.chars().next() { Some('1') => Some("M".into()), Some('2') => Some("F".into()), _ => None });
        id.weight_lb = kv(t, "DAW").and_then(|w| w.parse().ok());
        return (id.last.is_some()).then(|| Found { identity: id, strong: true, source: "Driver's license".into() });
    }
    let digits: String = t.chars().filter(char::is_ascii_digit).collect();
    if digits.len() == 10 && t.len() <= 12 {
        return Some(Found { identity: Identity { dod_id: Some(digits), ..Default::default() }, strong: true, source: "DoD ID number".into() });
    }
    None
}

fn up(s: &str) -> String {
    s.trim().to_uppercase()
}

fn mrz_digit(s: &str) -> Option<u32> {
    let w = [7, 3, 1];
    s.chars().enumerate().map(|(i, c)| match c { '0'..='9' => Some(c as u32 - 48), 'A'..='Z' => Some(c as u32 - 55), '<' => Some(0), _ => None }.map(|v| v * w[i % 3])).sum::<Option<u32>>().map(|s| s % 10)
}

/// Passport machine-readable lines, with the check digit verified.
fn mrz(lines: &[String]) -> Option<Found> {
    let clean: Vec<String> = lines.iter().map(|l| l.replace([' ', '«'], "").to_uppercase()).collect();
    let i = clean.iter().position(|l| l.starts_with("P<") && l.len() >= 30)?;
    let names = clean[i].get(5..)?;
    let (last, first) = names.split_once("<<")?;
    let l2 = clean.get(i + 1)?;
    let ok = mrz_digit(l2.get(0..9)?)? == l2.chars().nth(9)?.to_digit(10)?;
    let sex = match l2.chars().nth(20) { Some('M') => Some("M".to_string()), Some('F') => Some("F".to_string()), _ => None };
    let first = first.split("<<").next().unwrap_or("").replace('<', " ").trim().to_string();
    Some(Found { identity: Identity { last: Some(last.replace('<', " ").trim().into()), first: (!first.is_empty()).then_some(first), sex, ..Default::default() }, strong: ok, source: "Passport".into() })
}

pub fn blood(line: &str) -> Option<String> {
    let u = line.to_uppercase().replace(['.', ','], " ");
    let t: Vec<&str> = u.split_whitespace().collect();
    for (i, w) in t.iter().enumerate() {
        // Text readers often see the letter O as a zero.
        for abo in ["AB", "A", "B", "O", "0"] {
            if let Some(r) = w.strip_prefix(abo) {
                let abo = if abo == "0" { "O" } else { abo };
                let r = if r.is_empty() { t.get(i + 1).copied().unwrap_or("") } else { r };
                match r {
                    "+" | "POS" | "POSITIVE" => return Some(format!("{abo}+")),
                    "-" | "NEG" | "NEGATIVE" => return Some(format!("{abo}-")),
                    _ => {}
                }
            }
        }
    }
    None
}

/// Two slips text readers make on names: a gap beside a hyphen, and 0 or 1 in a word for O or I.
pub fn tidy(line: &str) -> String {
    let mut l = line.to_string();
    if l.contains(char::is_alphabetic) {
        l = l.replace("- ", "-").replace(" -", "-");
    }
    l.split(' ').map(|w| {
        let a = w.chars().filter(|c| c.is_alphabetic()).count();
        let odd = w.chars().filter(|c| matches!(c, '0' | '1')).count();
        if a >= 3 && odd > 0 && odd <= 2 && !w.contains(|c: char| ('2'..='9').contains(&c)) { w.replace('0', "O").replace('1', "I") } else { w.to_string() }
    }).collect::<Vec<_>>().join(" ")
}

/// Text lines from a card or dog tag. Dog tags: name lines, then number, blood type,
/// religion. Layouts differ by service, so each line is judged by its content.
pub fn from_text(lines: &[String]) -> Option<Found> {
    let lines: &[String] = &lines.iter().map(|l| if l.contains('<') { l.clone() } else { tidy(l) }).collect::<Vec<_>>();
    if let Some(f) = mrz(lines) {
        return Some(f);
    }
    let mut id = Identity::default();
    let mut words: Vec<String> = Vec::new();
    const SKIP: &[&str] = &["UNITED", "STATES", "ARMED", "FORCES", "IDENTIFICATION", "CARD", "GENEVA", "CONVENTIONS", "ARMY", "NAVY", "MARINE", "CORPS", "AIR", "FORCE", "ACTIVE", "DUTY", "EXPIRATION", "DATE", "AFFILIATION", "AGENCY", "DEPARTMENT", "RANK", "PAY", "GRADE", "UNIFORMED", "SERVICES", "DOD", "ID", "NUMBER", "ISSUE", "SEX", "BLOOD", "TYPE"];
    const FAITH: &[&str] = &["CATHOLIC", "CHRISTIAN", "PROTESTANT", "BAPTIST", "METHODIST", "LUTHERAN", "JEWISH", "ISLAM", "MUSLIM", "BUDDHIST", "HINDU", "ATHEIST", "AGNOSTIC", "NO PREFERENCE", "NO RELIGIOUS", "NONE", "ORTHODOX", "LDS", "MORMON", "PRESBYTERIAN", "EPISCOPAL", "PAGAN", "WICCAN", "NO PREF", "ROMAN"];
    for l in lines {
        let u = l.trim().to_uppercase();
        if u.is_empty() || FAITH.iter().any(|f| u.contains(f)) {
            continue;
        }
        if u.contains("ARMY") { id.service.get_or_insert("USA".into()); }
        if u.contains("MARINE") || u.contains("USMC") { id.service.get_or_insert("USMC".into()); }
        if u.contains("NAVY") || u.split_whitespace().any(|w| w == "USN") { id.service.get_or_insert("USN".into()); }
        if u.contains("AIR FORCE") || u.contains("USAF") { id.service.get_or_insert("USAF".into()); }
        let d: String = u.chars().filter(char::is_ascii_digit).collect();
        if d.len() == 10 && u.chars().all(|c| c.is_ascii_digit() || " -:".contains(c) || c.is_alphabetic()) {
            id.dod_id = Some(d);
            continue;
        }
        // An older tag carries a full Social Security number. Keep four digits only.
        if d.len() == 9 && u.chars().all(|c| c.is_ascii_digit() || " -".contains(c)) {
            id.last4 = Some(d[5..].into());
            continue;
        }
        if let Some(b) = blood(&u) {
            id.blood = Some(b);
            if u.split_whitespace().count() <= 3 { continue; }
        }
        let alpha = u.chars().filter(|c| c.is_alphabetic()).count();
        if d.is_empty() && alpha >= 2 && alpha * 10 >= u.len() * 7 && !u.split_whitespace().any(|w| SKIP.contains(&w.trim_matches(|c: char| !c.is_alphabetic()))) {
            words.push(u);
        }
    }
    if let Some(n) = words.iter().find(|w| w.contains(',')).cloned() {
        let (l, f) = n.split_once(',').unwrap();
        set_names(&mut id, l, f);
    } else if words.len() >= 2 {
        let (l, f) = (words[0].clone(), words[1].clone());
        set_names(&mut id, &l, &f);
    } else if let Some(w) = words.first() {
        id.last = Some(w.clone());
    }
    (id.last.is_some() || id.dod_id.is_some()).then(|| Found { strong: false, source: "Card or tag text".into(), identity: id })
}

fn set_names(id: &mut Identity, last: &str, first: &str) {
    id.last = Some(last.trim().to_string());
    let mut f: Vec<&str> = first.split_whitespace().collect();
    if f.len() > 1 && f[f.len() - 1].trim_matches('.').len() == 1 {
        id.mi = f.pop().map(|s| s.trim_matches('.').to_string());
    }
    if !f.is_empty() {
        id.first = Some(f.join(" "));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn l(s: &str) -> Vec<String> {
        s.lines().map(String::from).collect()
    }

    #[test]
    fn army_style_tag() {
        let f = from_text(&l("TEST-ADAMS\nJORDAN A\n9999900001\nO POS\nNO PREFERENCE")).unwrap().identity;
        assert_eq!((f.last.as_deref(), f.first.as_deref(), f.mi.as_deref()), (Some("TEST-ADAMS"), Some("JORDAN"), Some("A")));
        assert_eq!((f.dod_id.as_deref(), f.blood.as_deref()), (Some("9999900001"), Some("O+")));
    }

    #[test]
    fn slips_of_the_text_reader() {
        let f = from_text(&l("0STROM\nMORGAN\n0295831746\n0 POS")).unwrap().identity;
        assert_eq!((f.last.as_deref(), f.first.as_deref(), f.blood.as_deref()), (Some("OSTROM"), Some("MORGAN"), Some("O+")));
        assert!(blood("10 POS").is_none() && blood("0295831746").is_none());
    }
    #[test]
    fn an_old_tag_never_keeps_the_full_number() {
        let f = from_text(&l("TEST-BAKER, CASEY\n000-00-2280\nA NEG")).unwrap();
        assert_eq!(f.identity.last4.as_deref(), Some("2280"));
        assert!(!serde_json::to_string(&f).unwrap().contains("000002280"));
    }

    #[test]
    fn licence_and_dod_barcodes() {
        let aamva = "@\n\u{1e}\rANSI 636000100002DL00410278ZV03190008DLDAQT64235789\nDCSSAMPLE\nDACMICHAEL\nDADJOHN\nDBC1\nDAW185\n";
        let f = barcode(aamva).unwrap().identity;
        assert_eq!((f.last.as_deref(), f.first.as_deref(), f.sex.as_deref(), f.weight_lb), (Some("SAMPLE"), Some("MICHAEL"), Some("M"), Some(185)));
        assert_eq!(barcode("9999900001").unwrap().identity.dod_id.as_deref(), Some("9999900001"));
        assert!(barcode("012345678905").is_none());
    }

    #[test]
    fn passport_check_digit() {
        let f = from_text(&l("P<UTOERIKSSON<<ANNA<MARIA<<<<<<<<<<<<<<<<<<<\nL898902C36UTO7408122F1204159ZE184226B<<<<<10")).unwrap();
        assert!(f.strong);
        assert_eq!((f.identity.last.as_deref(), f.identity.first.as_deref(), f.identity.sex.as_deref()), (Some("ERIKSSON"), Some("ANNA MARIA"), Some("F")));
    }
}
