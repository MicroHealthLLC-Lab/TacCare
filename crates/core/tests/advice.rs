//! The written care and evacuation rules, one casualty at a time.
use taccare_core::advice::*;
use taccare_core::body::{Limb, Region, Side, View};
use taccare_core::*;

const M: i64 = 60_000;
/// Entries given as (minutes ago, what).
fn card(v: Vec<(i64, Body)>) -> (Card, i64) {
    let now = 1_000 * M;
    let ev: Vec<Event> = v.into_iter().enumerate().map(|(i, (ago, body))| Event { id: format!("{i}"), casualty: "c".into(), at: now - ago * M, recorded: now - ago * M, author: Author::default(), device: String::new(), method: Method::Tap, confirmed: true, check: None, body }).collect();
    (Card::build(&ev), now)
}
fn note(t: &str) -> Body { Body::Note { text: t.into() } }
fn wound(r: Region, k: &str) -> Body { Body::Wound { region: r, view: View::Front, mechanism: None, kind: Some(k.into()) } }
fn tq(l: Limb) -> Body { Body::Tq { limb: l, action: TqAction::Applied, kind: None } }
fn p(p: Proc) -> Body { Body::Proc { proc: p, region: None, side: Some(Side::L), kind: None, site: None, worked: None } }
fn mech(m: Mechanism) -> Body { Body::Mechanism { value: m, on: true, text: None } }
fn v(f: impl FnOnce(&mut Vitals)) -> Body { let mut v = Vitals::default(); f(&mut v); Body::Vitals { v } }
fn mind(a: Avpu) -> Body { v(|x| x.avpu = Some(a)) }
fn med(c: MedClass, n: &str, d: &str, u: &str, r: &str) -> Body { Body::Med { class: c, name: n.into(), dose: Some(d.into()), unit: Some(u.into()), route: Some(r.into()) } }
fn allergy(a: &str) -> Body { Body::Identity { id: Identity { allergies: Some(a.into()), ..Default::default() } } }
fn keys(b: &[(i64, Body)], role: &str) -> Vec<String> { let (c, n) = card(b.to_vec()); next(&c, role, n).into_iter().map(|a| a.key).collect() }
fn one(b: &[(i64, Body)], role: &str, key: &str) -> Advice { let (c, n) = card(b.to_vec()); let l = next(&c, role, n); l.iter().find(|a| a.key == key).cloned().unwrap_or_else(|| panic!("{key} not in {:?}", l.iter().map(|a| &a.key).collect::<Vec<_>>())) }

#[test]
fn an_empty_card_gets_no_advice() {
    assert!(keys(&[], "medic").is_empty());
    assert!(keys(&[(1, Body::Created { number: 1 })], "medic").is_empty());
}

#[test]
fn each_finding_leads_to_its_step_and_stops_when_it_is_done() {
    let c = Region::LChest;
    // What is on the card, what must be suggested, what entry makes it go away.
    let t: Vec<(Vec<(i64, Body)>, &str, Body)> = vec![
        (vec![(5, note("Bleeding not controlled"))], "bleed", note("Bleeding stopped")),
        (vec![(5, note("leg is gone below the knee"))], "amp", tq(Limb::LLeg)),
        (vec![(5, note("gurgling"))], "airway", note("Airway clear")),
        (vec![(5, mind(Avpu::U))], "roll", p(Proc::AirwayPosition)),
        (vec![(5, wound(c, "Gunshot wound"))], "seal", p(Proc::ChestSeal)),
        (vec![(5, wound(c, "Gunshot wound")), (4, p(Proc::ChestSeal)), (3, note("struggling to breathe"))], "needle", p(Proc::NeedleD)),
        (vec![(5, v(|x| x.spo2 = Some(86)))], "oxygen", v(|x| x.spo2 = Some(96))),
        (vec![(5, note("Radial pulse weak"))], "shock", note("Radial pulse strong")),
        (vec![(5, note("Radial pulse weak"))], "iv", p(Proc::IoAccess)),
        (vec![(30, Body::InjuryTime), (5, tq(Limb::LLeg))], "txa", med(MedClass::Other, "TXA", "2", "g", "IV")),
        (vec![(5, tq(Limb::LLeg))], "injured", Body::InjuryTime),
        (vec![(5, Body::Fluid { blood: true, name: "Cold LTOWB".into(), volume_ml: Some(500), route: None })], "calcium", med(MedClass::Other, "Calcium gluconate 10%", "30", "ml", "IV")),
        (vec![(5, mech(Mechanism::Ied)), (4, note("pelvis hurts"))], "binder", p(Proc::PelvicBinder)),
        (vec![(10, tq(Limb::LLeg))], "tqLLegr", Body::Tq { limb: Limb::LLeg, action: TqAction::Reassessed, kind: None }),
        (vec![(45, tq(Limb::LLeg))], "tqLLegc", Body::Tq { limb: Limb::LLeg, action: TqAction::Converted, kind: None }),
        (vec![(10, tq(Limb::LLeg))], "warm", p(Proc::Hypothermia)),
        (vec![(20, Body::InjuryTime), (5, note("hit his head, not following commands"))], "tbi", Body::Tbi { on: true }),
        (vec![(5, note("blown pupil"))], "herniation", med(MedClass::Other, "Hypertonic saline 3%", "250", "ml", "IV")),
        (vec![(20, Body::Tbi { on: true }), (15, mind(Avpu::A))], "neuro", mind(Avpu::A)),
        (vec![(5, v(|x| { x.pain = Some(3); x.avpu = Some(Avpu::A) }))], "pills", note("Pill pack taken")),
        (vec![(5, note("Pill pack taken")), (4, v(|x| { x.pain = Some(8); x.avpu = Some(Avpu::A) }))], "ketamine", med(MedClass::Analgesic, "Ketamine", "50", "mg", "IN")),
        (vec![(5, med(MedClass::Analgesic, "Ketamine", "50", "mg", "IN"))], "disarm", p(Proc::Disarmed)),
        (vec![(5, wound(Region::LThigh, "Gunshot wound"))], "abx", med(MedClass::Antibiotic, "Cefadroxil", "1", "g", "PO")),
        (vec![(5, wound(Region::Abdomen, "Evisceration"))], "gut", p(Proc::EviscerationCover)),
        (vec![(5, note("fragment in the eye"))], "eye", p(Proc::EyeShield)),
        (vec![(5, note("broken leg"))], "splint", p(Proc::Splint)),
        (vec![(5, wound(Region::LThigh, "Gunshot wound"))], "dress", p(Proc::DressingPressure)),
        (vec![(5, wound(Region::LThigh, "Gunshot wound"))], "allergy", allergy("NKDA")),
        (vec![(5, wound(Region::LThigh, "Gunshot wound"))], "mind", mind(Avpu::A)),
    ];
    for (mut on, key, done) in t {
        assert!(keys(&on, "physician").contains(&key.to_string()), "{key} missing: {:?}", keys(&on, "physician"));
        on.push((0, done));
        assert!(!keys(&on, "physician").contains(&key.to_string()), "{key} should be gone");
    }
}

#[test]
fn the_most_urgent_comes_first() {
    let b = [(20, mech(Mechanism::Gsw)), (19, wound(Region::RChest, "Gunshot wound")), (18, wound(Region::LThigh, "Gunshot wound")), (5, note("Bleeding not controlled")), (4, note("gurgling"))];
    let k = keys(&b, "medic");
    assert_eq!(&k[..3], ["bleed", "airway", "seal"], "{k:?}");
}

#[test]
fn nobody_is_told_to_do_more_than_they_were_trained_for() {
    let b = [(40, Body::InjuryTime), (39, mech(Mechanism::Ied)), (38, wound(Region::LChest, "Fragment wound")), (37, tq(Limb::LLeg)), (5, note("Radial pulse weak")), (4, note("struggling to breathe")), (3, note("blown pupil"))];
    for (role, medic) in [("asm", vec!["seal", "needle", "shock", "txa", "binder", "herniation"]), ("cls", vec!["shock", "txa", "binder", "herniation"]), ("medic", vec!["herniation"]), ("physician", vec![])] {
        let (c, n) = card(b.to_vec());
        let got: Vec<String> = next(&c, role, n).into_iter().filter(|a| a.medic).map(|a| { assert_eq!(a.go, Go::Nothing); assert!(!a.title.is_empty()); a.key }).filter(|k| k != "abx").collect();
        let mut got = got; got.sort(); let mut medic = medic; medic.sort();
        assert_eq!(got, medic, "{role}");
    }
    assert!(!keys(&b, "asm").contains(&"iv".to_string()), "an IV is not mentioned to someone who cannot place one");
}

#[test]
fn drugs_respect_allergies_the_belly_and_the_clock() {
    let gsw = (9, wound(Region::LThigh, "Gunshot wound"));
    let a = one(&[gsw.clone(), (5, allergy("Penicillin"))], "medic", "abx");
    assert!(a.medic && a.go == Go::Nothing && a.why.contains("Penicillin"));
    // Guts out, shock or drowsy: nothing by mouth.
    for x in [note("Guts showing"), note("Radial pulse weak"), mind(Avpu::V), note("Vomiting")] {
        let a = one(&[gsw.clone(), (5, x.clone())], "medic", "abx");
        assert!(a.title.starts_with("Ceftriaxone"), "{x:?}");
        assert!(!keys(&[gsw.clone(), (5, v(|v| v.pain = Some(5))), (4, x)], "medic").contains(&"pills".to_string()));
    }
    let hurt = |t| vec![(t, Body::InjuryTime), (5, tq(Limb::RArm))];
    assert!(keys(&hurt(170), "medic").contains(&"txa".to_string()));
    assert!(!keys(&hurt(185), "medic").contains(&"txa".to_string()), "never after 3 hours");
    let ket = |t| vec![(60, note("Pill pack taken")), (t, med(MedClass::Analgesic, "Ketamine", "50", "mg", "IN")), (1, v(|x| { x.pain = Some(8); x.avpu = Some(Avpu::A) }))];
    assert!(!keys(&ket(20), "medic").contains(&"ketamine".to_string()), "not before 30 minutes");
    assert!(keys(&ket(31), "medic").contains(&"ketamine".to_string()));
    assert!(keys(&[(5, note("Pill pack taken")), (4, v(|x| x.pain = Some(8)))], "medic").contains(&"avpu".to_string()), "AVPU before ketamine");
}

#[test]
fn a_tourniquet_is_never_changed_at_the_wrong_time() {
    let b = |m: i64, x: Vec<Body>| { let mut v = vec![(m, tq(Limb::LLeg))]; v.extend(x.into_iter().map(|b| (1, b))); v };
    assert!(keys(&b(60, vec![]), "medic").contains(&"tqLLegc".into()));
    for x in [note("Radial pulse weak"), note("Amputation, full or partial"), note("Bleeding not controlled")] {
        assert!(!keys(&b(60, vec![x]), "medic").contains(&"tqLLegc".into()));
    }
    assert!(one(&b(60, vec![]), "cls", "tqLLegc").medic);
    assert!(keys(&b(130, vec![]), "cls").contains(&"tqLLeg2".into()) && !keys(&b(130, vec![]), "cls").contains(&"tqLLegc".into()));
    assert!(keys(&b(361, vec![]), "physician").contains(&"tqLLeg6".into()) && !keys(&b(361, vec![]), "physician").contains(&"tqLLegc".into()));
}

#[test]
fn the_needle_is_asked_about_again_only_if_it_did_not_help() {
    let mut b = vec![(20, wound(Region::LChest, "Gunshot wound")), (19, p(Proc::ChestSeal)), (10, v(|x| x.spo2 = Some(84))), (8, p(Proc::NeedleD))];
    assert!(!keys(&b, "medic").iter().any(|k| k.starts_with("needle")), "no new reading yet");
    b.push((5, v(|x| x.spo2 = Some(85))));
    assert!(keys(&b, "medic").contains(&"needle2".into()));
    b.push((2, v(|x| x.spo2 = Some(95))));
    assert!(!keys(&b, "medic").iter().any(|k| k.starts_with("needle")));
}

#[test]
fn no_signs_of_life() {
    let b = [(5, mech(Mechanism::Ied)), (4, note("No breathing, no pulse, no response"))];
    assert_eq!(keys(&b, "medic"), ["arrest", "cpr"]);
    let mut b = b.to_vec();
    b.push((1, note("Pulse or breathing came back after needle decompression")));
    assert!(!keys(&b, "medic").contains(&"cpr".into()));
}

#[test]
fn the_category_follows_the_card() {
    let a = |x: Vec<(i64, Body)>| category(&card(x).0);
    let ok = |x: Vec<(i64, Body)>| a(x).map(|k| k.value);
    let well = || vec![(9, mind(Avpu::A)), (9, v(|x| x.pulse = Some(84)))];
    let with = |b: Vec<Body>| { let mut v = well(); v.extend(b.into_iter().map(|b| (5, b))); v };
    use Evac::*;
    for (b, want) in [
        (vec![note("Radial pulse weak")], Urgent), (vec![wound(Region::Abdomen, "Gunshot wound")], Urgent), (vec![note("Airway not clear")], Urgent), (vec![p(Proc::Cric)], Urgent), (vec![p(Proc::NeedleD)], Urgent), (vec![p(Proc::TqJunctional)], Urgent),
        (vec![note("Bleeding not controlled"), tq(Limb::LLeg)], Urgent), (vec![Body::Tbi { on: true }], Urgent), (vec![v(|x| x.spo2 = Some(87))], Urgent), (vec![v(|x| x.sys = Some(84))], Urgent), (vec![note("Amputation, full or partial"), tq(Limb::LLeg)], Urgent), (vec![note("soot in his mouth")], Urgent), (vec![wound(Region::Neck, "Laceration")], Urgent),
        (vec![tq(Limb::LLeg)], Priority), (vec![note("broken leg")], Priority), (vec![note("fragment in the eye")], Priority), (vec![p(Proc::WoundPacking), wound(Region::LThigh, "Laceration")], Priority), (vec![wound(Region::RChest, "Blunt injury")], Priority),
        (vec![wound(Region::LHand, "Laceration")], Routine), (vec![Body::Burn { region: Region::LHand, view: View::Front }], Routine),
    ] {
        assert_eq!(ok(with(b.clone())), Ok(want), "{b:?}");
    }
    // Both legs and the whole front: well over 20%.
    let burn: Vec<Body> = [Region::RThigh, Region::LThigh, Region::RLowerLeg, Region::LLowerLeg, Region::Abdomen, Region::LChest].into_iter().map(|region| Body::Burn { region, view: View::Front }).collect();
    assert_eq!(ok(with(burn)), Ok(Urgent));
    // Not enough to call it Routine: it names what is missing.
    assert_eq!(a(vec![(5, wound(Region::LHand, "Laceration"))]).unwrap_err(), ["AVPU", "pulse"]);
    assert_eq!(a(vec![]).unwrap_err(), ["what is hurt", "AVPU", "pulse"]);
}

#[test]
fn it_speaks_up_when_worse_and_never_pushes_a_lower_category() {
    let mut b = vec![(9, wound(Region::LHand, "Laceration")), (9, mind(Avpu::A)), (9, v(|x| x.pulse = Some(80))), (8, Body::Evac { value: Evac::Routine })];
    assert_eq!(raise(&card(b.clone()).0), None);
    b.push((2, note("Radial pulse weak")));
    assert_eq!(raise(&card(b.clone()).0).map(|k| k.value), Some(Evac::Urgent));
    b.push((1, Body::Evac { value: Evac::UrgentSurgical }));
    assert_eq!(raise(&card(b.clone()).0), None);
    b.push((0, note("Radial pulse strong")));
    assert_eq!(raise(&card(b).0), None);
}

#[test]
fn worse_better_and_the_same() {
    let t = |a: Body, b: Body| trend(&card(vec![(20, a), (5, b)]).0);
    for (a, b, w) in [
        (v(|x| x.pulse = Some(90)), v(|x| x.pulse = Some(128)), Some(Way::Worse)), (v(|x| x.pulse = Some(130)), v(|x| x.pulse = Some(100)), Some(Way::Better)), (v(|x| x.pulse = Some(88)), v(|x| x.pulse = Some(94)), None),
        (v(|x| x.sys = Some(118)), v(|x| x.sys = Some(90)), Some(Way::Worse)), (v(|x| x.spo2 = Some(97)), v(|x| x.spo2 = Some(90)), Some(Way::Worse)), (v(|x| x.spo2 = Some(86)), v(|x| x.spo2 = Some(94)), Some(Way::Better)),
        (v(|x| x.resp = Some(18)), v(|x| x.resp = Some(32)), Some(Way::Worse)), (mind(Avpu::A), mind(Avpu::V), Some(Way::Worse)), (mind(Avpu::P), mind(Avpu::A), Some(Way::Better)), (mind(Avpu::A), mind(Avpu::A), None),
    ] {
        assert_eq!(t(a.clone(), b.clone()).first().map(|x| x.0), w, "{a:?} {b:?}");
    }
    // Too far apart to say anything.
    assert!(trend(&card(vec![(300, v(|x| x.pulse = Some(80))), (5, v(|x| x.pulse = Some(140)))]).0).is_empty());
}

#[test]
fn cautions_are_about_what_is_on_the_card() {
    let c = |x| cautions(&card(x).0);
    assert!(c(vec![(5, allergy("Penicillin")), (4, med(MedClass::Antibiotic, "Ceftriaxone", "2", "g", "IV"))])[0].contains("allergy"));
    assert!(c(vec![(5, allergy("NKDA")), (4, med(MedClass::Antibiotic, "Ceftriaxone", "2", "g", "IV"))]).is_empty());
    assert!(c(vec![(300, Body::InjuryTime), (4, med(MedClass::Other, "TXA", "2", "g", "IV"))])[0].contains("3 hours"));
    assert!(c(vec![(9, med(MedClass::Analgesic, "Ketamine", "50", "mg", "IN")), (4, med(MedClass::Other, "Midazolam", "2", "mg", "IV"))])[0].contains("benzodiazepine"));
}

#[test]
fn who_goes_first() {
    let mut a = card(vec![(5, wound(Region::LHand, "Laceration")), (4, mind(Avpu::A)), (4, v(|x| x.pulse = Some(80))), (3, Body::Evac { value: Evac::Routine })]).0;
    let mut b = card(vec![(5, tq(Limb::LLeg)), (4, Body::Evac { value: Evac::Priority })]).0;
    let mut c = card(vec![(5, note("Radial pulse weak"))]).0;
    let mut d = card(vec![(5, Body::Evac { value: Evac::Urgent }), (1, Body::Closed)]).0;
    (a.number, b.number, c.number, d.number) = (1, 2, 3, 4);
    assert_eq!(order(&[a, b, c, d]), [(2, Some(Evac::Urgent), true), (1, Some(Evac::Priority), false), (0, Some(Evac::Routine), false)]);
}

#[test]
fn an_answer_is_put_next_to_this_casualty() {
    let (c, n) = card(vec![(70, Body::InjuryTime), (60, tq(Limb::LLeg)), (9, med(MedClass::Analgesic, "Ketamine", "50", "mg", "IN")), (5, allergy("Sulfa"))]);
    let h = |s: &str| here(&c, &format!("Tactical Field Care {s}"), n).join(" ");
    assert!(h("6d").contains("1 h 50 min left"), "{}", h("6d"));
    assert!(h("6a(3)").contains("left leg for 1 h 0 min"));
    assert!(h("11b").contains("Ketamine 50 mg IN given 9 min ago") && h("11b").contains("Sulfa"));
    assert!(h("7").is_empty());
    assert!(assess(&c, "medic", n).contains("Priority"));
}

#[test]
fn questions_about_care_are_told_from_questions_about_the_guideline() {
    use taccare_core::ask::{care, cared, Care::*};
    for q in ["What do I do next?", "what now", "What am I missing?", "did I miss anything", "What else does he need?"] { assert_eq!(care(q), Some(Next), "{q}"); }
    for q in ["How is he doing?", "Is she getting worse?", "how's the patient", "Is he in shock?", "is he stable"] { assert_eq!(care(q), Some(How), "{q}"); }
    for q in ["What category should he be?", "Should I evacuate him now?", "how soon does she need to be evacuated", "Is he urgent?", "what evac category do you recommend"] { assert_eq!(care(q), Some(Evac), "{q}"); }
    for q in ["When can a tourniquet come off?", "How do I treat shock?", "What are the signs of shock?", "What if he gets worse?", "What does urgent mean?", "How do I call a medevac nine line?", "When was the tourniquet put on?", "What is his pulse?", "How much TXA do I give?", "What do I do for a sucking chest wound?", "Should I pack the wound?", "What do I do if the bleeding does not stop?"] { assert_eq!(care(q), None, "{q}"); }
    let (c, n) = card(vec![(20, Body::InjuryTime), (10, v(|x| x.pulse = Some(96))), (5, tq(Limb::LLeg)), (4, note("Radial pulse weak")), (2, v(|x| x.pulse = Some(128)))]);
    assert!(cared(How, &c, "medic", n).starts_with("Getting worse: Pulse 96 to 128 in 8 min."), "{}", cared(How, &c, "medic", n));
    assert!(cared(Evac, &c, "medic", n).starts_with("The card points to Urgent: signs of shock: weak wrist pulse"));
    assert!(cared(Next, &c, "medic", n).starts_with("1. "));
    assert!(cared(Next, &Card::default(), "medic", n).starts_with("Nothing on the card"));
}
