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
    let s: Vec<String> = c
        .vitals
        .last()
        .map(|(_, at, v, _)| {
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
        .filter(|e| !dead.contains(e.id.as_str()) && !matches!(e.body, Body::Photo { .. } | Body::PhotoFinding { .. } | Body::Void { .. }))
        .cloned()
        .collect()
}

const FRAME: usize = 700;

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
