//! Handing a casualty to the next person: spoken MIST, and a QR-sized packet.
use crate::card::Card;
use crate::model::*;
use crate::timers::clock;

/// Mechanism, Injuries, Signs, Treatments, in the order it is spoken.
pub fn mist(c: &Card, offset: Option<i32>) -> Vec<(&'static str, String)> {
    let t = |ms| clock(ms, offset);
    let mut m: Vec<String> = c.mechanisms.iter().filter(|m| **m != Mechanism::Other || c.mechanism_text.is_none()).map(|m| m.label().to_string()).collect();
    m.extend(c.mechanism_text.clone());
    if let Some(i) = c.injury_time {
        m.push(format!("at {}", t(i)));
    }
    let mut i: Vec<String> = c.wounds.iter().map(|w| format!("{} {}", w.kind.clone().unwrap_or_else(|| "Wound".into()), w.region.words())).collect();
    i.dedup();
    if !c.burns.is_empty() {
        i.push(format!("burns {}%", c.burn().1));
    }
    if c.tbi {
        i.push("suspected TBI".into());
    }
    // The newest value of each sign. A set that left one out does not hide it, but nothing
    // older than half an hour before the last set is spoken as current.
    let latest = c.vitals.iter().map(|v| v.1).max().map(|last| {
        let mut v = Vitals::default();
        c.vitals.iter().filter(|x| x.1 >= last - 1_800_000).for_each(|x| v.merge(&x.2));
        (last, v)
    });
    let s: Vec<String> = latest
        .as_ref()
        .map(|(at, v)| {
            let mut s = Vec::new();
            if let Some(a) = v.avpu { s.push(format!("AVPU {}", a.letter())) }
            if let Some(p) = v.pulse { s.push(format!("pulse {p}")) }
            if let Some(p) = v.sys { s.push(format!("BP {p}/{}", v.dia.map_or("--".into(), |d| d.to_string()))) }
            if let Some(p) = v.resp { s.push(format!("resp {p}")) }
            if let Some(p) = v.spo2 { s.push(format!("sats {p}%")) }
            if let Some(p) = v.pain { s.push(format!("pain {p}")) }
            if !s.is_empty() { s.push(format!("at {}", t(*at))) }
            s
        })
        .unwrap_or_default();
    let mut tx: Vec<String> = c.tqs.iter().map(|(l, q)| format!("TQ {} {}{}", l.words(), t(q.applied), if q.last == TqAction::Applied { String::new() } else { format!(", {} {}", q.last.label().to_lowercase(), t(q.last_at)) })).collect();
    tx.extend(c.procs.iter().map(|p| format!("{}{}", p.proc.label(), p.region.map_or(String::new(), |r| format!(" {}", r.words())))));
    tx.extend(c.meds.iter().map(|m| format!("{} {} {}", m.name, m.dose_text(), t(m.at))));
    tx.extend(c.fluids.iter().map(|f| format!("{} {}{}", f.name, f.volume_ml.map_or(String::new(), |v| format!("{v} ml ")), t(f.at))));
    let none = |v: Vec<String>| if v.is_empty() { "Not recorded".to_string() } else { v.join(", ") };
    vec![("Mechanism", none(m)), ("Injuries", none(i)), ("Signs", none(s)), ("Treatments", none(tx))]
}

/// Photos and empty bookkeeping stay behind: a QR code only has room for what matters.
fn essential(events: &[Event]) -> Vec<Event> {
    let dead = crate::card::voided(events);
    events
        .iter()
        .filter(|e| !dead.contains(e.id.as_str()) && !matches!(e.body, Body::Photo { .. } | Body::PhotoFinding { .. } | Body::Void { .. } | Body::Walk { .. } | Body::Chat { .. }))
        .cloned()
        .collect()
}

const FRAME: usize = 420;

/// The record as one or more QR texts: `TC1/<tag>/<n>/<total>/<data>`.
pub fn pack(events: &[Event]) -> Vec<String> {
    use base64::Engine;
    let raw = serde_json::to_vec(&essential(events)).unwrap_or_default();
    let z = miniz_oxide::deflate::compress_to_vec(&raw, 9);
    let tag = format!("{:08x}", checksum(&z));
    let text = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(z);
    let n = text.len().div_ceil(FRAME).max(1);
    (0..n).map(|i| format!("TC1/{tag}/{}/{n}/{}", i + 1, &text[i * FRAME..text.len().min((i + 1) * FRAME)])).collect()
}

fn checksum(b: &[u8]) -> u32 {
    b.iter().fold(0x811c_9dc5, |h, x| (h ^ *x as u32).wrapping_mul(0x0100_0193))
}

/// Collects scanned frames in any order.
#[derive(Clone, Debug, Default)]
pub struct Receiver {
    tag: String,
    parts: Vec<Option<String>>,
}

impl Receiver {
    /// `None` if this is not a TacCare code.
    pub fn add(&mut self, text: &str) -> Option<(usize, usize)> {
        let mut p = text.strip_prefix("TC1/")?.splitn(4, '/');
        let (tag, i, n, data) = (p.next()?, p.next()?.parse::<usize>().ok()?, p.next()?.parse::<usize>().ok()?, p.next()?);
        if !(1..=200).contains(&n) || i < 1 || i > n {
            return None;
        }
        if self.tag != tag || self.parts.len() != n {
            (self.tag, self.parts) = (tag.into(), vec![None; n]);
        }
        self.parts[i - 1] = Some(data.into());
        Some((self.parts.iter().flatten().count(), n))
    }

    pub fn finish(&self) -> Option<Vec<Event>> {
        use base64::Engine;
        let text: String = self.parts.iter().map(|p| p.as_deref()).collect::<Option<Vec<_>>>()?.concat();
        let z = base64::engine::general_purpose::URL_SAFE_NO_PAD.decode(text).ok()?;
        if format!("{:08x}", checksum(&z)) != self.tag {
            return None;
        }
        let raw = miniz_oxide::inflate::decompress_to_vec_with_limit(&z, 4_000_000).ok()?;
        serde_json::from_slice(&raw).ok().filter(|e: &Vec<Event>| !e.is_empty() && e.iter().all(|x| x.casualty == e[0].casualty))
    }
}

/// A QR code as an SVG path on a `size` by `size` grid.
pub fn qr(text: &str) -> Option<(i32, String)> {
    let q = qrcodegen::QrCode::encode_text(text, qrcodegen::QrCodeEcc::Low).ok()?;
    let n = q.size();
    let mut d = String::new();
    for y in 0..n {
        for x in 0..n {
            if q.get_module(x, y) {
                d.push_str(&format!("M{x} {y}h1v1h-1z"));
            }
        }
    }
    Some((n, d))
}

/// One entry in plain words, for the timeline and the undo bar.
pub fn describe(b: &Body) -> String {
    let join = |v: Vec<Option<String>>| v.into_iter().flatten().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" ");
    match b {
        Body::Created { .. } => "Casualty started".into(),
        Body::Identity { id } => {
            let mut v: Vec<String> = Vec::new();
            v.extend(id.display());
            for (k, x) in [("", &id.rank), ("sex", &id.sex), ("", &id.service), ("", &id.unit), ("DoD ID", &id.dod_id), ("last 4", &id.last4), ("blood", &id.blood), ("allergies", &id.allergies)] {
                if let Some(x) = x {
                    v.push(format!("{k} {x}").trim().to_string());
                }
            }
            if let Some(w) = id.weight_lb {
                v.push(format!("{w} lb"));
            }
            format!("Identity: {}", v.join(", "))
        }
        Body::IdentityCleared => "Identity removed".into(),
        Body::Evac { value } => format!("Evacuation {}", value.label()),
        Body::Mechanism { value, on, text } => format!("{}{}", if *on { "" } else { "Not " }, text.clone().unwrap_or_else(|| value.label().into())),
        Body::InjuryTime => "Time of injury".into(),
        Body::Wound { region, kind, .. } => format!("{}, {}", kind.clone().unwrap_or_else(|| "Wound".into()), region.words()),
        Body::Burn { region, view } => format!("Burn, {} {}", region.words(), if *view == crate::body::View::Front { "front" } else { "back" }),
        Body::Tq { limb, action, kind } => join(vec![Some(format!("Tourniquet {}", limb.words())), (*action != TqAction::Applied).then(|| action.label().to_lowercase()), kind.clone()]),
        Body::Proc { proc, region, side, kind, site, worked } => join(vec![
            Some(proc.label().into()),
            region.map(|r| r.words().into()).or(side.map(|s| s.word().into())),
            kind.clone().map(|k| format!("({k})")),
            site.clone(),
            worked.map(|w| if w { "improved".into() } else { "no change".into() }),
        ]),
        Body::Vitals { v } => {
            let mut s: Vec<String> = Vec::new();
            if let Some(x) = v.pulse { s.push(format!("pulse {x}{}", v.pulse_site.as_ref().map(|p| format!(" {p}")).unwrap_or_default())) }
            if let Some(x) = v.sys { s.push(format!("BP {x}/{}", v.dia.map_or("--".into(), |d| d.to_string()))) }
            if let Some(x) = v.resp { s.push(format!("RR {x}")) }
            if let Some(x) = v.spo2 { s.push(format!("SpO2 {x}%")) }
            if let Some(x) = v.avpu { s.push(format!("AVPU {}", x.letter())) }
            if let Some(x) = v.pain { s.push(format!("pain {x}")) }
            if let Some(x) = v.etco2 { s.push(format!("EtCO2 {x}")) }
            format!("Vitals: {}", s.join(", "))
        }
        Body::Med { name, dose, unit, route, .. } => join(vec![Some(name.clone()), dose.clone(), unit.clone(), route.clone()]),
        Body::Fluid { name, volume_ml, route, .. } => join(vec![Some(name.clone()), volume_ml.map(|v| format!("{v} ml")), route.clone()]),
        Body::Note { text } => format!("Note: {text}"),
        Body::Photo { .. } => "Photo".into(),
        Body::PhotoFinding { text, .. } => format!("Photo suggestion: {text}"),
        Body::StepClear { step } => format!("{} checked, nothing needed", step.label()),
        Body::Tbi { on } => if *on { "Suspected moderate or severe TBI".into() } else { "TBI removed".into() },
        Body::Void { .. } => "Entry removed".into(),
        Body::Confirm { .. } => "Entry confirmed".into(),
        Body::Claim { by } => format!("Claimed by {}", by.name),
        Body::Closed => "Card closed".into(),
        Body::Chat { ask, .. } => format!("Asked: {ask}"),
        Body::Walk { ask, .. } => if ask == crate::walk::START { "Walk me through started".into() } else { "Walk me through answer".into() },
        Body::Handover { from, to } => format!("Handed over from {} to {}", from.called(), to.called()),
        Body::Reopened => "Card reopened".into(),
    }
}
