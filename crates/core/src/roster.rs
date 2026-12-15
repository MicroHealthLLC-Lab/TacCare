//! Roster import: any reasonable table in, clean people out. Fixed rules only, on the
//! device. Anything doubtful is left blank and flagged, never guessed.
use crate::content::{BLOOD_TYPES, SERVICES};
use crate::model::Identity;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};

pub type Grid = Vec<Vec<String>>;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Field {
    Name,
    Last,
    First,
    Mi,
    Rank,
    Service,
    Unit,
    Sex,
    DodId,
    Ssn,
    Blood,
    Allergies,
    Weight,
    LowTiter,
    TiterDate,
    Index,
}

impl Field {
    pub const PICKABLE: [Field; 15] = [Field::Name, Field::Last, Field::First, Field::Mi, Field::Rank, Field::Service, Field::Unit, Field::Sex, Field::DodId, Field::Ssn, Field::Blood, Field::Allergies, Field::Weight, Field::LowTiter, Field::TiterDate];
    pub fn label(self) -> &'static str {
        match self {
            Field::Name => "Full name",
            Field::Last => "Last name",
            Field::First => "First name",
            Field::Mi => "MI",
            Field::Rank => "Rank",
            Field::Service => "Service",
            Field::Unit => "Unit",
            Field::Sex => "Sex",
            Field::DodId => "DoD ID",
            Field::Ssn => "Last 4",
            Field::Blood => "Blood type",
            Field::Allergies => "Allergies",
            Field::Weight => "Weight",
            Field::LowTiter => "Low titer O",
            Field::TiterDate => "Titer date",
            Field::Index => "Row number",
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Person {
    pub id: String,
    pub identity: Identity,
    pub low_titer_o: Option<bool>,
    pub titer_date: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Flag {
    pub field: Field,
    pub found: String,
    pub message: String,
    /// Offered to the user as a one-tap fix. Never applied on its own.
    pub suggestion: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Row {
    pub line: usize,
    pub person: Person,
    pub flags: Vec<Flag>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Parsed {
    pub rows: Vec<Row>,
    /// Column index to field.
    pub mapping: BTreeMap<usize, Field>,
    pub ignored: Vec<String>,
    pub skipped: usize,
    pub header: Vec<String>,
    /// Identifies this layout so its mapping can be remembered.
    pub fingerprint: String,
    /// Columns the rules could not settle.
    pub unsure: Vec<(usize, String)>,
    pub full_ssn_cut: usize,
}

impl Parsed {
    pub fn ready(&self) -> usize {
        self.rows.iter().filter(|r| r.flags.is_empty()).count()
    }
}

fn norm(s: &str) -> String {
    s.chars().filter(|c| c.is_alphanumeric()).flat_map(|c| c.to_lowercase()).collect()
}

fn header_field(h: &str) -> Option<Field> {
    let n = norm(h);
    Some(match n.as_str() {
        "name" | "fullname" | "soldier" | "member" | "membername" | "servicemember" | "namelastfirst" | "namelastfirstmi" | "lastfirst" | "lastfirstmi" | "lastnamefirstname" | "lastnamefirstnamemi" | "namelastfirstmiddle" | "personnel" | "nameofindividual" | "nom" => Field::Name,
        "last" | "lname" | "lastname" | "surname" | "familyname" | "namelast" => Field::Last,
        "first" | "fname" | "firstname" | "givenname" | "namefirst" | "forename" => Field::First,
        "mi" | "middle" | "middlename" | "middleinitial" | "minit" | "mname" => Field::Mi,
        "rank" | "grade" | "paygrade" | "rankgrade" | "graderank" | "rnk" | "rate" | "raterank" | "rankrate" | "pg" => Field::Rank,
        "service" | "branch" | "svc" | "component" | "branchofservice" | "bos" | "servicebranch" => Field::Service,
        "unit" | "company" | "platoon" | "plt" | "squad" | "section" | "team" | "co" | "element" | "organization" | "org" | "assignedunit" | "unitname" | "battalion" | "bn" | "detachment" => Field::Unit,
        "sex" | "gender" | "mf" | "sexmf" => Field::Sex,
        "dodid" | "dodidnumber" | "dodidno" | "dodidnum" | "dodnumber" | "dodno" | "edipi" | "edi" | "edipin" | "cacid" | "cacnumber" | "idnumber" | "dodin" | "dodid10" | "dodid10digits" => Field::DodId,
        "ssn" | "ssn4" | "l4" | "last4" | "lastfour" | "last4ssn" | "ssnlast4" | "last4ofssn" | "lastfourssn" | "social" | "socialsecuritynumber" | "ssan" | "ssnl4" | "last4ssan" => Field::Ssn,
        "bloodtype" | "blood" | "bt" | "abo" | "aborh" | "bloodgroup" | "bloodtyperh" | "btype" | "bldtype" | "bld" => Field::Blood,
        "allergies" | "allergy" | "drugallergies" | "drugallergy" | "knownallergies" | "medallergies" | "allergiesnkda" | "medicationallergies" | "allg" => Field::Allergies,
        "weight" | "weightlb" | "weightlbs" | "wt" | "wtlbs" | "wtlb" => Field::Weight,
        "lowtitero" | "lowtiter" | "ltowb" | "lto" | "titer" | "ltodonor" | "lowtiterodonor" | "wbbdonor" | "low titer" => Field::LowTiter,
        "titerdate" | "dateoftiter" | "titerdt" | "lasttiter" | "titertested" => Field::TiterDate,
        "no" | "num" | "number" | "row" | "item" | "line" | "seq" | "serial" | "ser" => Field::Index,
        _ => return None,
    })
}

const RANKS: &[&str] = &[
    "PVT", "PV1", "PV2", "PFC", "SPC", "CPL", "SGT", "SSG", "SFC", "MSG", "1SG", "SGM", "CSM", "SMA", "WO1", "CW2", "CW3", "CW4", "CW5", "2LT", "1LT", "CPT", "MAJ", "LTC", "COL", "BG", "MG", "LTG", "GEN", "CDT", "AB", "AMN", "A1C", "SRA", "SSGT", "TSGT", "MSGT",
    "SMSGT", "CMSGT", "2NDLT", "1STLT", "CAPT", "LTCOL", "BGEN", "SR", "SA", "SN", "PO3", "PO2", "PO1", "CPO", "SCPO", "MCPO", "HR", "HA", "HN", "HM3", "HM2", "HM1", "HMC", "HMCS", "HMCM", "ENS", "LTJG", "LT", "LCDR", "CDR", "RADM", "LCPL", "GYSGT", "MSGT", "MGYSGT", "SGTMAJ",
    "SO1", "SO2", "SOC", "CIV", "CTR", "SPC1", "SPC2", "SPC3", "SPC4", "BM1", "BM2", "BM3", "MA1", "MA2", "MA3",
];

fn rank_of(tok: &str) -> Option<String> {
    let t: String = tok.trim_matches(|c: char| c == '.' || c == ',').to_uppercase();
    let key = t.replace(['.', ' '], "");
    if RANKS.contains(&key.as_str()) {
        return Some(key);
    }
    // Pay grades are kept as written: E-6 is not one rank across the services.
    let g = key.replace('-', "");
    let b = g.as_bytes();
    if (2..=4).contains(&g.len()) && matches!(b[0], b'E' | b'O' | b'W') && b[1].is_ascii_digit() && g[1..].trim_end_matches('E').parse::<u8>().is_ok_and(|n| (1..=10).contains(&n)) {
        return Some(format!("{}-{}", &g[..1], &g[1..]));
    }
    None
}

fn service_of(v: &str) -> Option<&'static str> {
    Some(match norm(v).as_str() {
        "usa" | "army" | "usarmy" | "ar" | "arng" | "usar" | "armynationalguard" => "USA",
        "usaf" | "airforce" | "usairforce" | "af" | "ang" | "afr" => "USAF",
        "uscg" | "coastguard" | "cg" => "USCG",
        "usn" | "navy" | "usnavy" | "usnr" => "USN",
        "usmc" | "marines" | "marine" | "marinecorps" | "mc" | "usmcr" => "USMC",
        "ussf" | "spaceforce" | "sf" => "USSF",
        "usciv" | "civ" | "civilian" | "ctr" | "contractor" => "US CIV",
        "nonus" | "foreign" | "partner" | "coalition" => "NON US",
        _ => return None,
    })
}

fn sex_of(v: &str) -> Option<&'static str> {
    Some(match norm(v).as_str() {
        "m" | "male" => "M",
        "f" | "female" => "F",
        _ => return None,
    })
}

enum Blood {
    Ok(&'static str),
    Suggest(&'static str),
    Bad,
}

/// Blood type in any common spelling.
fn blood_of(v: &str) -> Blood {
    let u: String = v.to_uppercase().chars().filter(|c| !c.is_whitespace() && !matches!(c, '(' | ')' | '.' | ',')).collect();
    let (abo, rest) = if let Some(r) = u.strip_prefix("AB") {
        ("AB", r)
    } else if let Some(r) = u.strip_prefix('A') {
        ("A", r)
    } else if let Some(r) = u.strip_prefix('B') {
        ("B", r)
    } else if let Some(r) = u.strip_prefix('O') {
        ("O", r)
    } else if let Some(r) = u.strip_prefix('0') {
        ("0", r)
    } else {
        return Blood::Bad;
    };
    let rest = rest.trim_start_matches("RH");
    let sign = match rest {
        "+" | "POS" | "POSITIVE" | "P" => '+',
        "-" | "\u{2013}" | "\u{2212}" | "NEG" | "NEGATIVE" | "N" => '-',
        _ => return Blood::Bad,
    };
    let zero = abo == "0";
    let want = format!("{}{sign}", if zero { "O" } else { abo });
    let t = BLOOD_TYPES.iter().find(|b| **b == want).copied().unwrap_or("");
    if zero {
        Blood::Suggest(t)
    } else {
        Blood::Ok(t)
    }
}

const ALLERGENS: &[&str] = &["nkda", "nka", "penicillin", "pcn", "sulfa", "latex", "bee", "peanut", "shellfish", "codeine", "morphine", "aspirin", "ibuprofen", "nsaid", "iodine", "amoxicillin", "cephalosporin", "noneknown", "ketamine", "egg", "nuts"];

fn looks_allergy(v: &str) -> bool {
    let n = norm(v);
    ALLERGENS.iter().any(|a| n.contains(a))
}

fn allergies_of(v: &str) -> Result<Option<String>, Flag> {
    let t = v.trim();
    match norm(t).as_str() {
        "" => {
            if t.is_empty() || t.chars().all(|c| c == '-') {
                return Ok(None);
            }
            return Err(Flag { field: Field::Allergies, found: t.into(), message: "Allergy entry is unclear. Left as not recorded.".into(), suggestion: None });
        }
        "nkda" | "nka" | "noneknown" | "noknownallergies" | "noknowndrugallergies" | "noknown" => return Ok(Some("NKDA".into())),
        "none" | "no" | "n" | "na" | "nil" | "negative" | "0" => return Err(Flag { field: Field::Allergies, found: t.into(), message: format!("\"{t}\" may mean no known allergies. Confirm."), suggestion: Some("NKDA".into()) }),
        "unknown" | "unk" | "tbd" => return Ok(None),
        _ => {}
    }
    let list: Vec<String> = t
        .split([',', ';', '/', '|'])
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| if s.eq_ignore_ascii_case("pcn") { "Penicillin".to_string() } else { title(s) })
        .collect();
    Ok(Some(list.join("; ")))
}

fn title(s: &str) -> String {
    let mut up = true;
    s.chars()
        .map(|c| {
            let r = if up { c.to_uppercase().next().unwrap_or(c) } else { c.to_lowercase().next().unwrap_or(c) };
            up = !c.is_alphanumeric() && c != '\'';
            r
        })
        .collect()
}

#[derive(Default)]
struct NameParts {
    rank: Option<String>,
    last: Option<String>,
    first: Option<String>,
    mi: Option<String>,
    sure: bool,
}

const SUFFIX: &[&str] = &["JR", "SR", "II", "III", "IV"];

fn split_name(v: &str) -> NameParts {
    let mut toks: Vec<String> = v.replace(',', " , ").split_whitespace().map(str::to_string).collect();
    let mut p = NameParts::default();
    let words = toks.iter().filter(|t| *t != ",").count();
    if words > 1 {
        if let Some(r) = toks.first().and_then(|t| rank_of(t)) {
            p.rank = Some(r);
            toks.remove(0);
            if toks.first().is_some_and(|t| t == ",") {
                toks.remove(0);
            }
        }
    }
    let up = |s: &str| s.trim_matches('.').to_uppercase();
    let is_mi = |s: &str| s.trim_matches('.').chars().count() == 1;
    let take_first = |rest: &[String], p: &mut NameParts| {
        let mut r: Vec<&String> = rest.iter().filter(|t| *t != "," && !SUFFIX.contains(&up(t).as_str())).collect();
        if r.len() > 1 && is_mi(r[r.len() - 1]) {
            p.mi = Some(up(r.pop().unwrap()));
        }
        if !r.is_empty() {
            p.first = Some(r.iter().map(|s| up(s)).collect::<Vec<_>>().join(" "));
        }
    };
    if let Some(i) = toks.iter().position(|t| t == ",") {
        let suffix_only = toks[i + 1..].iter().all(|t| SUFFIX.contains(&up(t).as_str()));
        if i > 0 && !suffix_only {
            p.last = Some(toks[..i].iter().map(|s| up(s)).collect::<Vec<_>>().join(" "));
            take_first(&toks[i + 1..], &mut p);
            p.sure = p.first.is_some();
            return p;
        }
    }
    let mut w: Vec<String> = toks.into_iter().filter(|t| t != ",").collect();
    let suffix = w.last().map(|t| up(t)).filter(|s| SUFFIX.contains(&s.as_str()));
    if suffix.is_some() {
        w.pop();
    }
    match w.len() {
        0 => {}
        1 => p.last = Some(up(&w[0])),
        // "SMITH JOHN A" and "John A. Smith" are both clear; "John Smith" is not.
        3 if is_mi(&w[2]) => {
            p.last = Some(up(&w[0]));
            p.first = Some(up(&w[1]));
            p.mi = Some(up(&w[2]));
            p.sure = true;
        }
        3 if is_mi(&w[1]) => {
            p.first = Some(up(&w[0]));
            p.mi = Some(up(&w[1]));
            p.last = Some(up(&w[2]));
            p.sure = true;
        }
        n => {
            p.last = Some(up(&w[n - 1]));
            p.first = Some(w[..n - 1].iter().map(|s| up(s)).collect::<Vec<_>>().join(" "));
        }
    }
    if let (Some(s), Some(l)) = (suffix, p.last.as_mut()) {
        l.push(' ');
        l.push_str(&s);
    }
    p
}

fn digits(v: &str) -> String {
    v.chars().filter(char::is_ascii_digit).collect()
}

fn is_sci(v: &str) -> bool {
    let u = v.to_uppercase();
    u.contains("E+") && u.chars().next().is_some_and(|c| c.is_ascii_digit())
}

/// Share of a column's values that fit a field, 0 to 1.
fn fit(field: Field, vals: &[&str]) -> f32 {
    if vals.is_empty() {
        return 0.0;
    }
    let ok = |v: &str| -> bool {
        let t = v.trim();
        match field {
            Field::DodId => (digits(t).len() == 10 && t.chars().all(|c| c.is_ascii_digit() || c == '-' || c == ' ')) || is_sci(t),
            Field::Ssn => {
                let d = digits(t);
                t.chars().all(|c| c.is_ascii_digit() || c == '-' || c == 'x' || c == 'X' || c == '*') && (d.len() == 4 || d.len() == 9)
            }
            Field::Blood => !matches!(blood_of(t), Blood::Bad),
            Field::Sex => sex_of(t).is_some(),
            Field::Service => service_of(t).is_some(),
            Field::Rank => rank_of(t).is_some(),
            Field::Allergies => looks_allergy(t),
            Field::Name => t.split_whitespace().count() > 1 && t.chars().all(|c| c.is_alphanumeric() || " ,.'-".contains(c)) && (t.contains(',') || t.split_whitespace().next().is_some_and(|w| rank_of(w).is_some())) && digits(t).len() < 3 && !matches!(service_of(t), Some(_)),
            Field::TiterDate => t.len() >= 8 && digits(t).len() >= 6 && (t.contains('-') || t.contains('/')),
            Field::Last => t.len() > 1 && t.chars().all(|c| c.is_alphabetic() || " .'-".contains(c)) && rank_of(t).is_none(),
            Field::Mi => t.trim_matches('.').chars().count() == 1 && t.chars().next().is_some_and(char::is_alphabetic),
            _ => false,
        }
    };
    vals.iter().filter(|v| ok(v)).count() as f32 / vals.len() as f32
}

fn is_counter(vals: &[&str]) -> bool {
    let n: Vec<i64> = vals.iter().filter_map(|v| v.trim().trim_end_matches('.').parse().ok()).collect();
    n.len() == vals.len() && n.len() > 1 && n.windows(2).all(|w| w[1] == w[0] + 1)
}

fn cell(row: &[String], i: usize) -> &str {
    row.get(i).map(|s| s.trim()).unwrap_or("")
}

/// Parse a grid. `remembered` maps layout fingerprints to a mapping the user fixed before.
pub fn parse(grid: &Grid, remembered: &HashMap<String, BTreeMap<usize, Field>>) -> Parsed {
    let mut out = Parsed::default();
    let width = grid.iter().map(Vec::len).max().unwrap_or(0);
    if width == 0 {
        return out;
    }
    // 1. Header: the row among the first 25 with the most recognized names.
    let header_at = grid
        .iter()
        .take(25)
        .enumerate()
        .map(|(i, r)| (i, r.iter().filter(|c| header_field(c).is_some()).count()))
        .max_by_key(|(i, n)| (*n, usize::MAX - *i))
        .filter(|(i, n)| *n >= 2 || (*n == 1 && grid[*i].iter().filter(|c| !c.trim().is_empty()).count() == 1 && header_field(grid[*i].iter().find(|c| !c.trim().is_empty()).unwrap()) == Some(Field::Name)))
        .map(|(i, _)| i);
    let start = header_at.map_or(0, |i| i + 1);
    let filled = |r: &Vec<String>| r.iter().filter(|c| !c.trim().is_empty()).count();
    let body: Vec<(usize, &Vec<String>)> = grid
        .iter()
        .enumerate()
        .skip(start)
        .filter(|(_, r)| {
            let n = filled(r);
            let first = r.iter().find(|c| !c.trim().is_empty()).map(|s| norm(s)).unwrap_or_default();
            let junk = n == 0 || (n == 1 && width > 2) || (n <= 2 && (first.starts_with("total") || first.starts_with("asof") || first.starts_with("page")));
            !junk
        })
        .collect();
    out.skipped = grid.len() - start - body.len();
    out.header = header_at.map(|i| grid[i].clone()).unwrap_or_default();
    out.fingerprint = if out.header.is_empty() { format!("w{width}:noheader") } else { out.header.iter().map(|h| norm(h)).collect::<Vec<_>>().join("|") };

    // 2. Map columns: remembered, then by name, then by content.
    if let Some(m) = remembered.get(&out.fingerprint) {
        out.mapping = m.clone();
    } else {
        let col = |i: usize| -> Vec<&str> { body.iter().map(|(_, r)| cell(r, i)).filter(|s| !s.is_empty()).collect() };
        let mut used: Vec<Field> = Vec::new();
        for i in 0..width {
            if let Some(f) = header_field(cell(&out.header, i)) {
                if !used.contains(&f) {
                    out.mapping.insert(i, f);
                    used.push(f);
                }
            }
        }
        let mut alpha: Vec<usize> = Vec::new();
        for i in 0..width {
            if out.mapping.contains_key(&i) {
                continue;
            }
            let vals = col(i);
            if vals.is_empty() {
                continue;
            }
            if is_counter(&vals) {
                out.mapping.insert(i, Field::Index);
                continue;
            }
            let best = [Field::DodId, Field::Ssn, Field::Blood, Field::Sex, Field::Rank, Field::Service, Field::TiterDate, Field::Name, Field::Allergies, Field::Mi]
                .into_iter()
                .filter(|f| !used.contains(f) && !(*f == Field::Name && used.contains(&Field::Last)))
                .map(|f| (f, fit(f, &vals)))
                .max_by(|a, b| a.1.total_cmp(&b.1).then(std::cmp::Ordering::Greater));
            let named = !cell(&out.header, i).is_empty();
            match best {
                // An unknown header needs stronger evidence than a missing one.
                Some((f, s)) if s >= if named { 0.9 } else { 0.6 } && (vals.len() > 1 || s >= 0.99) => {
                    out.mapping.insert(i, f);
                    used.push(f);
                }
                _ if fit(Field::Last, &vals) > 0.9 && !named => alpha.push(i),
                _ if named => out.ignored.push(cell(&out.header, i).to_string()),
                _ => out.unsure.push((i, vals.iter().take(2).copied().collect::<Vec<_>>().join(", "))),
            }
        }
        // Two plain word columns and no name yet: last then first is the usual order.
        if !used.contains(&Field::Name) && !used.contains(&Field::Last) && alpha.len() >= 2 {
            out.mapping.insert(alpha[0], Field::Last);
            out.mapping.insert(alpha[1], Field::First);
            alpha.drain(..2);
        }
        for i in alpha {
            let c = col(i);
            let mut d = c.clone();
            d.sort_unstable();
            d.dedup();
            if !used.contains(&Field::Unit) && d.len() * 2 <= c.len() {
                out.mapping.insert(i, Field::Unit);
                used.push(Field::Unit);
            } else {
                out.unsure.push((i, c.iter().take(2).copied().collect::<Vec<_>>().join(", ")));
            }
        }
    }

    // 3. Clean each row.
    for (line, r) in body {
        let mut row = Row { line: line + 1, person: Person::default(), flags: Vec::new() };
        let id = &mut row.person.identity;
        let mut flags: Vec<Flag> = Vec::new();
        let mut flag = |field: Field, found: &str, message: String, suggestion: Option<String>| flags.push(Flag { field, found: found.into(), message, suggestion });
        for (i, f) in &out.mapping {
            let v = cell(r, *i);
            if v.is_empty() {
                continue;
            }
            match f {
                Field::Name => {
                    let p = split_name(v);
                    if p.rank.is_some() {
                        id.rank = p.rank;
                    }
                    if p.sure {
                        (id.last, id.first, id.mi) = (p.last, p.first, p.mi);
                    } else {
                        let s = format!("{}, {}", p.last.clone().unwrap_or_default(), p.first.clone().unwrap_or_default());
                        id.last = Some(v.to_uppercase());
                        flag(Field::Name, v, "Which is the last name?".into(), p.first.is_some().then_some(s));
                    }
                }
                Field::Last => id.last = Some(v.to_uppercase()),
                Field::First => {
                    let mut w: Vec<&str> = v.split_whitespace().collect();
                    if w.len() > 1 && w[w.len() - 1].trim_matches('.').len() == 1 {
                        id.mi = w.pop().map(|s| s.trim_matches('.').to_uppercase());
                    }
                    id.first = Some(w.join(" ").to_uppercase());
                }
                Field::Mi => id.mi = v.chars().next().map(|c| c.to_uppercase().to_string()),
                Field::Rank => id.rank = Some(rank_of(v).unwrap_or_else(|| v.to_uppercase())),
                Field::Service => match service_of(v) {
                    Some(s) => id.service = Some(s.into()),
                    None if SERVICES.contains(&v.to_uppercase().as_str()) => id.service = Some(v.to_uppercase()),
                    None => flag(Field::Service, v, "Service not recognized. Left blank.".into(), None),
                },
                Field::Unit => id.unit = Some(crate::units::canon(v, [])).filter(|u| !u.is_empty()),
                Field::Sex => match sex_of(v) {
                    Some(s) => id.sex = Some(s.into()),
                    None => flag(Field::Sex, v, "Sex not recognized. Left blank.".into(), None),
                },
                Field::DodId => {
                    let d = digits(v);
                    if is_sci(v) {
                        flag(Field::DodId, v, "Excel damaged this ID number. Left blank.".into(), None);
                    } else if d.len() == 10 {
                        id.dod_id = Some(d);
                    } else {
                        flag(Field::DodId, v, format!("DoD ID has {} digits, not 10. Left blank.", d.len()), None);
                    }
                }
                Field::Ssn => {
                    let d = digits(v);
                    match d.len() {
                        4 => id.last4 = Some(d),
                        9 => {
                            id.last4 = Some(d[5..].to_string());
                            out.full_ssn_cut += 1;
                        }
                        1..=3 => flag(Field::Ssn, v, "Excel may have dropped a leading zero.".into(), Some(format!("{d:0>4}"))),
                        // Do not echo what could be a damaged full number.
                        _ => flag(Field::Ssn, "", "Last 4 is not four digits. Left blank.".into(), None),
                    }
                }
                Field::Blood => match blood_of(v) {
                    Blood::Ok(b) => id.blood = Some(b.into()),
                    Blood::Suggest(b) => flag(Field::Blood, v, format!("\"{v}\" has a zero. Is it {b}?"), Some(b.into())),
                    Blood::Bad => flag(Field::Blood, v, format!("\"{v}\" is not a complete blood type. Left blank."), None),
                },
                Field::Allergies => match allergies_of(v) {
                    Ok(a) => id.allergies = a,
                    Err(f) => flag(f.field, &f.found, f.message, f.suggestion),
                },
                Field::Weight => match digits(v.split('.').next().unwrap_or("")).parse::<u16>() {
                    Ok(w) if (70..=500).contains(&w) => id.weight_lb = Some(w),
                    _ => flag(Field::Weight, v, "Weight looks wrong. Left blank.".into(), None),
                },
                Field::LowTiter => {
                    row.person.low_titer_o = match norm(v).as_str() {
                        "y" | "yes" | "x" | "true" | "1" | "low" => Some(true),
                        "n" | "no" | "false" | "0" => Some(false),
                        _ => None,
                    }
                }
                Field::TiterDate => row.person.titer_date = Some(v.to_string()),
                Field::Index => {}
            }
        }
        if id.last.is_none() && id.first.is_none() && id.dod_id.is_none() {
            out.skipped += 1;
            continue;
        }
        if id.last.is_none() {
            flags.push(Flag { field: Field::Last, found: String::new(), message: "No last name.".into(), suggestion: None });
        }
        row.flags = flags;
        row.person.id = id.dod_id.clone().unwrap_or_else(|| format!("row{}", row.line));
        out.rows.push(row);
    }

    // 4. The same DoD ID twice: show both, let a person choose.
    let mut seen: HashMap<String, Vec<usize>> = HashMap::new();
    for (i, r) in out.rows.iter().enumerate() {
        if let Some(d) = &r.person.identity.dod_id {
            seen.entry(d.clone()).or_default().push(i);
        }
    }
    for (_, at) in seen.into_iter().filter(|(_, v)| v.len() > 1) {
        for i in at {
            let found = out.rows[i].person.identity.dod_id.clone().unwrap_or_default();
            let line = out.rows[i].line;
            out.rows[i].person.id = format!("{found}-{line}");
            out.rows[i].flags.push(Flag { field: Field::DodId, found, message: "This DoD ID is on more than one row.".into(), suggestion: None });
        }
    }
    out
}

/// Apply an accepted suggestion or a typed correction.
pub fn fix(row: &mut Row, flag: usize, value: &str) {
    if flag >= row.flags.len() {
        return;
    }
    let f = row.flags.remove(flag);
    let id = &mut row.person.identity;
    let v = value.trim();
    let some = (!v.is_empty()).then(|| v.to_string());
    match f.field {
        Field::Blood => id.blood = some,
        Field::Allergies => id.allergies = some,
        Field::Ssn => id.last4 = some,
        Field::DodId => {
            if some.is_some() {
                id.dod_id = some;
            }
        }
        Field::Sex => id.sex = some,
        Field::Service => id.service = some,
        Field::Name => {
            if let Some((l, r)) = v.split_once(',') {
                id.last = Some(l.trim().to_uppercase());
                id.first = Some(r.trim().to_uppercase());
            }
        }
        Field::Last => id.last = some.map(|s| s.to_uppercase()),
        _ => {}
    }
}

/// What a new import would do to the people already loaded.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Diff {
    pub added: usize,
    pub changed: usize,
    pub same: usize,
    pub removed: Vec<String>,
}

pub fn diff(old: &[Person], new: &[Person]) -> Diff {
    let key = |p: &Person| p.identity.dod_id.clone().unwrap_or_else(|| format!("{}|{}|{}", p.identity.last.clone().unwrap_or_default(), p.identity.first.clone().unwrap_or_default(), p.identity.last4.clone().unwrap_or_default()));
    let before: HashMap<String, &Person> = old.iter().map(|p| (key(p), p)).collect();
    let after: HashMap<String, &Person> = new.iter().map(|p| (key(p), p)).collect();
    let mut d = Diff::default();
    for (k, p) in &after {
        match before.get(k) {
            None => d.added += 1,
            Some(o) if o.identity == p.identity => d.same += 1,
            Some(_) => d.changed += 1,
        }
    }
    d.removed = before.iter().filter(|(k, _)| !after.contains_key(*k)).filter_map(|(_, p)| p.identity.display()).collect();
    d.removed.sort();
    d
}

/// Type-ahead over the roster: last name, first name, DoD ID or last four, by prefix.
pub fn search<'a>(people: &'a [Person], query: &str, limit: usize) -> Vec<&'a Person> {
    let q: Vec<String> = query.split(|c: char| c.is_whitespace() || c == ',').filter(|s| !s.is_empty()).map(str::to_uppercase).collect();
    let mut hits: Vec<(u8, &Person)> = people
        .iter()
        .filter_map(|p| {
            let i = &p.identity;
            let last = i.last.as_deref().unwrap_or("").to_uppercase();
            let first = i.first.as_deref().unwrap_or("").to_uppercase();
            let mut score = 0;
            for t in &q {
                let part = |s: &str| s.split([' ', '-']).any(|w| w.starts_with(t.as_str()));
                score += if last.starts_with(t.as_str()) {
                    0
                } else if part(&last) {
                    1
                } else if first.starts_with(t.as_str()) {
                    2
                } else if i.dod_id.as_deref().is_some_and(|d| d.starts_with(t.as_str())) || i.last4.as_deref().is_some_and(|d| d.starts_with(t.as_str())) {
                    1
                } else {
                    return None;
                };
            }
            Some((score, p))
        })
        .collect();
    hits.sort_by(|a, b| (a.0, &a.1.identity.last, &a.1.identity.first).cmp(&(b.0, &b.1.identity.last, &b.1.identity.first)));
    hits.into_iter().take(limit).map(|(_, p)| p).collect()
}

/// Delimited or pasted text to a grid. Handles comma, tab, semicolon, pipe, or columns
/// lined up with spaces.
pub fn grid_from_text(text: &str) -> Grid {
    let text = text.trim_start_matches('\u{feff}');
    let lines: Vec<&str> = text.lines().collect();
    let sample: Vec<&&str> = lines.iter().filter(|l| !l.trim().is_empty()).take(30).collect();
    let score = |d: char| sample.iter().filter(|l| l.matches(d).count() >= 2).count();
    let best = ['\t', ';', '|', ','].into_iter().map(|d| (d, score(d))).max_by_key(|(d, n)| (*n, *d == '\t' || *d == ';' || *d == '|'));
    if let Some((d, n)) = best {
        if n * 2 > sample.len() || (n > 0 && d != ',') {
            let mut rd = csv::ReaderBuilder::new().has_headers(false).flexible(true).delimiter(d as u8).from_reader(text.as_bytes());
            // `csv` drops blank lines, which is fine: they carry nothing.
            return rd.records().filter_map(Result::ok).map(|r| r.iter().map(|s| s.trim().to_string()).collect()).collect();
        }
    }
    lines
        .iter()
        .map(|l| {
            let mut out = vec![String::new()];
            let mut gap = 0;
            for c in l.trim().chars() {
                if c == ' ' {
                    gap += 1;
                    continue;
                }
                if gap >= 2 {
                    out.push(String::new());
                } else if gap == 1 {
                    out.last_mut().unwrap().push(' ');
                }
                gap = 0;
                out.last_mut().unwrap().push(c);
            }
            out
        })
        .collect()
}

/// Bytes to text: UTF-8 (with or without BOM), UTF-16, otherwise Windows-1252.
pub fn decode(bytes: &[u8]) -> String {
    match bytes {
        [0xFF, 0xFE, rest @ ..] => String::from_utf16_lossy(&rest.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>()),
        [0xFE, 0xFF, rest @ ..] => String::from_utf16_lossy(&rest.chunks_exact(2).map(|c| u16::from_be_bytes([c[0], c[1]])).collect::<Vec<_>>()),
        _ => match std::str::from_utf8(bytes) {
            Ok(s) => s.trim_start_matches('\u{feff}').to_string(),
            Err(_) => bytes.iter().map(|&b| match b { 0x91 | 0x92 => '\'', 0x93 | 0x94 => '"', 0x96 | 0x97 => '-', _ => b as char }).collect(),
        },
    }
}

/// Every table found in a file, with a name for each.
pub fn grids_from_file(name: &str, bytes: &[u8]) -> Result<Vec<(String, Grid)>, String> {
    let lower = name.to_lowercase();
    let zipped = bytes.starts_with(b"PK");
    #[cfg(feature = "files")]
    {
        if lower.ends_with(".docx") && zipped {
            return docx(bytes);
        }
        if zipped || bytes.starts_with(&[0xD0, 0xCF, 0x11, 0xE0]) {
            return excel(bytes);
        }
    }
    if bytes.starts_with(b"%PDF") {
        return Err("pdf".into());
    }
    let _ = (zipped, lower);
    Ok(vec![(name.to_string(), grid_from_text(&decode(bytes)))])
}

#[cfg(feature = "files")]
fn excel(bytes: &[u8]) -> Result<Vec<(String, Grid)>, String> {
    use calamine::{Data, Reader};
    let mut wb = calamine::open_workbook_auto_from_rs(std::io::Cursor::new(bytes.to_vec())).map_err(|_| "This Excel file could not be opened. It may be password protected.".to_string())?;
    let names = wb.sheet_names().to_vec();
    let mut out = Vec::new();
    for n in names {
        let Ok(range) = wb.worksheet_range(&n) else { continue };
        let grid: Grid = range
            .rows()
            .map(|r| {
                r.iter()
                    .map(|c| match c {
                        Data::Empty | Data::Error(_) => String::new(),
                        Data::String(s) => s.trim().to_string(),
                        Data::Float(f) if f.fract() == 0.0 && f.abs() < 1e15 => format!("{}", *f as i64),
                        Data::DateTime(d) => d.as_datetime().map(|d| d.format("%Y-%m-%d").to_string()).unwrap_or_default(),
                        other => other.to_string(),
                    })
                    .collect()
            })
            .collect();
        if !grid.is_empty() {
            out.push((n, grid));
        }
    }
    Ok(out)
}

#[cfg(feature = "files")]
fn docx(bytes: &[u8]) -> Result<Vec<(String, Grid)>, String> {
    use quick_xml::events::Event as X;
    use std::io::Read;
    let bad = |_| "This Word file could not be read.".to_string();
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(bytes)).map_err(|_| bad(()))?;
    let mut xml = String::new();
    z.by_name("word/document.xml").map_err(|_| bad(()))?.take(50_000_000).read_to_string(&mut xml).map_err(|_| bad(()))?;
    let mut rd = quick_xml::Reader::from_str(&xml);
    let (mut tables, mut table, mut row, mut text, mut loose) = (Vec::new(), Grid::new(), Vec::<String>::new(), String::new(), String::new());
    let (mut depth, mut in_text) = (0, false);
    loop {
        match rd.read_event() {
            Ok(X::Start(e)) => match e.local_name().as_ref() {
                b"tbl" => depth += 1,
                b"tr" if depth == 1 => row.clear(),
                b"tc" if depth == 1 => text.clear(),
                b"t" => in_text = true,
                _ => {}
            },
            Ok(X::End(e)) => match e.local_name().as_ref() {
                b"tbl" => {
                    depth -= 1;
                    if depth == 0 {
                        tables.push((format!("Table {}", tables.len() + 1), std::mem::take(&mut table)));
                    }
                }
                b"tr" if depth == 1 => table.push(std::mem::take(&mut row)),
                b"tc" if depth == 1 => row.push(text.trim().to_string()),
                b"p" if depth == 0 => loose.push('\n'),
                b"p" => text.push(' '),
                b"t" => in_text = false,
                _ => {}
            },
            Ok(X::Empty(e)) if e.local_name().as_ref() == b"tab" => loose.push('\t'),
            Ok(X::Text(t)) if in_text => {
                let s = t.decode().map(|c| c.into_owned()).unwrap_or_default();
                if depth > 0 { text.push_str(&s) } else { loose.push_str(&s) }
            }
            Ok(X::Eof) => break,
            Err(_) => return Err(bad(())),
            _ => {}
        }
    }
    if tables.is_empty() {
        tables.push(("Document".into(), grid_from_text(&loose)));
    }
    Ok(tables)
}

/// Parse every table and keep the one that looks most like a roster.
pub fn parse_best(grids: &[(String, Grid)], remembered: &HashMap<String, BTreeMap<usize, Field>>) -> Option<(usize, Parsed)> {
    grids
        .iter()
        .enumerate()
        .map(|(i, (_, g))| (i, parse(g, remembered)))
        .filter(|(_, p)| !p.rows.is_empty())
        .max_by_key(|(i, p)| (p.rows.len() * p.mapping.values().filter(|f| **f != Field::Index).count(), usize::MAX - i))
}

/// Recognized text with positions, from a photo or PDF, to rows and columns.
pub fn grid_from_boxes(lines: &[crate::api::Line]) -> Grid {
    let mut l: Vec<&crate::api::Line> = lines.iter().filter(|l| !l.text.trim().is_empty()).collect();
    l.sort_by(|a, b| (a.y + a.h / 2.0).total_cmp(&(b.y + b.h / 2.0)));
    let mut rows: Vec<Vec<&crate::api::Line>> = Vec::new();
    for b in l {
        let mid = b.y + b.h / 2.0;
        match rows.last_mut() {
            Some(r) if (r.iter().map(|x| x.y + x.h / 2.0).sum::<f32>() / r.len() as f32 - mid).abs() < b.h * 0.6 => r.push(b),
            _ => rows.push(vec![b]),
        }
    }
    // A column is a stretch of the page that text touches; the gaps between are white on
    // nearly every row. Titles that span the page are left out of the measurement.
    let most = rows.iter().map(Vec::len).max().unwrap_or(0);
    let mut spans: Vec<(f32, f32)> = rows.iter().filter(|r| r.len() * 2 > most).flatten().map(|b| (b.x, b.x + b.w)).collect();
    spans.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut cols: Vec<(f32, f32)> = Vec::new();
    for s in spans {
        match cols.last_mut() {
            Some(c) if s.0 < c.1 => c.1 = c.1.max(s.1),
            _ => cols.push(s),
        }
    }
    rows.into_iter()
        .map(|mut r| {
            r.sort_by(|a, b| a.x.total_cmp(&b.x));
            let mut out = vec![String::new(); cols.len().max(1)];
            for b in r {
                let mid = b.x + b.w / 2.0;
                let i = cols.iter().enumerate().min_by(|a, c| ((a.1 .0 + a.1 .1) / 2.0 - mid).abs().total_cmp(&((c.1 .0 + c.1 .1) / 2.0 - mid).abs())).map_or(0, |(i, _)| i);
                if !out[i].is_empty() {
                    out[i].push(' ');
                }
                out[i].push_str(b.text.trim());
            }
            out
        })
        .collect()
}
