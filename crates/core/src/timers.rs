//! Passive reminders. They never block, beep or interrupt.
use crate::body::Limb;
use crate::card::Card;
use crate::model::{Ms, Proc};
use serde::Serialize;

const MIN: i64 = 60_000;
const HOUR: i64 = 60 * MIN;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum Level {
    Info,
    Due,
    Late,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Chip {
    pub key: &'static str,
    pub text: String,
    pub level: Level,
    pub detail: &'static str,
}

pub fn hm(ms: i64) -> String {
    let m = ms.max(0) / MIN;
    format!("{}:{:02}", m / 60, m % 60)
}

fn tq_chip(limb: Limb, applied: Ms, now: Ms) -> Chip {
    let age = now - applied;
    let (level, detail) = if age >= 6 * HOUR {
        (Level::Late, "Over 6 hours. Do not remove without close monitoring and lab capability.")
    } else if age >= 2 * HOUR {
        (Level::Due, "Over 2 hours. ASM and CLS: do not convert without medical direction.")
    } else {
        (Level::Info, "Aim to convert within 2 hours if not in shock, the wound can be watched, and it is not an amputation.")
    };
    Chip { key: "tq", text: format!("TQ {} {}", limb.label(), hm(age)), level, detail }
}

pub fn chips(c: &Card, now: Ms) -> Vec<Chip> {
    let mut out: Vec<Chip> = Vec::new();
    let mut tqs: Vec<_> = c.tqs.iter().filter(|(_, t)| t.on()).collect();
    tqs.sort_by_key(|(_, t)| t.applied);
    out.extend(tqs.into_iter().map(|(l, t)| tq_chip(*l, t.applied, now)));

    let given = |n: &str| c.meds.iter().any(|m| m.name.starts_with(n));
    let bleeding = !c.tqs.is_empty() || c.has(Proc::TqJunctional) || c.has(Proc::TqTruncal) || c.has(Proc::WoundPacking) || c.tbi || c.fluids.iter().any(|f| f.blood);
    if bleeding && !given("TXA") {
        match c.time_of_injury() {
            None => out.push(Chip { key: "txa", text: "TXA: injury time?".into(), level: Level::Info, detail: "TXA is given within 3 hours of injury. Record the injury time to start the clock." }),
            Some(t) => {
                let left = 3 * HOUR - (now - t);
                out.push(if left > 0 {
                    Chip { key: "txa", text: format!("TXA window {}", hm(left)), level: if left < 30 * MIN { Level::Due } else { Level::Info }, detail: "TXA not recorded. Not later than 3 hours after injury." }
                } else {
                    Chip { key: "txa", text: "TXA window closed".into(), level: Level::Late, detail: "More than 3 hours since injury." }
                });
            }
        }
    }
    if let Some(m) = c.meds.iter().filter(|m| m.name.starts_with("Ketamine") || m.name.starts_with("Esketamine")).max_by_key(|m| m.at) {
        let age = now - m.at;
        if age < 4 * HOUR {
            let esk = m.name.starts_with("Esk");
            out.push(Chip { key: "ket", text: format!("{} {} ago", if esk { "Esketamine" } else { "Ketamine" }, hm(age)), level: Level::Info, detail: "May repeat every 30 minutes as needed." });
        }
        let charted = c.vitals.iter().any(|(_, at, v, _)| v.avpu.is_some() && *at <= m.at + 5 * MIN);
        if !charted {
            out.push(Chip { key: "avpu", text: "AVPU?".into(), level: Level::Due, detail: "Guidelines ask for AVPU on the card before ketamine." });
        }
    }
    if c.fluids.iter().any(|f| f.blood) && !given("Calcium") {
        out.push(Chip { key: "ca", text: "Calcium?".into(), level: Level::Due, detail: "1 g after the first transfused product." });
    }
    if c.tbi {
        let last = c.vitals.iter().filter(|(_, _, v, _)| v.avpu.is_some()).map(|(_, at, _, _)| *at).max();
        let (text, level) = match last {
            Some(t) => (format!("Neuro check {} ago", hm(now - t)), if now - t > 10 * MIN { Level::Due } else { Level::Info }),
            None => ("Neuro check due".into(), Level::Due),
        };
        out.push(Chip { key: "neuro", text, level, detail: "Recheck every 5 to 10 minutes." });
    }
    out
}

/// SpO2 low for this casualty: under 90, or under 92 with moderate or severe TBI.
pub fn spo2_low(v: u16, tbi: bool) -> bool {
    v < if tbi { 92 } else { 90 }
}

/// Clock text. `offset_min` is minutes east of UTC; `None` prints Zulu.
pub fn clock(ms: Ms, offset_min: Option<i32>) -> String {
    let t = ms.div_euclid(MIN) + offset_min.unwrap_or(0) as i64;
    let d = t.rem_euclid(24 * 60);
    format!("{:02}{:02}{}", d / 60, d % 60, if offset_min.is_none() { "Z" } else { "L" })
}

/// DD-MMM-YY, as the form asks.
pub fn form_date(ms: Ms, offset_min: Option<i32>) -> String {
    use chrono::{DateTime, Datelike};
    const M: [&str; 12] = ["JAN", "FEB", "MAR", "APR", "MAY", "JUN", "JUL", "AUG", "SEP", "OCT", "NOV", "DEC"];
    let d = DateTime::from_timestamp_millis(ms + offset_min.unwrap_or(0) as i64 * MIN).unwrap_or_default();
    format!("{:02}-{}-{:02}", d.day(), M[d.month0() as usize], d.year().rem_euclid(100))
}

/// The latest moment matching a spoken HHMM that is not more than 10 minutes ahead.
pub fn resolve_hhmm(hhmm: u16, now: Ms, offset_min: i32) -> Ms {
    let day = 24 * HOUR;
    let local = now + offset_min as i64 * MIN;
    let midnight = local.div_euclid(day) * day;
    let mut t = midnight + (hhmm / 100) as i64 * HOUR + (hhmm % 100) as i64 * MIN;
    if t > local + 10 * MIN {
        t -= day;
    }
    t - offset_min as i64 * MIN
}
