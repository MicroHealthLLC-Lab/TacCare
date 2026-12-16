//! The record as a PDF in the layout of DD Form 1380, JUL 2025, front and back. Anything
//! that does not fit the form's lines goes on continuation pages as a full timeline, so
//! nothing recorded is ever missing from the paper.
use crate::body::{Limb, Region, Side, View};
use crate::card::{confirmed_later, voided, Card};
use crate::figure::{band, center, BACK, FRONT, HALF};
use crate::model::*;
use crate::timers::{clock, form_date};
use crate::{content, handoff};
use std::fmt::Write;

/// Page drawing in the coordinates of the form scanned at 110 dots per inch, y down.
#[derive(Default)]
struct Page(String);
const K: f32 = 72.0 / 110.0;

#[derive(Clone, Copy, PartialEq)]
enum F {
    Reg,
    Bold,
    Ital,
    BoldItal,
}

/// Helvetica advance widths for space to tilde, in thousandths.
const W: [u16; 95] = [
    278, 278, 355, 556, 556, 889, 667, 191, 333, 333, 389, 584, 278, 333, 278, 278, 556, 556, 556, 556, 556, 556, 556, 556, 556, 556, 278, 278, 584, 584, 584, 556, 1015, 667, 667, 722, 722, 667, 611, 778, 722, 278, 500, 667, 556, 833, 722, 778, 667, 778,
    722, 667, 611, 722, 667, 944, 667, 667, 611, 278, 278, 278, 469, 556, 333, 556, 556, 500, 556, 556, 278, 556, 556, 222, 222, 500, 222, 833, 556, 556, 556, 556, 333, 500, 278, 556, 500, 722, 500, 500, 500, 334, 260, 334, 584,
];

/// Width in form units. Bold runs about 7% wider.
fn width(s: &str, f: F, size: f32) -> f32 {
    let n: u32 = s.chars().map(|c| W.get((c as usize).wrapping_sub(32)).copied().unwrap_or(600) as u32).sum();
    n as f32 / 1000.0 * size * if matches!(f, F::Bold | F::BoldItal) { 1.07 } else { 1.0 }
}

impl Page {
    fn text(&mut self, x: f32, y: f32, size: f32, f: F, s: &str) {
        let mut t = String::new();
        for c in s.chars() {
            match c {
                '(' | ')' | '\\' => {
                    t.push('\\');
                    t.push(c)
                }
                ' '..='~' => t.push(c),
                '\u{a0}'..='\u{ff}' => {
                    let _ = write!(t, "\\{:03o}", c as u32);
                }
                '\u{2018}' | '\u{2019}' => t.push('\''),
                '\u{2013}' | '\u{2014}' => t.push('-'),
                _ => t.push('?'),
            }
        }
        let n = match f { F::Reg => 1, F::Bold => 2, F::Ital => 3, F::BoldItal => 4 };
        let _ = writeln!(self.0, "BT /F{n} {:.2} Tf {:.2} {:.2} Td ({t}) Tj ET", size * K, x * K, 792.0 - y * K);
    }
    fn mid(&mut self, x: f32, y: f32, size: f32, f: F, s: &str) {
        self.text(x - width(s, f, size) / 2.0, y, size, f, s);
    }
    fn right(&mut self, x: f32, y: f32, size: f32, f: F, s: &str) {
        self.text(x - width(s, f, size), y, size, f, s);
    }
    /// Handwriting on the form: shrinks to fit between x and x2. Returns false if it was cut.
    fn fill(&mut self, x: f32, x2: f32, y: f32, s: &str) -> bool {
        let mut size = 15.0f32;
        while size > 8.0 && width(s, F::Bold, size) > x2 - x {
            size -= 0.5;
        }
        let mut s = s.to_string();
        let full = width(&s, F::Bold, size) <= x2 - x;
        while !s.is_empty() && width(&s, F::Bold, size) > x2 - x {
            s.pop();
        }
        self.0.push_str("0.05 0.12 0.45 rg\n");
        self.text(x, y, size, F::Bold, &s);
        self.0.push_str("0 g\n");
        full
    }
    fn fill_mid(&mut self, x: f32, x2: f32, y: f32, s: &str) -> bool {
        let w = width(s, F::Bold, 15.0).min(x2 - x - 4.0);
        self.fill((x + x2 - w) / 2.0, x2 - 2.0, y, s)
    }
    fn line(&mut self, x: f32, y: f32, x2: f32, y2: f32, w: f32) {
        let _ = writeln!(self.0, "{w} w {:.2} {:.2} m {:.2} {:.2} l S", x * K, 792.0 - y * K, x2 * K, 792.0 - y2 * K);
    }
    fn dash(&mut self, y: f32) {
        self.0.push_str("[3 2] 0 d\n");
        self.line(47.0, y, 608.0, y, 0.7);
        self.0.push_str("[] 0 d\n");
    }
    fn rect(&mut self, x: f32, y: f32, x2: f32, y2: f32, shade: bool, w: f32) {
        let op = if shade { "0.88 g" } else { "1 g" };
        let _ = writeln!(self.0, "{op} {w} w {:.2} {:.2} {:.2} {:.2} re B 0 g", x * K, 792.0 - y2 * K, (x2 - x) * K, (y2 - y) * K);
    }
    fn check(&mut self, x: f32, y: f32, label: &str, on: bool) {
        self.rect(x, y - 13.0, x + 15.0, y + 2.0, false, 0.7);
        if on {
            self.0.push_str("0.05 0.12 0.45 RG\n");
            self.line(x + 2.0, y - 11.0, x + 13.0, y, 1.6);
            self.line(x + 2.0, y, x + 13.0, y - 11.0, 1.6);
            self.0.push_str("0 G\n");
        }
        self.text(x + 18.0, y, 15.5, F::Bold, label);
    }
    /// An SVG path of absolute M, L, C and Z commands, placed at (ox, oy) and scaled.
    fn path(&mut self, d: &str, flip: bool, ox: f32, oy: f32, k: f32, end: &str) {
        let pt = |x: f32, y: f32| ((ox + if flip { 200.0 - x } else { x } * k) * K, 792.0 - (oy + y * k) * K);
        let mut nums: Vec<f32> = Vec::new();
        let mut op = 'M';
        let flush = |op: char, nums: &mut Vec<f32>, out: &mut String| {
            let step = if op == 'C' { 6 } else { 2 };
            for c in nums.chunks_exact(step) {
                for p in c.chunks_exact(2) {
                    let (x, y) = pt(p[0], p[1]);
                    let _ = write!(out, "{x:.2} {y:.2} ");
                }
                out.push_str(match op { 'C' => "c\n", 'L' => "l\n", _ => "m\n" });
            }
            nums.clear();
        };
        for tok in d.split_whitespace() {
            let (c, rest) = (tok.chars().next().unwrap_or(' '), &tok[1..]);
            if c.is_ascii_alphabetic() {
                flush(op, &mut nums, &mut self.0);
                op = c;
                if c == 'Z' {
                    self.0.push_str("h\n");
                }
                nums.extend(rest.parse::<f32>().ok());
            } else {
                nums.extend(tok.parse::<f32>().ok());
            }
        }
        flush(op, &mut nums, &mut self.0);
        self.0.push_str(end);
        self.0.push('\n');
    }
}

fn marking(p: &mut Page) {
    p.mid(323.0, 60.0, 15.0, F::Bold, "CUI (when filled in)");
    p.mid(323.0, 941.0, 15.0, F::Bold, "CUI (when filled in)");
}

fn top(p: &mut Page, c: &Card, y: f32) {
    p.text(135.0, y, 16.5, F::Bold, "BATTLE ROSTER #:");
    p.line(299.0, y + 7.0, 520.0, y + 7.0, 0.8);
    p.fill(304.0, 518.0, y + 3.0, &c.identity.battle_roster().unwrap_or_default());
    let y = y + 27.0;
    p.text(166.0, y, 16.0, F::Bold, "EVAC:");
    p.check(227.0, y, "Urgent", c.evac == Some(Evac::Urgent));
    p.check(315.0, y, "Priority", c.evac == Some(Evac::Priority));
    p.check(408.0, y, "Routine", c.evac == Some(Evac::Routine));
}

fn figure(p: &mut Page, c: &Card, view: View, ox: f32, oy: f32, k: f32) {
    let burnt = |r: Region| c.burns.iter().any(|(_, x, v)| *x == r && *v == view);
    let mut part = |r: Region, d: &str, flip: bool| {
        p.0.push_str(if burnt(r) { "0.72 g 0.35 G 0.6 w\n" } else { "0.96 g 0.35 G 0.6 w\n" });
        p.path(d, flip, ox, oy, k, "B");
    };
    for (r, l, d) in HALF {
        let (a, b) = if view == View::Front { (*r, *l) } else { (*l, *r) };
        part(a, d, false);
        part(b, d, true);
    }
    for (r, d) in if view == View::Front { FRONT } else { BACK } {
        part(*r, d, false);
    }
    for (l, _) in c.tqs.iter().filter(|(_, t)| t.on()) {
        p.0.push_str("0.7 0.07 0.11 RG 4 w\n");
        p.path(band(*l, view), false, ox, oy, k, "S");
    }
    p.0.push_str("0 G 0 g\n");
    let mut seen: Vec<Region> = Vec::new();
    for w in c.wounds.iter().filter(|w| w.view == view) {
        let n = seen.iter().filter(|r| **r == w.region).count() as f32;
        seen.push(w.region);
        let (x, y) = center(w.region, view);
        let (x, y) = (ox + (x + (n % 2.0) * 9.0) * k, oy + (y + n * 8.0) * k);
        p.0.push_str("0.05 0.12 0.45 RG\n");
        p.line(x - 6.0, y - 6.0, x + 6.0, y + 6.0, 2.0);
        p.line(x - 6.0, y + 6.0, x + 6.0, y - 6.0, 2.0);
        p.0.push_str("0 G\n");
        if !w.confirmed {
            p.text(x + 7.0, y + 4.0, 12.0, F::Bold, "?");
        }
    }
}

/// Break text into lines no wider than `w`.
fn wrap(s: &str, f: F, size: f32, w: f32) -> Vec<String> {
    let mut out = vec![String::new()];
    for word in s.split_whitespace() {
        let last = out.last_mut().expect("never empty");
        let next = if last.is_empty() { word.to_string() } else { format!("{last} {word}") };
        if width(&next, f, size) <= w || last.is_empty() {
            *last = next;
        } else {
            out.push(word.to_string());
        }
    }
    out
}

/// `last4` is the first responder's, when they chose to enter it.
pub fn dd1380(c: &Card, events: &[Event], offset_min: Option<i32>, last4: Option<&str>) -> Vec<u8> {
    let time = |ms: Ms| clock(ms, offset_min);
    let q = |conf: bool| if conf { "" } else { " ?" };
    let i = &c.identity;
    let s = |v: &Option<String>| v.clone().unwrap_or_default();
    let mut whole = true; // everything fitted on the form
    let mut doubt = c.unconfirmed > 0;

    // ---- front ----
    let mut p = Page::default();
    marking(&mut p);
    p.text(51.0, 72.0, 8.5, F::Reg, "Prescribed by: DoDI 6040.45, DoDD 6490.02E, DHA-PI 6040.01");
    p.rect(47.0, 77.0, 608.0, 902.0, false, 1.4);
    p.mid(327.0, 94.0, 18.0, F::Bold, "TACTICAL COMBAT CASUALTY CARE (TCCC) CARD");
    p.line(47.0, 101.0, 608.0, 101.0, 0.7);
    top(&mut p, c, 118.0);
    p.dash(153.0);
    let field = |p: &mut Page, x: f32, label: &str, a: f32, b: f32, y: f32, v: &str| -> bool {
        p.text(x, y, 15.0, F::Bold, label);
        p.line(a, y + 9.0, b, y + 9.0, 0.8);
        p.fill(a + 3.0, b - 2.0, y + 4.0, v)
    };
    let name = [s(&i.last), [s(&i.first), s(&i.mi)].join(" ").trim().to_string()].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(", ");
    whole &= field(&mut p, 51.0, "NAME", 162.0, 454.0, 178.0, &name);
    p.text(99.0, 178.0, 11.0, F::Ital, "(Last, First):");
    field(&mut p, 458.0, "LAST 4:", 519.0, 603.0, 178.0, &s(&i.last4));
    p.text(51.0, 202.0, 15.0, F::Bold, "SEX:");
    p.check(106.0, 203.0, "M", i.sex.as_deref() == Some("M"));
    p.check(158.0, 203.0, "F", i.sex.as_deref() == Some("F"));
    field(&mut p, 211.0, "DATE", 336.0, 458.0, 201.0, &form_date(c.injury_time.unwrap_or(c.created), offset_min));
    p.text(254.0, 201.0, 11.0, F::Ital, "(DD-MMM-YY):");
    field(&mut p, 462.0, "TIME:", 518.0, 606.0, 201.0, &c.injury_time.map(time).unwrap_or_default());
    whole &= field(&mut p, 53.0, "SERVICE:", 129.0, 207.0, 225.0, &s(&i.service));
    whole &= field(&mut p, 211.0, "UNIT:", 255.0, 399.0, 225.0, &s(&i.unit));
    whole &= field(&mut p, 403.0, "ALLERGIES:", 503.0, 603.0, 225.0, &s(&i.allergies));
    p.dash(242.0);
    p.text(51.0, 263.0, 24.0, F::Bold, "M");
    p.text(71.0, 263.0, 16.0, F::Bold, "echanism of Injury:");
    p.text(230.0, 263.0, 13.0, F::Ital, "(X all that apply)");
    use Mechanism as M;
    for (x, y, l, m) in [
        (67.0, 288.0, "Artillery", M::Artillery), (177.0, 288.0, "Blunt", M::Blunt), (249.0, 288.0, "Burn", M::Burn), (320.0, 288.0, "Fall", M::Fall), (386.0, 288.0, "Grenade", M::Grenade), (480.0, 288.0, "GSW", M::Gsw), (551.0, 288.0, "IED", M::Ied),
        (67.0, 311.0, "Landmine", M::Landmine), (177.0, 311.0, "MVC", M::Mvc), (249.0, 311.0, "RPG", M::Rpg), (320.0, 311.0, "Other:", M::Other),
    ] {
        p.check(x, y, l, c.mechanisms.contains(&m));
    }
    p.line(393.0, 316.0, 603.0, 316.0, 0.8);
    whole &= p.fill(396.0, 601.0, 312.0, c.mechanism_text.as_deref().unwrap_or(""));
    p.dash(326.0);
    p.text(51.0, 347.0, 24.0, F::Bold, "I");
    p.text(58.0, 347.0, 16.0, F::Bold, "njury:");
    p.text(107.0, 347.0, 13.0, F::Ital, "(Mark injuries with an X)");
    figure(&mut p, c, View::Front, 168.0, 350.0, 0.94);
    figure(&mut p, c, View::Back, 434.0, 350.0, 0.94);
    for (l, x, y) in [(Limb::RArm, 68.0, 377.0), (Limb::LArm, 338.0, 377.0), (Limb::RLeg, 68.0, 641.0), (Limb::LLeg, 338.0, 641.0)] {
        p.text(x + 14.0, y, 15.5, F::Bold, &format!("TQ:  {}", l.label()));
        let t = c.tqs.get(&l);
        let kind = t.map(|t| t.kind.clone().unwrap_or_default()).unwrap_or_default();
        for (dy, n, v) in [(20.0, "TYPE:", kind), (44.0, "TIME:", t.map(|t| format!("{}{}", time(t.applied), q(t.confirmed))).unwrap_or_default())] {
            p.text(x, y + dy, 11.5, F::Bold, n);
            p.line(x + 45.0, y + dy + 8.0, x + 116.0, y + dy + 8.0, 0.8);
            whole &= p.fill(x + 47.0, x + 115.0, y + dy + 4.0, &v);
        }
    }
    p.dash(710.0);
    p.text(51.0, 731.0, 24.0, F::Bold, "S");
    p.text(67.0, 731.0, 16.0, F::Bold, "igns & Symptoms:");
    p.text(219.0, 731.0, 13.0, F::Ital, "(Fill in the blank)");
    const ROWS: [&str; 7] = ["Time", "Pulse (Rate & Location)", "Blood Pressure", "Respiratory Rate", "Pulse Ox % O2 Sat", "AVPU", "Pain Scale (0-10)"];
    // The first set and the latest three. Any others are on the continuation page.
    let n = c.vitals.len();
    let cols: Vec<_> = if n <= 4 { c.vitals.iter().collect() } else { c.vitals.iter().take(1).chain(c.vitals.iter().skip(n - 3)).collect() };
    whole &= n <= 4;
    for (r, label) in ROWS.iter().enumerate() {
        let y = 738.0 + r as f32 * 23.4;
        let shade = matches!(r, 1 | 2 | 5 | 6);
        if r > 0 {
            p.rect(62.0, y, 244.0, y + 23.4, shade, 0.6);
        }
        p.right(240.0, y + 17.0, 14.5, F::BoldItal, label);
        for k in 0..4 {
            let x = 244.0 + k as f32 * 91.0;
            p.rect(x, y, x + 91.0, y + 23.4, shade, 0.6);
            let Some((_, at, v, conf)) = cols.get(k) else {
                if r == 2 {
                    p.mid(x + 45.5, y + 17.0, 14.0, F::Bold, "/");
                }
                continue;
            };
            let num = |n: Option<u16>| n.map(|n| n.to_string()).unwrap_or_default();
            let t = match r {
                0 => format!("{}{}", time(*at), q(*conf)),
                1 => [num(v.pulse), v.pulse_site.clone().unwrap_or_default()].join(" ").trim().to_string(),
                2 if v.sys.is_none() && v.dia.is_none() => "/".into(),
                2 => format!("{}/{}", num(v.sys), v.dia.map_or("--".into(), |d| d.to_string())),
                3 => num(v.resp),
                4 => num(v.spo2),
                5 => v.avpu.map(|a| format!("{a:?}")).unwrap_or_default(),
                _ => v.pain.map(|p| p.to_string()).unwrap_or_default(),
            };
            whole &= p.fill_mid(x, x + 91.0, y + 17.0, &t);
        }
    }
    p.text(52.0, 917.0, 15.0, F::Bold, "DD FORM 1380, JUL 2025");
    p.right(602.0, 917.0, 15.0, F::Bold, "TCCC CARD");
    for (k, l) in ["Controlled by: DHA", "CUI Category: PRVCY", "Distribution/Dissemination Control: FEDCON"].iter().enumerate() {
        p.text(408.0, 932.0 + k as f32 * 12.0, 9.5, F::Reg, l);
    }
    p.text(51.0, 968.0, 9.5, F::Reg, "Printed from the TacCare electronic record in the DD Form 1380 layout.");

    // ---- back ----
    let mut b = Page::default();
    marking(&mut b);
    b.rect(47.0, 77.0, 608.0, 902.0, false, 1.4);
    top(&mut b, c, 96.0);
    b.dash(133.0);
    b.text(51.0, 154.0, 24.0, F::Bold, "T");
    b.text(65.0, 154.0, 16.0, F::Bold, "reatments:");
    b.text(156.0, 154.0, 13.0, F::Ital, "(X all that apply, and fill in the blank)");
    b.mid(530.0, 151.0, 16.0, F::BoldItal, "Type");
    b.text(59.0, 178.0, 16.0, F::Bold, "C:");
    b.text(83.0, 178.0, 15.0, F::Bold, "TQ-");
    b.text(83.0, 202.0, 15.0, F::Bold, "Dressing-");
    b.text(59.0, 225.0, 16.0, F::Bold, "A:");
    b.text(59.0, 248.0, 16.0, F::Bold, "B:");
    let has = |p: Proc| c.has(p);
    b.check(119.0, 178.0, "Extremity", !c.tqs.is_empty());
    b.check(218.0, 178.0, "Junctional", has(Proc::TqJunctional));
    b.check(328.0, 178.0, "Truncal", has(Proc::TqTruncal));
    b.check(166.0, 202.0, "Hemostatic", has(Proc::DressingHemostatic));
    b.check(281.0, 202.0, "Pressure", has(Proc::DressingPressure));
    b.check(380.0, 202.0, "Other", has(Proc::DressingOther));
    for (x, l, k) in [(83.0, "Intact", Proc::AirwayIntact), (152.0, "NPA", Proc::Npa), (212.0, "CRIC", Proc::Cric), (281.0, "ET-Tube", Proc::EtTube), (380.0, "SGA", Proc::Sga)] {
        b.check(x, 225.0, l, has(k));
    }
    for (x, l, k) in [(83.0, "O2", Proc::O2), (133.0, "Needle-D", Proc::NeedleD), (226.0, "Chest-Tube", Proc::ChestTube), (342.0, "Chest-Seal", Proc::ChestSeal)] {
        b.check(x, 248.0, l, has(k));
    }
    let kinds = |set: &[Proc]| {
        let mut v: Vec<String> = Vec::new();
        for m in c.procs.iter().filter(|m| set.contains(&m.proc)) {
            let side = m.side.map(|s| if s == Side::R { "R" } else { "L" });
            let t = [side.map(str::to_string), m.kind.clone(), Some(time(m.at))].into_iter().flatten().collect::<Vec<_>>().join(" ");
            v.push(format!("{t}{}", q(m.confirmed)));
        }
        v.join("; ")
    };
    for (y, set) in [
        (184.0, &[Proc::TqJunctional, Proc::TqTruncal][..]),
        (208.0, &[Proc::DressingHemostatic, Proc::DressingPressure, Proc::DressingOther][..]),
        (231.0, &[Proc::Npa, Proc::Cric, Proc::EtTube, Proc::Sga][..]),
        (254.0, &[Proc::O2, Proc::NeedleD, Proc::ChestTube, Proc::ChestSeal][..]),
    ] {
        b.line(459.0, y, 603.0, y, 0.8);
        whole &= b.fill(461.0, 602.0, y - 4.0, &kinds(set));
    }

    const X: [f32; 5] = [198.0, 368.0, 448.0, 528.0, 608.0];
    let head = |b: &mut Page, y: f32, names: [&str; 4]| {
        for k in 0..4 {
            b.rect(X[k], y, X[k + 1], y + 23.0, false, 0.6);
            b.mid((X[k] + X[k + 1]) / 2.0, y + 17.0, 15.0, F::BoldItal, names[k]);
        }
    };
    let mut rows = |b: &mut Page, y: f32, lines: usize, shade: bool, label: &[(&str, F)], data: &[[String; 4]]| {
        b.rect(82.0, y, 198.0, y + 28.0 * lines as f32, shade, 0.6);
        let mut ly = y + 14.0 * lines as f32 - label.len() as f32 * 7.5 + 11.0;
        for (t, f) in label {
            b.mid(140.0, ly, if *f == F::BoldItal { 15.5 } else { 11.0 }, *f, t);
            ly += if *f == F::BoldItal { 18.0 } else { 14.0 };
        }
        for r in 0..lines {
            let y = y + 28.0 * r as f32;
            for k in 0..4 {
                b.rect(X[k], y, X[k + 1], y + 28.0, shade, 0.6);
                if let Some(d) = data.get(r) {
                    whole &= b.fill_mid(X[k], X[k + 1], y + 20.0, &d[k]);
                }
            }
        }
        whole &= data.len() <= lines;
    };
    let fluid = |blood: bool| c.fluids.iter().filter(|f| f.blood == blood).map(|f| [f.name.clone(), f.volume_ml.map(|v| format!("{v} mL")).unwrap_or_default(), s(&f.route), format!("{}{}", time(f.at), q(f.confirmed))]).collect::<Vec<_>>();
    let pack = c.took_pill_pack();
    let med = |class: MedClass| {
        c.meds.iter().filter(|m| m.class == class && !(pack && content::PILL_PACK.iter().any(|p| p.name == m.name)))
            .map(|m| [m.name.clone(), format!("{} {}", s(&m.dose), s(&m.unit)).trim().to_string(), s(&m.route), format!("{}{}", time(m.at), q(m.confirmed))]).collect::<Vec<_>>()
    };
    b.text(59.0, 280.0, 16.0, F::Bold, "C:");
    head(&mut b, 264.0, ["Name", "Volume", "Route", "Time"]);
    rows(&mut b, 287.0, 2, true, &[("Fluid", F::BoldItal)], &fluid(false));
    rows(&mut b, 343.0, 2, false, &[("Blood", F::BoldItal), ("Product", F::BoldItal)], &fluid(true));
    b.text(59.0, 425.0, 16.0, F::Bold, "MEDS:");
    head(&mut b, 409.0, ["Name", "Dose", "Route", "Time"]);
    rows(&mut b, 432.0, 3, true, &[("Analgesic", F::BoldItal), ("(e.g., Ketamine,", F::Ital), ("Fentanyl, Morphine)", F::Ital)], &med(MedClass::Analgesic));
    rows(&mut b, 516.0, 2, false, &[("Antibiotic", F::BoldItal), ("(e.g., Moxifloxacin,", F::Ital), ("Ertapenem)", F::Ital)], &med(MedClass::Antibiotic));
    rows(&mut b, 572.0, 2, true, &[("Other", F::BoldItal), ("(e.g., TXA)", F::Ital)], &med(MedClass::Other));
    let eye = |x: Side| c.procs.iter().any(|m| m.proc == Proc::EyeShield && m.side.or(m.region.and_then(|r| r.side())) == Some(x));
    b.text(60.0, 654.0, 16.0, F::Bold, "OTHER:");
    b.check(133.0, 655.0, "Combat-Pill-Pack", pack);
    b.check(298.0, 655.0, "Eye-Shield (", has(Proc::EyeShield));
    b.check(419.0, 655.0, "R", eye(Side::R));
    b.check(463.0, 655.0, "L)", eye(Side::L));
    b.check(507.0, 655.0, "Splint", has(Proc::Splint));
    b.check(95.0, 678.0, "Hypothermia-Prevention", has(Proc::Hypothermia));
    b.text(316.0, 677.0, 12.5, F::Bold, "Type:");
    b.line(354.0, 684.0, 603.0, 684.0, 0.8);
    whole &= b.fill(357.0, 601.0, 680.0, &kinds(&[Proc::Hypothermia]));
    b.dash(694.0);
    b.text(51.0, 710.0, 15.5, F::Bold, "NOTES:");
    let mut notes = c.off_form_notes(time);
    if let Some(m) = c.meds.iter().find(|m| pack && m.name == content::PILL_PACK[0].name) {
        notes.push(format!("Pill pack {}", time(m.at)));
    }
    if let Some(bl) = &i.blood {
        notes.push(format!("Blood type {bl} (from record, not a crossmatch)"));
    }
    notes.extend(c.notes.iter().map(|(_, at, t, conf)| format!("{} {t}{}", time(*at), q(*conf))));
    notes.extend(c.findings.iter().filter(|f| f.3).map(|f| format!("Photo: {}", f.2)));
    let lines: Vec<String> = wrap(&notes.join(". ").replace("..", "."), F::Bold, 12.0, 540.0);
    for (k, l) in lines.iter().take(8).enumerate() {
        b.fill(56.0, 604.0, 728.0 + k as f32 * 14.5, &format!("{l:<90}"));
    }
    whole &= lines.len() <= 8;
    b.dash(853.0);
    b.text(51.0, 868.0, 15.5, F::Bold, "FIRST RESPONDER");
    b.text(51.0, 888.0, 15.0, F::Bold, "NAME");
    b.text(101.0, 888.0, 13.0, F::Ital, "(Last, First):");
    b.line(184.0, 895.0, 438.0, 895.0, 0.8);
    b.fill(187.0, 436.0, 891.0, c.first_responder.as_ref().map(|a| a.name.as_str()).unwrap_or(""));
    b.text(457.0, 888.0, 15.0, F::Bold, "LAST 4:");
    b.line(519.0, 895.0, 603.0, 895.0, 0.8);
    b.fill(522.0, 601.0, 891.0, last4.unwrap_or(""));
    b.text(52.0, 917.0, 15.0, F::Bold, "DD FORM 1380, JUL 2025 (Back)");
    b.right(602.0, 917.0, 15.0, F::Bold, "TCCC CARD");

    // ---- continuation ----
    let mut pages = vec![p, b];
    if !whole {
        for p in &mut pages {
            p.text(51.0, 984.0, 10.5, F::Bold, "More was recorded than the form holds. See the continuation page.");
        }
        let (dead, ok) = (voided(events), confirmed_later(events));
        let mut live: Vec<&Event> = events.iter().filter(|e| !dead.contains(e.id.as_str()) && !matches!(e.body, Body::Void { .. } | Body::Confirm { .. } | Body::Photo { .. } | Body::Walk { .. } | Body::Chat { .. })).collect();
        live.sort_by_key(|e| (e.at, e.recorded));
        let mut rows: Vec<(String, String)> = Vec::new();
        for e in live {
            let conf = e.confirmed || ok.contains(e.id.as_str());
            if !conf && matches!(e.body, Body::PhotoFinding { .. }) {
                continue;
            }
            for (k, l) in wrap(&format!("{}{} ({})", handoff::describe(&e.body), q(conf), e.author.name), F::Reg, 13.0, 620.0).into_iter().enumerate() {
                rows.push((if k == 0 { format!("{} {}", form_date(e.at, offset_min), time(e.at)) } else { String::new() }, l));
            }
        }
        for chunk in rows.chunks(48) {
            let mut p = Page::default();
            p.mid(467.0, 60.0, 15.0, F::Bold, "CUI (when filled in)");
            p.mid(467.0, 1150.0, 15.0, F::Bold, "CUI (when filled in)");
            p.text(51.0, 90.0, 16.0, F::Bold, "TCCC card continuation: every entry, in order");
            p.text(51.0, 112.0, 13.0, F::Reg, &format!("{} {} {}", c.label(), name, c.identity.battle_roster().unwrap_or_default()));
            p.line(51.0, 120.0, 884.0, 120.0, 1.0);
            for (k, (t, l)) in chunk.iter().enumerate() {
                let y = 142.0 + k as f32 * 20.0;
                p.text(51.0, y, 13.0, F::Bold, t);
                p.text(220.0, y, 13.0, F::Reg, l);
            }
            pages.push(p);
        }
    }
    doubt |= c.vitals.iter().any(|v| !v.3);
    if doubt {
        for p in pages.iter_mut().take(2) {
            p.text(408.0, 968.0, 9.5, F::Bold, "? means dictated and not yet confirmed by the medic.");
        }
    }
    write(&pages)
}

fn write(pages: &[Page]) -> Vec<u8> {
    let n = pages.len();
    let mut objs: Vec<Vec<u8>> = vec![
        b"<< /Type /Catalog /Pages 2 0 R /Lang (en-US) /ViewerPreferences << /DisplayDocTitle true >> >>".to_vec(),
        format!("<< /Type /Pages /Count {n} /Kids [{}] /MediaBox [0 0 612 792] /Resources << /Font << /F1 4 0 R /F2 5 0 R /F3 6 0 R /F4 7 0 R >> >> >>", (0..n).map(|i| format!("{} 0 R", 8 + i * 2)).collect::<Vec<_>>().join(" ")).into_bytes(),
        b"<< /Title (TCCC card, CUI when filled in) /Producer (TacCare) >>".to_vec(),
    ];
    for f in ["Helvetica", "Helvetica-Bold", "Helvetica-Oblique", "Helvetica-BoldOblique"] {
        objs.push(format!("<< /Type /Font /Subtype /Type1 /BaseFont /{f} /Encoding /WinAnsiEncoding >>").into_bytes());
    }
    for (i, p) in pages.iter().enumerate() {
        objs.push(format!("<< /Type /Page /Parent 2 0 R /Contents {} 0 R >>", 9 + i * 2).into_bytes());
        let z = miniz_oxide::deflate::compress_to_vec_zlib(p.0.as_bytes(), 8);
        let mut o = format!("<< /Length {} /Filter /FlateDecode >>\nstream\n", z.len()).into_bytes();
        o.extend(z);
        o.extend(b"\nendstream");
        objs.push(o);
    }
    let mut out = b"%PDF-1.5\n%\xe2\xe3\xcf\xd3\n".to_vec();
    let mut at = Vec::new();
    for (i, o) in objs.iter().enumerate() {
        at.push(out.len());
        out.extend(format!("{} 0 obj\n", i + 1).into_bytes());
        out.extend(o);
        out.extend(b"\nendobj\n");
    }
    let start = out.len();
    out.extend(format!("xref\n0 {}\n0000000000 65535 f \n", objs.len() + 1).into_bytes());
    for a in at {
        out.extend(format!("{a:010} 00000 n \n").into_bytes());
    }
    out.extend(format!("trailer\n<< /Size {} /Root 1 0 R /Info 3 0 R >>\nstartxref\n{start}\n%%EOF\n", objs.len() + 1).into_bytes());
    out
}
