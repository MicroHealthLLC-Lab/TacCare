//! FHIR R4 mapping. Standard FHIR first: anything one EHR needs beyond this lives in an
//! adapter in the sync crate.
//!
//! Each entry becomes one or more resources with a stable identifier, so sending the same
//! thing twice cannot make a duplicate. Codes are only used where they were looked up on a
//! terminology server; everything else goes as plain text.
use crate::body::Region;
use crate::card::{confirmed_later, voided, Card};
use crate::content::rxnorm;
use crate::model::*;
use base64::Engine;
use chrono::DateTime;
use serde_json::{json, Map, Value};

pub const SYS: &str = "https://microhealthllc.com/taccare/id";
pub const LOG_TYPE: &str = "taccare-event-log";
const SCT: &str = "http://snomed.info/sct";
const LOINC: &str = "http://loinc.org";
pub const DOD_ID: &str = "urn:oid:2.16.840.1.113883.3.42.10001.100001.12";

#[derive(Clone, Debug, Default)]
pub struct Ctx {
    pub device: String,
    /// Extra `meta.security` labels some servers require.
    pub security: Vec<Value>,
    pub server_assigns_ids: bool,
}

pub fn instant(ms: Ms) -> String {
    DateTime::from_timestamp_millis(ms).unwrap_or_default().format("%Y-%m-%dT%H:%M:%S%.3fZ").to_string()
}

fn parse_time(v: &Value) -> Option<Ms> {
    let s = v.as_str()?;
    DateTime::parse_from_rfc3339(s).ok().map(|d| d.timestamp_millis()).or_else(|| DateTime::parse_from_rfc3339(&format!("{}T00:00:00Z", s.get(..10)?)).ok().map(|d| d.timestamp_millis()))
}

/// A second stable UUID for a resource derived from the same entry.
fn derived(id: &str, n: u8) -> String {
    if n == 0 {
        return id.to_string();
    }
    let cut = id.len().saturating_sub(2);
    let last = u8::from_str_radix(&id[cut..], 16).unwrap_or(0);
    // Change the version nibble too, so a derived ID can never equal another entry's own ID.
    let mut s = format!("{}{:02x}", &id[..cut], last ^ n);
    if s.len() == 36 {
        s.replace_range(14..15, "8");
    }
    s
}

fn concept(text: &str, coding: Option<(&str, &str, &str)>) -> Value {
    match coding {
        Some((sys, code, display)) => json!({"coding": [{"system": sys, "code": code, "display": display}], "text": text}),
        None => json!({"text": text}),
    }
}
fn sct(text: &str, c: Option<(&str, &str)>) -> Value {
    concept(text, c.map(|(a, b)| (SCT, a, b)))
}
fn site(r: Region) -> Value {
    json!([sct(r.label(), r.snomed())])
}
fn ident(v: &str) -> Value {
    json!([{"system": SYS, "value": v}])
}

pub fn patient_id(casualty: &str) -> String {
    derived(casualty, 0xA1)
}
pub fn encounter_id(casualty: &str) -> String {
    derived(casualty, 0xA2)
}
fn urn(id: &str) -> String {
    format!("urn:uuid:{id}")
}

struct Out {
    entries: Vec<Value>,
}
impl Out {
    /// `put` replaces an earlier copy; otherwise the server keeps what it already has.
    fn add(&mut self, id: &str, mut res: Value, put: bool, ctx: &Ctx) {
        let kind = res["resourceType"].as_str().unwrap_or_default().to_string();
        if !ctx.security.is_empty() {
            res["meta"]["security"] = json!(ctx.security);
        }
        if res.get("identifier").is_none() {
            res["identifier"] = if kind == "Composition" { json!({"system": SYS, "value": id}) } else { ident(id) };
        }
        let q = format!("identifier={SYS}|{id}");
        let req = if put { json!({"method": "PUT", "url": format!("{kind}?{q}")}) } else { json!({"method": "POST", "url": kind, "ifNoneExist": q}) };
        self.entries.push(json!({"fullUrl": urn(id), "resource": res, "request": req}));
    }
}

fn performer(a: &Author) -> Value {
    let who = if a.name.is_empty() { "Unknown responder".to_string() } else { format!("{} ({})", a.name, a.role) };
    json!({"display": if a.verified { who } else { format!("{who}, not verified") }})
}

fn patient(card: &Card) -> Value {
    let i = &card.identity;
    let mut ids = vec![json!({"system": SYS, "value": patient_id(&card.casualty)})];
    if let Some(d) = &i.dod_id {
        ids.push(json!({"system": DOD_ID, "value": d, "type": {"text": "DoD ID number"}}));
    }
    if let Some(b) = i.battle_roster() {
        ids.push(json!({"system": "https://microhealthllc.com/taccare/battle-roster", "value": b, "type": {"text": "Battle roster number"}}));
    }
    let mut name = Map::new();
    match &i.last {
        Some(l) => {
            name.insert("family".into(), json!(l));
        }
        None => {
            name.insert("text".into(), json!(format!("Unknown casualty {}", card.number)));
        }
    }
    let given: Vec<&String> = [&i.first, &i.mi].into_iter().flatten().collect();
    if !given.is_empty() {
        name.insert("given".into(), json!(given));
    }
    if let Some(r) = &i.rank {
        name.insert("prefix".into(), json!([r]));
    }
    let gender = match i.sex.as_deref() {
        Some("M") => "male",
        Some("F") => "female",
        _ => "unknown",
    };
    let mut ext = Vec::new();
    for (k, v) in [("service", &i.service), ("unit", &i.unit)] {
        if let Some(v) = v {
            ext.push(json!({"url": format!("https://microhealthllc.com/taccare/{k}"), "valueString": v}));
        }
    }
    let mut p = json!({"resourceType": "Patient", "identifier": ids, "name": [name], "gender": gender});
    if !ext.is_empty() {
        p["extension"] = json!(ext);
    }
    p
}

fn encounter(card: &Card, start: Ms) -> Value {
    let mut e = json!({
        "resourceType": "Encounter",
        "status": if card.closed { "finished" } else { "in-progress" },
        "class": {"system": "http://terminology.hl7.org/CodeSystem/v3-ActCode", "code": "FLD", "display": "field"},
        "type": [{"text": "Tactical Combat Casualty Care"}],
        "subject": {"reference": urn(&patient_id(&card.casualty))},
        "period": {"start": instant(start)},
    });
    if card.closed {
        e["period"]["end"] = json!(instant(card.last_activity));
    }
    if let Some(v) = card.evac {
        e["priority"] = json!({"text": format!("Evacuation: {}", v.label())});
    }
    let mut why: Vec<Value> = card.mechanisms.iter().map(|m| json!({"text": format!("Mechanism: {}", m.label())})).collect();
    if let Some(t) = &card.mechanism_text {
        why.push(json!({"text": format!("Mechanism: {t}")}));
    }
    if !why.is_empty() {
        e["reasonCode"] = json!(why);
    }
    e
}

fn wound_code(mechanism: Option<Mechanism>, kind: Option<&str>) -> (&'static str, &'static str) {
    match (kind, mechanism) {
        (Some("Amputation"), _) => ("262595009", "Traumatic amputation"),
        (Some("Laceration"), _) => ("312608009", "Laceration - injury"),
        (Some("Puncture") | Some("Stab wound"), _) => ("312609001", "Puncture wound - injury"),
        (Some("Fracture") | Some("Open fracture"), _) => ("125605004", "Fracture of bone"),
        (_, Some(Mechanism::Gsw)) => ("283545005", "Gunshot wound"),
        (_, Some(Mechanism::Burn)) => ("125666000", "Burn"),
        _ => ("417746004", "Traumatic injury"),
    }
}

fn route(r: &str) -> Value {
    let c = match r {
        "IV" => Some(("47625008", "Intravenous route")),
        "IO" => Some(("417255000", "Intraosseous route")),
        "IM" => Some(("78421000", "Intramuscular route")),
        "IN" => Some(("46713006", "Nasal route")),
        "PO" => Some(("26643006", "Oral route")),
        _ => None,
    };
    sct(r, c)
}

fn vitals_category() -> Value {
    json!([{"coding": [{"system": "http://terminology.hl7.org/CodeSystem/observation-category", "code": "vital-signs", "display": "Vital Signs"}]}])
}

fn quantity(v: impl Into<f64>, unit: &str, ucum: &str) -> Value {
    let v: f64 = v.into();
    let n = if v.fract() == 0.0 { json!(v as i64) } else { json!(v) };
    json!({"value": n, "unit": unit, "system": "http://unitsofmeasure.org", "code": ucum})
}

fn observations(v: &Vitals) -> Vec<(u8, Value)> {
    let lo = |code: &str, text: &str| concept(text, Some((LOINC, code, text)));
    let mut o = Vec::new();
    if let Some(x) = v.pulse {
        let mut r = json!({"code": lo("8867-4", "Heart rate"), "valueQuantity": quantity(x, "beats/min", "/min")});
        if let Some(s) = &v.pulse_site {
            r["bodySite"] = json!({"text": s});
        }
        o.push((1, r));
    }
    if let Some(s) = v.sys {
        let mut comp = vec![json!({"code": lo("8480-6", "Systolic blood pressure"), "valueQuantity": quantity(s, "mmHg", "mm[Hg]")})];
        if let Some(d) = v.dia {
            comp.push(json!({"code": lo("8462-4", "Diastolic blood pressure"), "valueQuantity": quantity(d, "mmHg", "mm[Hg]")}));
        }
        o.push((2, json!({"code": lo("85354-9", "Blood pressure panel with all children optional"), "component": comp})));
    }
    if let Some(x) = v.resp {
        o.push((3, json!({"code": lo("9279-1", "Respiratory rate"), "valueQuantity": quantity(x, "breaths/min", "/min")})));
    }
    if let Some(x) = v.spo2 {
        o.push((4, json!({"code": {"coding": [{"system": LOINC, "code": "2708-6", "display": "Oxygen saturation in Arterial blood"}, {"system": LOINC, "code": "59408-5", "display": "Oxygen saturation in Arterial blood by Pulse oximetry"}], "text": "SpO2"}, "valueQuantity": quantity(x, "%", "%")})));
    }
    if let Some(x) = v.avpu {
        o.push((5, json!({"code": lo("67775-7", "Level of responsiveness"), "valueCodeableConcept": {"text": format!("{} - {}", x.letter(), x.word())}})));
    }
    if let Some(x) = v.pain {
        o.push((6, json!({"code": lo("72514-3", "Pain severity - 0-10 verbal numeric rating [Score] - Reported"), "valueQuantity": quantity(x, "{score}", "{score}")})));
    }
    if let Some(x) = v.etco2 {
        o.push((7, json!({"code": lo("19889-5", "Carbon dioxide/Gas.total.at end expiration in Exhaled gas"), "valueQuantity": quantity(x, "mmHg", "mm[Hg]")})));
    }
    o
}

/// Resources for one entry, before identifiers and references are attached.
fn map_event(e: &Event, dead: bool, confirmed: bool) -> Vec<(u8, Value)> {
    let when = instant(e.at);
    // Dictation nobody has checked yet is sent, but never with a status that claims it is
    // settled.
    let pick = |settled, unsure| if dead { "entered-in-error" } else if confirmed { settled } else { unsure };
    let done = pick("completed", "unknown");
    let fin = pick("final", "preliminary");
    let verification = pick("provisional", "unconfirmed");
    let condition = |code: Value, r: Region| {
        let mut c = json!({"resourceType": "Condition", "code": code, "bodySite": site(r), "recordedDate": when, "category": [{"coding": [{"system": "http://terminology.hl7.org/CodeSystem/condition-category", "code": "encounter-diagnosis"}]}]});
        if dead {
            c["verificationStatus"] = json!({"coding": [{"system": "http://terminology.hl7.org/CodeSystem/condition-ver-status", "code": "entered-in-error"}]});
        } else {
            c["clinicalStatus"] = json!({"coding": [{"system": "http://terminology.hl7.org/CodeSystem/condition-clinical", "code": "active"}]});
            c["verificationStatus"] = json!({"coding": [{"system": "http://terminology.hl7.org/CodeSystem/condition-ver-status", "code": verification}]});
        }
        c
    };
    match &e.body {
        Body::Wound { region, mechanism, kind, .. } => {
            let text = format!("{}, {}", kind.clone().unwrap_or_else(|| "Wound".into()), region.words());
            vec![(0, condition(sct(&text, Some(wound_code(*mechanism, kind.as_deref()))), *region))]
        }
        Body::Burn { region, view } => vec![(0, condition(sct(&format!("Burn, {} ({})", region.words(), if *view == crate::body::View::Front { "front" } else { "back" }), Some(("125666000", "Burn"))), *region))],
        Body::Tq { limb, action, kind } => {
            let code = match action {
                TqAction::Applied | TqAction::Reapplied => Some(("20655006", "Application of tourniquet")),
                TqAction::Converted | TqAction::Removed => Some(("241732002", "Tourniquet removal")),
                TqAction::Reassessed => None,
            };
            let text = format!("Tourniquet {}{}", action.label().to_lowercase(), kind.as_ref().map(|k| format!(" ({k})")).unwrap_or_default());
            vec![(0, json!({"resourceType": "Procedure", "status": done, "code": sct(&text, code), "bodySite": [sct(limb.label(), Some(limb.snomed()))], "performedDateTime": when, "performer": [{"actor": performer(&e.author)}]}))]
        }
        Body::Proc { proc, region, side, kind, site: at, worked } => {
            // "Airway intact" and "disarmed" are findings, not procedures.
            if matches!(proc, Proc::AirwayIntact | Proc::Disarmed) {
                return vec![(0, json!({"resourceType": "Observation", "status": fin, "code": {"text": proc.label()}, "valueBoolean": true, "effectiveDateTime": when}))];
            }
            let text = match kind {
                Some(k) => format!("{} ({k})", proc.label()),
                None => proc.label().to_string(),
            };
            let mut p = json!({"resourceType": "Procedure", "status": done, "code": sct(&text, proc.snomed()), "performedDateTime": when, "performer": [{"actor": performer(&e.author)}]});
            match (region, side) {
                (Some(r), _) => p["bodySite"] = site(*r),
                (None, Some(s)) => p["bodySite"] = json!([{"text": s.word()}]),
                _ => {}
            }
            let mut note = Vec::new();
            if let Some(s) = at {
                note.push(json!({"text": s}));
            }
            if let Some(w) = worked {
                note.push(json!({"text": if *w { "Improved after procedure" } else { "No improvement after procedure" }}));
            }
            if !note.is_empty() {
                p["note"] = json!(note);
            }
            vec![(0, p)]
        }
        Body::Vitals { v } => observations(v)
            .into_iter()
            .map(|(n, mut o)| {
                o["resourceType"] = json!("Observation");
                o["status"] = json!(fin);
                o["category"] = vitals_category();
                o["effectiveDateTime"] = json!(when);
                (n, o)
            })
            .collect(),
        Body::Med { name, dose, unit, route: rt, .. } => {
            let sig = [dose.clone().map(|d| format!("{d} {}", unit.clone().unwrap_or_default()).trim().to_string()), rt.clone()].into_iter().flatten().collect::<Vec<_>>().join(" ");
            let mut d = json!({"text": sig});
            if let (Some(n), Some(u)) = (dose.as_ref().and_then(|d| d.parse::<f64>().ok()), unit) {
                d["dose"] = quantity(n, u, match u.as_str() { "mcg" => "ug", "units" => "[U]", "ml" => "mL", o => o });
            }
            if let Some(r) = rt {
                d["route"] = route(r);
            }
            if d["text"] == "" {
                d["text"] = json!("Dose not recorded");
            }
            let code = rxnorm(name);
            vec![(0, json!({"resourceType": "MedicationAdministration", "status": done, "medicationCodeableConcept": concept(name, code.map(|c| ("http://www.nlm.nih.gov/research/umls/rxnorm", c, name.as_str()))), "effectiveDateTime": when, "performer": [{"actor": performer(&e.author)}], "dosage": d}))]
        }
        Body::Fluid { blood, name, volume_ml, route: rt } => {
            let mut d = json!({"text": volume_ml.map_or("Volume not recorded".into(), |v| format!("{v} ml"))});
            if let Some(v) = volume_ml {
                d["dose"] = quantity(*v, "ml", "mL");
            }
            if let Some(r) = rt {
                d["route"] = route(r);
            }
            vec![(0, json!({"resourceType": "MedicationAdministration", "status": done, "category": {"text": if *blood { "Blood product" } else { "Fluid" }}, "medicationCodeableConcept": {"text": name}, "effectiveDateTime": when, "performer": [{"actor": performer(&e.author)}], "dosage": d}))]
        }
        Body::Note { text } => vec![(0, json!({"resourceType": "Observation", "status": fin, "code": {"text": "Casualty note"}, "valueString": text, "effectiveDateTime": when}))],
        Body::PhotoFinding { text, .. } => vec![(0, json!({"resourceType": "Observation", "status": fin, "code": {"text": "Photo description, confirmed by responder"}, "valueString": text, "effectiveDateTime": when}))],
        Body::Tbi { on: true } => vec![(0, json!({"resourceType": "Observation", "status": fin, "code": {"text": "Suspected moderate or severe TBI"}, "valueBoolean": true, "effectiveDateTime": when}))],
        Body::InjuryTime => vec![(0, json!({"resourceType": "Observation", "status": fin, "code": {"text": "Time of injury"}, "valueDateTime": when, "effectiveDateTime": when}))],
        _ => vec![],
    }
}

/// Upload order for a short contact window: who and how urgent, then what was done.
pub fn priority(b: &Body) -> u8 {
    match b {
        Body::Created { .. } | Body::Identity { .. } | Body::IdentityCleared | Body::Evac { .. } | Body::Mechanism { .. } | Body::Closed | Body::Handover { .. } | Body::Walk { .. } | Body::Chat { .. } | Body::Reopened | Body::Void { .. } | Body::Confirm { .. } | Body::Claim { .. } => 0,
        Body::Tq { .. } | Body::Proc { .. } | Body::Wound { .. } | Body::Burn { .. } | Body::InjuryTime | Body::Tbi { .. } => 1,
        Body::Med { .. } | Body::Fluid { .. } => 2,
        Body::Vitals { .. } => 3,
        Body::Note { .. } | Body::PhotoFinding { .. } | Body::StepClear { .. } => 4,
        Body::Photo { .. } => 5,
    }
}

/// One transaction: the casualty, plus the entries in `send`. `resend` holds entries the
/// server already has that have since been voided or confirmed.
pub fn bundle(events: &[Event], send: &[&str], resend: &[&str], ctx: &Ctx) -> Value {
    let card = Card::build(events);
    let dead = voided(events);
    let ok = confirmed_later(events);
    let (pid, eid) = (patient_id(&card.casualty), encounter_id(&card.casualty));
    let mut out = Out { entries: Vec::new() };
    out.add(&pid, patient(&card), true, ctx);
    let start = card.injury_time.unwrap_or(card.created).min(card.created);
    out.add(&eid, encounter(&card, start), true, ctx);

    let me = |id: &str| json!({"reference": urn(id)});
    if let Some(a) = &card.identity.allergies {
        let nk = a == "NKDA";
        let id = derived(&card.casualty, 0xA3);
        let code = if nk { sct("NKDA", Some(("409137002", "No known drug allergy"))) } else { json!({"text": a}) };
        out.add(&id, json!({"resourceType": "AllergyIntolerance", "clinicalStatus": {"coding": [{"system": "http://terminology.hl7.org/CodeSystem/allergyintolerance-clinical", "code": "active"}]}, "code": code, "patient": me(&pid)}), true, ctx);
    }
    for (n, v, code, value) in [
        (0xA4, card.identity.blood.is_some(), ("882-1", "ABO and Rh group [Type] in Blood"), json!({"valueCodeableConcept": {"text": card.identity.blood}})),
        (0xA5, card.identity.weight_lb.is_some(), ("29463-7", "Body weight"), json!({"valueQuantity": quantity(card.identity.weight_lb.unwrap_or(0), "lb", "[lb_av]")})),
        (0xA6, !card.burns.is_empty(), ("", "Burn area, percent of body surface, nearest 10"), json!({"valueQuantity": quantity(card.burn().1, "%", "%")})),
    ] {
        if v {
            let mut o = json!({"resourceType": "Observation", "status": "final", "subject": me(&pid), "encounter": me(&eid), "effectiveDateTime": instant(card.created)});
            o["code"] = concept(code.1, (!code.0.is_empty()).then_some((LOINC, code.0, code.1)));
            for (k, x) in value.as_object().unwrap() {
                o[k] = x.clone();
            }
            out.add(&derived(&card.casualty, n), o, true, ctx);
        }
    }

    for e in events {
        let again = resend.contains(&e.id.as_str());
        if !again && !send.contains(&e.id.as_str()) {
            continue;
        }
        let is_dead = dead.contains(e.id.as_str());
        let confirmed = e.confirmed || ok.contains(e.id.as_str());
        // A photo guess stays here until a person accepts it. An entry voided before it was
        // ever sent has nothing to correct.
        if (!confirmed && e.method != Method::Voice && !again) || (is_dead && !again) {
            continue;
        }
        let mut targets = Vec::new();
        for (n, mut r) in map_event(e, is_dead, confirmed) {
            let id = derived(&e.id, n);
            let kind = r["resourceType"].as_str().unwrap_or("").to_string();
            r["subject"] = me(&pid);
            r[if kind == "MedicationAdministration" { "context" } else { "encounter" }] = me(&eid);
            if kind == "Observation" {
                r["performer"] = json!([performer(&e.author)]);
                r["issued"] = json!(instant(e.recorded));
            }
            out.add(&id, r, again, ctx);
            targets.push(me(&id));
        }
        if matches!(e.method, Method::Voice | Method::Photo) && !targets.is_empty() {
            let id = derived(&e.id, 0x80);
            let how = if e.method == Method::Voice { "dictation" } else { "photo" };
            let mut p = json!({
                "resourceType": "Provenance", "target": targets, "recorded": instant(e.recorded),
                "activity": {"text": format!("Entered by {how}, {}", if confirmed { "confirmed by responder" } else { "unconfirmed" })},
                "agent": [{"who": performer(&e.author)}, {"type": {"text": "Device"}, "who": {"display": ctx.device}}],
            });
            if !ctx.security.is_empty() {
                p["meta"]["security"] = json!(ctx.security);
            }
            // Provenance has no identifier in R4, so its ID is what makes a resend safe.
            let req = if ctx.server_assigns_ids {
                json!({"method": "POST", "url": "Provenance"})
            } else {
                p["id"] = json!(id);
                json!({"method": "PUT", "url": format!("Provenance/{id}")})
            };
            out.entries.push(json!({"fullUrl": urn(&id), "resource": p, "request": req}));
        }
    }

    let sections: Vec<Value> = crate::handoff::mist(&card, None)
        .into_iter()
        .chain((!card.notes.is_empty()).then(|| ("Notes", card.notes.iter().map(|n| n.2.clone()).collect::<Vec<_>>().join(". "))))
        .map(|(t, v)| json!({"title": t, "text": {"status": "generated", "div": format!("<div xmlns=\"http://www.w3.org/1999/xhtml\">{}</div>", escape(&v))}}))
        .collect();
    out.add(
        &derived(&card.casualty, 0xA7),
        json!({"resourceType": "Composition", "status": "preliminary", "type": concept("TCCC card (DD Form 1380)", Some((LOINC, "60591-5", "Patient summary Document"))), "title": "TCCC card (DD Form 1380)", "date": instant(card.last_activity), "subject": me(&pid), "encounter": me(&eid), "author": [card.first_responder.as_ref().map_or(json!({"display": "Unknown responder"}), performer)], "section": sections}),
        true,
        ctx,
    );
    out.add(&log_id(&card.casualty, &ctx.device), log_document(events, &card, ctx), true, ctx);
    json!({"resourceType": "Bundle", "type": "transaction", "entry": out.entries})
}

pub fn escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// Each device keeps its own log document, so two devices can never overwrite each other.
pub fn log_id(casualty: &str, device: &str) -> String {
    format!("{casualty}.log.{device}")
}

/// What may leave the phone: everything except what the AI saw or read and nobody has accepted.
pub fn shareable(events: &[Event]) -> Vec<&Event> {
    let ok = confirmed_later(events);
    events.iter().filter(|e| e.confirmed || !matches!(e.method, Method::Photo | Method::Ai) || ok.contains(e.id.as_str())).collect()
}

/// The exact entry list, so another TacCare device can continue the same casualty with
/// nothing lost. Other systems can ignore it.
fn log_document(events: &[Event], card: &Card, ctx: &Ctx) -> Value {
    let data = base64::engine::general_purpose::STANDARD.encode(serde_json::to_vec(&shareable(events)).unwrap_or_default());
    json!({
        "resourceType": "DocumentReference", "status": "current",
        "type": {"coding": [{"system": SYS, "code": LOG_TYPE}], "text": "TacCare entry log"},
        "subject": {"reference": urn(&patient_id(&card.casualty))}, "date": instant(card.last_activity),
        "description": format!("Casualty {} entries from {}", card.number, ctx.device),
        "content": [{"attachment": {"contentType": "application/json", "data": data}}],
        "context": {"encounter": [{"reference": urn(&encounter_id(&card.casualty))}]},
    })
}

pub fn read_log(doc: &Value) -> Option<Vec<Event>> {
    if !doc["type"]["coding"].as_array()?.iter().any(|c| c["code"] == LOG_TYPE) {
        return None;
    }
    let raw = base64::engine::general_purpose::STANDARD.decode(doc["content"][0]["attachment"]["data"].as_str()?).ok()?;
    serde_json::from_slice(&raw).ok()
}

pub fn photo_document(casualty: &str, photo: &str, at: Ms, jpeg: &[u8], patient_ref: &str, encounter_ref: &str, ctx: &Ctx) -> Value {
    let mut d = json!({
        "resourceType": "DocumentReference", "status": "current", "identifier": ident(&format!("{casualty}.photo.{photo}")),
        "type": {"coding": [{"system": LOINC, "code": "72170-4", "display": "Photographic Image"}], "text": "Casualty photo"},
        "subject": {"reference": patient_ref}, "date": instant(at),
        "content": [{"attachment": {"contentType": "image/jpeg", "data": base64::engine::general_purpose::STANDARD.encode(jpeg), "creation": instant(at)}}],
        "context": {"encounter": [{"reference": encounter_ref}]},
    });
    if !ctx.security.is_empty() {
        d["meta"]["security"] = json!(ctx.security);
    }
    d
}

/// The photo in a document made by `photo_document`: its id, when, and the picture.
pub fn read_photo(casualty: &str, d: &Value) -> Option<(String, Ms, Vec<u8>)> {
    let id = d["identifier"][0]["value"].as_str()?.strip_prefix(casualty)?.strip_prefix(".photo.")?;
    let jpeg = base64::engine::general_purpose::STANDARD.decode(d["content"][0]["attachment"]["data"].as_str()?).ok()?;
    Some((id.to_string(), parse_time(&d["date"]).unwrap_or(0), jpeg))
}

/// Read a patient's record from any FHIR server into TacCare entries. Anything that has no
/// matching field is kept as a note, in the sender's words.
pub fn import(resources: &[Value]) -> Vec<(Ms, Body)> {
    let mut out = Vec::new();
    let text = |c: &Value| c["text"].as_str().or(c["coding"][0]["display"].as_str()).map(str::to_string);
    let mut id = Identity::default();
    let mut first = Ms::MAX;
    for r in resources {
        let wrong = r["status"] == "entered-in-error" || r["verificationStatus"]["coding"][0]["code"] == "entered-in-error";
        if wrong {
            continue;
        }
        let at = ["effectiveDateTime", "performedDateTime", "recordedDate", "onsetDateTime", "date", "issued"].iter().find_map(|k| parse_time(&r[*k])).or_else(|| parse_time(&r["performedPeriod"]["start"])).or_else(|| parse_time(&r["effectivePeriod"]["start"])).unwrap_or(0);
        if at > 0 {
            first = first.min(at);
        }
        match r["resourceType"].as_str().unwrap_or("") {
            "Patient" => {
                let up = |v: &Value| v.as_str().map(str::to_uppercase);
                id.last = up(&r["name"][0]["family"]);
                id.first = up(&r["name"][0]["given"][0]);
                id.mi = up(&r["name"][0]["given"][1]);
                id.rank = r["name"][0]["prefix"][0].as_str().map(str::to_string);
                id.sex = match r["gender"].as_str() {
                    Some("male") => Some("M".into()),
                    Some("female") => Some("F".into()),
                    _ => None,
                };
                id.dod_id = r["identifier"].as_array().into_iter().flatten().find(|i| i["system"] == DOD_ID).and_then(|i| i["value"].as_str()).map(str::to_string);
                for e in r["extension"].as_array().into_iter().flatten() {
                    match e["url"].as_str().and_then(|u| u.rsplit('/').next()) {
                        Some("service") => id.service = e["valueString"].as_str().map(str::to_string),
                        Some("unit") => id.unit = e["valueString"].as_str().map(str::to_string),
                        _ => {}
                    }
                }
            }
            "AllergyIntolerance" => {
                if let Some(t) = text(&r["code"]) {
                    let none = r["code"]["coding"].as_array().into_iter().flatten().any(|c| c["code"] == "409137002" || c["code"] == "716186003");
                    let t = if none { "NKDA".to_string() } else { t };
                    id.allergies = Some(match id.allergies.take() {
                        Some(a) if a != "NKDA" && a != t => format!("{a}; {t}"),
                        _ => t,
                    });
                }
            }
            "Observation" => {
                let code = |c: &Value| c["coding"].as_array().into_iter().flatten().filter(|c| c["system"] == LOINC).filter_map(|c| c["code"].as_str().map(str::to_string)).collect::<Vec<_>>();
                let num = |v: &Value| v["valueQuantity"]["value"].as_f64().map(|f| f.round().clamp(0.0, 999.0) as u16);
                let mut v = Vitals::default();
                let codes = code(&r["code"]);
                let is = |c: &str| codes.iter().any(|x| x == c);
                if is("8867-4") {
                    v.pulse = num(r);
                } else if is("9279-1") {
                    v.resp = num(r);
                } else if is("2708-6") || is("59408-5") {
                    v.spo2 = num(r);
                } else if is("19889-5") {
                    v.etco2 = num(r);
                } else if is("72514-3") {
                    v.pain = num(r).map(|n| n.min(10) as u8);
                } else if is("882-1") {
                    id.blood = text(&r["valueCodeableConcept"]);
                } else if is("67775-7") {
                    v.avpu = text(&r["valueCodeableConcept"]).and_then(|t| Avpu::ALL.into_iter().find(|a| t.starts_with(a.letter())));
                }
                for c in r["component"].as_array().into_iter().flatten() {
                    let k = code(&c["code"]);
                    if k.iter().any(|x| x == "8480-6") {
                        v.sys = num(c);
                    } else if k.iter().any(|x| x == "8462-4") {
                        v.dia = num(c);
                    }
                }
                if !v.is_empty() {
                    out.push((at, Body::Vitals { v }));
                } else if let (Some(n), Some(t)) = (text(&r["code"]), r["valueString"].as_str()) {
                    out.push((at, Body::Note { text: format!("{n}: {t}") }));
                }
            }
            "MedicationAdministration" => {
                if let Some(name) = text(&r["medicationCodeableConcept"]) {
                    let d = &r["dosage"];
                    out.push((at, Body::Med { class: MedClass::Other, name, dose: d["dose"]["value"].as_f64().map(|v| v.to_string()).or(d["text"].as_str().map(str::to_string)), unit: d["dose"]["unit"].as_str().map(str::to_string), route: text(&d["route"]) }));
                }
            }
            k @ ("Condition" | "Procedure") => {
                if let Some(t) = text(&r["code"]) {
                    let s = text(&r["bodySite"][0]).map(|s| format!(", {s}")).unwrap_or_default();
                    out.push((at, Body::Note { text: format!("{k}: {t}{s}") }));
                }
            }
            _ => {}
        }
    }
    if !id.is_empty() {
        out.insert(0, (if first == Ms::MAX { 0 } else { first }, Body::Identity { id }));
    }
    out
}
