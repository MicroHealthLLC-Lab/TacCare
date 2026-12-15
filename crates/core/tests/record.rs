use taccare_core::body::{Limb, Region, View};
use taccare_core::timers::*;
use taccare_core::*;

const T0: Ms = 1_781_531_520_000; // 2026-06-15 13:52 UTC
const MIN: Ms = 60_000;

fn ev(n: u8, at: Ms, body: Body) -> Event {
    Event { id: format!("00000000-0000-4000-8000-0000000000{n:02x}"), casualty: "00000000-0000-4000-8000-00000000c001".into(), at, recorded: at + 1000, author: Author { id: "m1".into(), name: "TEST MEDIC".into(), role: "Medic".into(), verified: true }, device: "dev1".into(), method: Method::Tap, confirmed: true, check: None, body }
}
fn sample() -> Vec<Event> {
    vec![
        ev(1, T0, Body::Created { number: 1 }),
        ev(2, T0, Body::Tq { limb: Limb::RLeg, action: TqAction::Applied, kind: Some("CAT".into()) }),
        ev(3, T0 + MIN, Body::Mechanism { value: Mechanism::Gsw, on: true, text: None }),
        ev(4, T0 + MIN, Body::Wound { region: Region::RThigh, view: View::Front, mechanism: Some(Mechanism::Gsw), kind: Some("Gunshot wound".into()) }),
        ev(5, T0 - 3 * MIN, Body::InjuryTime),
        ev(6, T0 + 5 * MIN, Body::Vitals { v: Vitals { pulse: Some(120), sys: Some(90), dia: Some(60), avpu: Some(Avpu::V), ..Default::default() } }),
        ev(7, T0 + 8 * MIN, Body::Med { class: MedClass::Analgesic, name: "Ketamine".into(), dose: Some("50".into()), unit: Some("mg".into()), route: Some("IN".into()) }),
        ev(8, T0 + 9 * MIN, Body::Identity { id: Identity { last: Some("TEST-ADAMS".into()), first: Some("JORDAN".into()), last4: Some("0417".into()), dod_id: Some("9999900001".into()), allergies: Some("NKDA".into()), ..Default::default() } }),
    ]
}

#[test]
fn the_card_is_a_view_of_the_entries_and_undo_removes_one() {
    let mut e = sample();
    let c = Card::build(&e);
    assert_eq!(c.tqs[&Limb::RLeg].applied, T0);
    assert_eq!(c.identity.battle_roster().as_deref(), Some("JT0417"));
    assert_eq!(c.step_state(Step::M), 2);
    assert_eq!(c.step_state(Step::A), 0);
    e.push(ev(9, T0 + 10 * MIN, Body::Void { target: e[1].id.clone() }));
    assert!(Card::build(&e).tqs.is_empty());
    // Order of arrival must not matter: records merge from several devices.
    e.reverse();
    assert!(Card::build(&e).tqs.is_empty());
}

#[test]
fn limb_time_counts_from_the_first_application() {
    let mut e = sample();
    e.push(ev(9, T0 + 20 * MIN, Body::Tq { limb: Limb::RLeg, action: TqAction::Applied, kind: None }));
    assert_eq!(Card::build(&e).tqs[&Limb::RLeg].applied, T0);
    e.push(ev(10, T0 + 40 * MIN, Body::Tq { limb: Limb::RLeg, action: TqAction::Converted, kind: None }));
    let c = Card::build(&e);
    assert!(!c.tqs[&Limb::RLeg].on() && c.oldest_tq().is_none());
    e.push(ev(11, T0 + 60 * MIN, Body::Tq { limb: Limb::RLeg, action: TqAction::Applied, kind: None }));
    assert_eq!(Card::build(&e).tqs[&Limb::RLeg].applied, T0 + 60 * MIN);
}

#[test]
fn reminders() {
    let c = Card::build(&sample());
    let at = |m: i64| chips(&c, T0 + m * MIN);
    let get = |v: &[Chip], k: &str| v.iter().find(|c| c.key == k).cloned();
    assert_eq!(get(&at(14), "tq").unwrap().text, "TQ R Leg 0:14");
    assert_eq!(get(&at(14), "tq").unwrap().level, Level::Info);
    assert_eq!(get(&at(121), "tq").unwrap().level, Level::Due);
    assert_eq!(get(&at(361), "tq").unwrap().level, Level::Late);
    assert_eq!(get(&at(27), "txa").unwrap().text, "TXA window 2:30");
    assert_eq!(get(&at(200), "txa").unwrap().text, "TXA window closed");
    assert!(get(&at(14), "avpu").is_none(), "AVPU was charted before ketamine");
    assert_eq!(clock(T0, None), "1352Z");
    assert_eq!(clock(T0, Some(-240)), "0952L");
    assert_eq!(form_date(T0, None), "15-JUN-26");
    assert_eq!(resolve_hhmm(1350, T0, 0), T0 - 2 * MIN);
    assert_eq!(resolve_hhmm(2350, T0, 0), T0 - 14 * 60 * MIN - 2 * MIN);
}

#[test]
fn fhir_bundle_is_repeatable_and_complete() {
    use taccare_core::fhir::*;
    let e = sample();
    let ids: Vec<&str> = e.iter().map(|e| e.id.as_str()).collect();
    let ctx = Ctx { device: "dev1".into(), ..Default::default() };
    let b = bundle(&e, &ids, &[], &ctx);
    assert_eq!(b, bundle(&e, &ids, &[], &ctx), "a resend must be identical");
    let entries = b["entry"].as_array().unwrap();
    let mut urls: Vec<&str> = entries.iter().map(|x| x["fullUrl"].as_str().unwrap()).collect();
    let n = urls.len();
    urls.sort();
    urls.dedup();
    assert_eq!(n, urls.len());
    let kinds: Vec<&str> = entries.iter().map(|x| x["resource"]["resourceType"].as_str().unwrap()).collect();
    for k in ["Patient", "Encounter", "Procedure", "Condition", "Observation", "MedicationAdministration", "AllergyIntolerance", "Composition", "DocumentReference"] {
        assert!(kinds.contains(&k), "{k} missing");
    }
    let log = entries.iter().find_map(|x| read_log(&x["resource"])).unwrap();
    assert_eq!(log, e);
    let res: Vec<_> = entries.iter().map(|x| x["resource"].clone()).collect();
    let back = import(&res);
    assert!(back.iter().any(|(_, b)| matches!(b, Body::Vitals { v } if v.pulse == Some(120))));
    assert!(matches!(&back[0].1, Body::Identity { id } if id.dod_id.as_deref() == Some("9999900001") && id.allergies.as_deref() == Some("NKDA")));
}

#[test]
fn fhir_marks_unconfirmed_speech_holds_photo_guesses_and_corrects_voids() {
    use taccare_core::fhir::*;
    let mut e = sample();
    e[6].method = Method::Voice;
    e[6].confirmed = false;
    let ctx = Ctx { device: "dev1".into(), ..Default::default() };
    let has = |b: &serde_json::Value, k: &str| b["entry"].as_array().unwrap().iter().filter(|x| x["resource"]["resourceType"] == k).count();
    let ids: Vec<String> = e.iter().map(|e| e.id.clone()).collect();
    let all: Vec<&str> = ids.iter().map(String::as_str).collect();
    let med = |b: &serde_json::Value| b["entry"].as_array().unwrap().iter().find(|x| x["resource"]["resourceType"] == "MedicationAdministration").map(|x| x["resource"]["status"].clone());
    assert_eq!(med(&bundle(&e, &all, &[], &ctx)).unwrap(), "unknown");
    e[6].method = Method::Photo;
    assert_eq!(med(&bundle(&e, &all, &[], &ctx)), None);
    e[6].method = Method::Voice;
    e.push(ev(9, T0 + 9 * MIN, Body::Confirm { target: ids[6].clone() }));
    let b = bundle(&e, &all, &[], &ctx);
    assert_eq!((med(&b).unwrap(), has(&b, "Provenance")), ("completed".into(), 1));
    e.push(ev(10, T0 + 10 * MIN, Body::Void { target: ids[1].clone() }));
    let b = bundle(&e, &[], &[ids[1].as_str()], &ctx);
    let p = b["entry"].as_array().unwrap().iter().find(|x| x["resource"]["resourceType"] == "Procedure").unwrap();
    assert_eq!(p["resource"]["status"], "entered-in-error");
    assert_eq!(p["request"]["method"], "PUT");
}

#[test]
fn qr_handoff_round_trip_in_any_order() {
    use taccare_core::handoff::*;
    let e = sample();
    let frames = pack(&e);
    assert!(frames.len() <= 6, "{} frames", frames.len());
    let mut r = Receiver::default();
    assert!(r.add("https://example.com").is_none() && r.finish().is_none());
    for f in frames.iter().rev() {
        assert!(qr(f).is_some());
        r.add(f).unwrap();
    }
    assert_eq!(r.finish().unwrap(), e);
    let m = mist(&Card::build(&e), None);
    assert_eq!(m[0].1, "GSW, at 1349Z");
    assert!(m[3].1.starts_with("TQ right leg 1352Z"));
}

#[test]
fn pdf_has_every_entry() {
    let mut e = sample();
    let short = taccare_core::pdf::dd1380(&Card::build(&e), &e, Some(-240), Some("1234"));
    assert!(short.starts_with(b"%PDF-1.5") && short.ends_with(b"%%EOF\n"));
    let pages = |b: &[u8]| String::from_utf8_lossy(b).matches("/Type /Page ").count();
    assert_eq!(pages(&short), 2, "a normal card fits on front and back");
    for k in 0..7u8 {
        e.push(ev(20 + k, T0 + (20 + k as i64) * MIN, Body::Vitals { v: Vitals { pulse: Some(100 + k as u16), ..Default::default() } }));
    }
    e.push(ev(40, T0 + 30 * MIN, Body::Note { text: "Suspected (pelvic) fracture \\ binder on, caf\u{e9}".into() }));
    e.push(ev(41, T0 + 31 * MIN, Body::Proc { proc: Proc::NeedleD, region: Some(Region::RChest), side: Some(taccare_core::body::Side::R), kind: None, site: None, worked: Some(true) }));
    e.push(ev(42, T0 + 31 * MIN, Body::Burn { region: Region::LForearm, view: View::Back }));
    e.push(ev(43, T0 + 32 * MIN, Body::Fluid { blood: true, name: "Whole blood".into(), volume_ml: Some(500), route: Some("IV".into()) }));
    let long = taccare_core::pdf::dd1380(&Card::build(&e), &e, Some(-240), None);
    assert_eq!(pages(&long), 3, "what does not fit goes on a continuation page");
    if let Ok(d) = std::env::var("PDF_OUT") {
        std::fs::write(d, long).unwrap();
    }
}
