//! Finding a casualty on this phone, and telling whether a scanned ID belongs to someone who
//! already has a record here.
use crate::card::Card;
use crate::handoff;
use crate::model::*;

fn up(s: &str) -> String {
    s.trim().to_uppercase()
}
/// How alike two words are, 1 being the same.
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

/// Everything on one card that a person might search by.
fn words(c: &Card) -> String {
    let i = &c.identity;
    let mut v: Vec<String> = [&i.rank, &i.service, &i.unit, &i.blood, &i.sex].into_iter().flatten().cloned().collect();
    v.extend(i.allergies.iter().map(|a| format!("allergy {a}")));
    v.extend(c.evac.map(|e| e.label().to_string()));
    v.extend(handoff::mist(c, None).into_iter().filter(|m| m.1 != "Not recorded").map(|m| m.1));
    v.extend(c.notes.iter().map(|n| n.2.clone()));
    if c.tqs.values().any(|q| q.on()) { v.push("tourniquet".into()) }
    if c.mechanisms.contains(&Mechanism::Gsw) { v.push("gunshot".into()) }
    if i.is_empty() { v.push("unidentified unknown".into()) }
    v.push(if c.closed { "closed" } else { "open" }.into());
    up(&v.join(" "))
}

/// Positions of the cards that fit, best first. Every word typed or spoken has to fit.
pub fn find(cards: &[Card], query: &str) -> Vec<usize> {
    const SKIP: &[&str] = &["CASUALTY", "PATIENT", "THE", "WITH", "A", "AN", "FIND", "SHOW", "ME", "NUMBER", "OPEN", "GUY", "NAMED", "AND"];
    const NUMBERS: &[&str] = &["ZERO", "ONE", "TWO", "THREE", "FOUR", "FIVE", "SIX", "SEVEN", "EIGHT", "NINE", "TEN", "ELEVEN", "TWELVE"];
    let all: Vec<String> = query.split(|c: char| !c.is_alphanumeric() && c != '+' && c != '-').filter(|w| !w.is_empty()).map(up).collect();
    let q: Vec<String> = all.iter().filter(|w| all.len() == 1 || !SKIP.contains(&w.as_str())).map(|w| NUMBERS.iter().position(|n| n == w).map_or(w.clone(), |n| n.to_string())).collect();
    let mut out: Vec<(u32, i64, usize)> = cards.iter().enumerate().filter_map(|(at, c)| {
        let i = &c.identity;
        let (last, first) = (up(i.last.as_deref().unwrap_or("")), up(i.first.as_deref().unwrap_or("")));
        let text = words(c);
        let mut score = 0;
        for w in &q {
            let digits = w.chars().all(|c| c.is_ascii_digit());
            let num = w.strip_prefix('C').filter(|n| !n.is_empty()).unwrap_or(w).parse::<u32>().ok();
            score += if num == Some(c.number) && w.len() < 4 || last.starts_with(w.as_str()) || digits && w.len() >= 4 && (i.last4.as_deref() == Some(w) || i.dod_id.as_deref().is_some_and(|d| d.starts_with(w.as_str()) || d.ends_with(w.as_str()))) {
                0
            } else if first.starts_with(w.as_str()) || last.split([' ', '-']).any(|p| p.starts_with(w.as_str())) {
                1
            } else if !digits && w.len() > 2 && text.split(|c: char| !c.is_alphanumeric() && c != '+' && c != '-').any(|t| t.starts_with(w.as_str())) {
                3
            } else if !digits && w.len() > 3 && last.split([' ', '-']).chain([first.as_str()]).any(|p| p.len() > 3 && alike(w, p) >= 0.7) {
                4
            } else {
                return None;
            };
        }
        Some((score, -c.last_activity, at))
    }).collect();
    out.sort();
    out.into_iter().map(|x| x.2).collect()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Same {
    /// The same number, or name and last four.
    Yes,
    Likely,
    Maybe,
}

/// Whether two identities are one person, and what to look at. `None`: clearly not.
pub fn same(a: &Identity, b: &Identity) -> Option<(Same, String)> {
    let eq = |x: &Option<String>, y: &Option<String>| match (x, y) { (Some(x), Some(y)) => Some(up(x) == up(y)), _ => None };
    let close = |x: &Option<String>, y: &Option<String>| matches!((x, y), (Some(x), Some(y)) if x.len() > 3 && alike(&up(x), &up(y)) >= 0.75);
    let (dod, four) = (eq(&a.dod_id, &b.dod_id), eq(&a.last4, &b.last4));
    let (last, first) = (eq(&a.last, &b.last), eq(&a.first, &b.first));
    // "JOHN" and "JOHN PAUL", or "J".
    let first = first.or(None).map(|f| f || matches!((&a.first, &b.first), (Some(x), Some(y)) if { let (x, y) = (up(x), up(y)); x.starts_with(&y) || y.starts_with(&x) }));
    let off_by_one = matches!((&a.dod_id, &b.dod_id), (Some(x), Some(y)) if x.len() == y.len() && x.chars().zip(y.chars()).filter(|(p, q)| p != q).count() == 1);
    if dod == Some(true) {
        return Some(if last == Some(false) && !close(&a.last, &b.last) { (Same::Likely, "Same DoD ID, different last name. Check.".into()) } else { (Same::Yes, "Same DoD ID".into()) });
    }
    let name = last == Some(true) && first != Some(false);
    if dod == Some(false) {
        return match (name && first == Some(true), off_by_one) {
            (true, true) => Some((Same::Likely, "Same name, and one digit of the DoD ID differs. Check.".into())),
            (true, false) => Some((Same::Maybe, "Same name, different DoD ID".into())),
            (false, true) if last == Some(true) || close(&a.last, &b.last) => Some((Same::Maybe, "DoD ID differs by one digit".into())),
            _ => None,
        };
    }
    match (name, four) {
        (true, Some(true)) => Some((Same::Yes, "Same name and last 4".into())),
        (true, Some(false)) => Some((Same::Maybe, "Same name, different last 4".into())),
        (true, None) if first == Some(true) => Some((Same::Likely, "Same name".into())),
        (true, None) => Some((Same::Maybe, "Same last name".into())),
        (false, Some(true)) if close(&a.last, &b.last) && first != Some(false) => Some((Same::Likely, "Nearly the same name, same last 4".into())),
        (false, None) if close(&a.last, &b.last) && first == Some(true) => Some((Same::Maybe, "Nearly the same name".into())),
        _ => None,
    }
}

/// Every record on this phone that may be this person, surest first, then newest.
pub fn matches(cards: &[Card], id: &Identity) -> Vec<(usize, Same, String)> {
    let mut v: Vec<(usize, Same, String)> = cards.iter().enumerate().filter_map(|(i, c)| same(&c.identity, id).map(|(s, w)| (i, s, w))).collect();
    v.sort_by_key(|(i, s, _)| (*s, -cards[*i].last_activity));
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::body::{Region, View};
    fn id(last: &str, first: &str, dod: &str, four: &str) -> Identity {
        let o = |s: &str| (!s.is_empty()).then(|| s.to_string());
        Identity { last: o(last), first: o(first), dod_id: o(dod), last4: o(four), ..Default::default() }
    }
    fn card(n: u32, i: Identity, body: Vec<Body>) -> Card {
        let ev: Vec<Event> = [Body::Created { number: n }, Body::Identity { id: i }].into_iter().chain(body).enumerate().map(|(k, body)| Event { id: format!("{n}-{k}"), casualty: n.to_string(), at: n as i64 * 1000 + k as i64, recorded: n as i64 * 1000, author: Author::default(), device: String::new(), method: Method::Tap, confirmed: true, check: None, body }).collect();
        Card::build(&ev)
    }
    #[test]
    fn one_person_is_told_from_another() {
        let a = id("TEST-SMITH", "JOHN", "9999900001", "1234");
        let s = |b: Identity| same(&a, &b).map(|x| x.0);
        assert_eq!(s(id("TEST-SMITH", "JOHN", "9999900001", "")), Some(Same::Yes));
        assert_eq!(s(id("", "", "9999900001", "")), Some(Same::Yes));
        assert_eq!(s(id("TEST-SMITH", "JOHN", "", "1234")), Some(Same::Yes));
        assert_eq!(s(id("TEST-SMITH", "JOHN", "9999900007", "")), Some(Same::Likely), "one misread digit");
        assert_eq!(s(id("TEST-SMITH", "JOHN", "9999955557", "")), Some(Same::Maybe), "two people can share a name");
        assert_eq!(s(id("TEST-SMITH", "JOHN", "", "")), Some(Same::Likely));
        assert_eq!(s(id("TEST-SMITH", "", "", "")), Some(Same::Maybe));
        assert_eq!(s(id("TEST-SMITH", "MARIA", "", "")), None);
        assert_eq!(s(id("TEST-SM1TH", "JOHN", "", "1234")), Some(Same::Likely), "one misread letter");
        assert_eq!(s(id("TEST-JONES", "JOHN", "", "1234")), None);
        assert_eq!(s(id("TEST-JONES", "JOHN", "9999900001", "")), Some(Same::Likely));
        assert_eq!(s(Identity::default()), None);
    }
    #[test]
    fn a_record_is_found_by_anything_on_it() {
        let c = vec![
            card(1, id("TEST-SMITH", "JOHN", "9999900001", "1234"), vec![Body::Wound { region: Region::LThigh, view: View::Front, mechanism: None, kind: Some("Gunshot wound".into()) }]),
            card(2, id("TEST-GARCIA", "ANA", "", "7788"), vec![Body::Evac { value: Evac::Urgent }, Body::Med { class: MedClass::Analgesic, name: "Ketamine".into(), dose: Some("50".into()), unit: Some("mg".into()), route: Some("IN".into()) }]),
            card(3, Identity::default(), vec![Body::Note { text: "Interpreter needed".into() }]),
            card(4, id("TEST-SMITH", "JOHN", "9999900001", ""), vec![Body::Closed]),
        ];
        for (q, want) in [("garcia", vec![1]), ("ana", vec![1]), ("1234", vec![0]), ("7788", vec![1]), ("c2", vec![1]), ("casualty three", vec![2]), ("ketamine", vec![1]), ("urgent", vec![1]), ("gunshot thigh", vec![0]), ("unidentified", vec![2]), ("interpreter", vec![2]), ("garsia", vec![1]), ("smith closed", vec![3]), ("zebra", vec![]), ("smith ketamine", vec![])] {
            assert_eq!(find(&c, q), want, "{q}");
        }
        assert_eq!(find(&c, "smith"), [3, 0], "newest first");
        assert_eq!(find(&c, "").len(), 4);
        assert_eq!(matches(&c, &id("TEST-SMITH", "JOHN", "9999900001", "")).iter().map(|m| m.0).collect::<Vec<_>>(), [3, 0], "both records of one person");
    }
}
