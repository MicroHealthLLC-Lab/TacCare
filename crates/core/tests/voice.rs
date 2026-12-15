use taccare_core::body::{Limb, Region, Side};
use taccare_core::voice::{parse, set_side, Command, Need};
use taccare_core::*;

fn bodies(t: &str) -> Vec<Body> {
    parse(t).items.into_iter().map(|i| i.body).collect()
}
fn vit(t: &str) -> Vitals {
    parse(t).items.into_iter().find_map(|i| if let Body::Vitals { v } = i.body { Some(v) } else { None }).unwrap_or_default()
}
fn med(t: &str) -> (String, String, String, String, Option<u16>) {
    let h = parse(t);
    let i = h.items.into_iter().find(|i| matches!(i.body, Body::Med { .. })).unwrap_or_else(|| panic!("no med in {t}"));
    let Body::Med { name, dose, unit, route, .. } = i.body else { unreachable!() };
    (name, dose.unwrap_or_default(), unit.unwrap_or_default(), route.unwrap_or_default(), i.hhmm)
}
fn tq(t: &str) -> (Limb, TqAction, Option<u16>, Option<Need>) {
    let i = parse(t).items.into_iter().find(|i| matches!(i.body, Body::Tq { .. })).unwrap_or_else(|| panic!("no tq in {t}"));
    let Body::Tq { limb, action, .. } = i.body else { unreachable!() };
    (limb, action, i.hhmm, i.need)
}

#[test]
fn the_example_from_the_requirements() {
    let t = "Gunshot wound right thigh, tourniquet right leg fourteen thirty-two, ketamine fifty IN, pulse one-twenty, he's responding to voice";
    let b = bodies(t);
    assert!(b.contains(&Body::Mechanism { value: Mechanism::Gsw, on: true, text: None }));
    assert!(b.iter().any(|x| matches!(x, Body::Wound { region: Region::RThigh, .. })));
    assert_eq!(tq(t), (Limb::RLeg, TqAction::Applied, Some(1432), None));
    assert_eq!(med(t), ("Ketamine".into(), "50".into(), "mg".into(), "IN".into(), None));
    assert_eq!((vit(t).pulse, vit(t).avpu), (Some(120), Some(Avpu::V)));
    assert!(parse(t).notes.is_empty(), "{:?}", parse(t).notes);
}

#[test]
fn digits_and_words_agree() {
    for t in ["tourniquet left arm 1405", "tourniquet left arm 14:05", "tourniquet left arm fourteen oh five", "left arm tourniquet at 1405", "TQ left arm, 1405"] {
        assert_eq!(tq(t), (Limb::LArm, TqAction::Applied, Some(1405), None), "{t}");
    }
    assert_eq!(tq("tourniquet right arm oh nine hundred").2, Some(900));
    assert_eq!(tq("tourniquet right arm zero nine thirty").2, Some(930));
}

#[test]
fn vitals_in_many_forms() {
    for t in ["pulse 120, BP 90/60, resp 24, sats 94", "pulse one twenty BP ninety over sixty respirations twenty four sats ninety four", "Heart rate 120. Blood pressure 90 over 60. Respiratory rate 24. SpO2 94%."] {
        let v = vit(t);
        assert_eq!((v.pulse, v.sys, v.dia, v.resp, v.spo2), (Some(120), Some(90), Some(60), Some(24), Some(94)), "{t}");
    }
    assert_eq!(vit("pain seven").pain, Some(7));
    assert_eq!(vit("pulse eighty eight radial").pulse_site.as_deref(), Some("radial"));
    assert_eq!(vit("BP one ten over seventy").sys, Some(110));
    assert_eq!(vit("patient is unresponsive").avpu, Some(Avpu::U));
}

#[test]
fn medicines() {
    assert_eq!(med("TXA two grams IV at 1440"), ("TXA".into(), "2".into(), "g".into(), "IV".into(), Some(1440)));
    assert_eq!(med("ketamine one hundred IM"), ("Ketamine".into(), "100".into(), "mg".into(), "IM".into(), None));
    assert_eq!(med("gave ketamine 50 mg intranasal").3, "IN");
    assert_eq!(med("ceftriaxone 2 grams IO").1, "2");
    let h = parse("ketamine five hundred IM");
    assert!(h.items[0].warn.as_deref().unwrap().contains("unusual"));
    assert!(parse("gave ketamine").items[0].warn.as_deref().unwrap().contains("No dose"));
    assert_eq!(bodies("took his combat pill pack").len(), 3);
}

#[test]
fn a_missing_side_is_asked_for_and_never_guessed() {
    let mut i = parse("tourniquet on the leg").items.remove(0);
    assert_eq!(i.need, Some(Need::Side));
    set_side(&mut i, Side::L);
    assert!(matches!(i.body, Body::Tq { limb: Limb::LLeg, .. }) && i.need.is_none());
    let mut n = parse("needle decompression").items.remove(0);
    assert_eq!(n.need, Some(Need::Side));
    set_side(&mut n, Side::R);
    assert!(matches!(n.body, Body::Proc { region: Some(Region::RChest), side: Some(Side::R), .. }));
    assert_eq!(parse("tourniquet right or left leg").items[0].need, Some(Need::Side));
}

#[test]
fn a_tourniquet_uses_the_limb_just_named() {
    assert_eq!(tq("GSW left thigh, tourniquet on at 1510").0, Limb::LLeg);
    assert_eq!(tq("tourniquet converted right leg 1620").1, TqAction::Converted);
}

#[test]
fn procedures() {
    let p = |t: &str| bodies(t).into_iter().find_map(|b| if let Body::Proc { proc, region, site, .. } = b { Some((proc, region, site)) } else { None }).unwrap();
    assert_eq!(p("chest seal right chest").0, Proc::ChestSeal);
    assert_eq!(p("chest seal right chest").1, Some(Region::RChest));
    assert_eq!(p("needle decompression left side fifth intercostal axillary").2.as_deref(), Some("5th ICS AAL"));
    assert_eq!(p("NPA in").0, Proc::Npa);
    assert_eq!(p("packed with combat gauze").0, Proc::WoundPacking);
    assert_eq!(p("eye shield left eye").1, Some(Region::LEye));
}

#[test]
fn unknown_words_become_notes_and_are_never_dropped() {
    let h = parse("His buddy says he passed out twice");
    assert!(h.items.is_empty());
    assert_eq!(h.notes, ["His buddy says he passed out twice"]);
    let h = parse("Tourniquet right leg 1432. His weapon went with Sergeant Lee.");
    assert_eq!(h.items.len(), 1);
    assert_eq!(h.notes, ["his weapon went with sergeant lee"], "{h:?}");
    let h = parse("Tourniquet. Right leg. 1432. Screaming. Pulse 110.");
    assert_eq!(h.items.len(), 2, "{h:?}");
    assert_eq!((h.items[0].hhmm, h.items[0].need), (Some(1432), None));
    assert_eq!(h.notes, ["screaming"]);
}

#[test]
fn commands_and_other_fields() {
    assert_eq!(parse("Next casualty.").command, Some(Command::NextCasualty));
    assert_eq!(parse("casualty two").command, Some(Command::Casualty(2)));
    assert_eq!(parse("scratch that").command, Some(Command::ScratchThat));
    assert_eq!(bodies("urgent surgical"), [Body::Evac { value: Evac::UrgentSurgical }]);
    assert!(matches!(&bodies("allergic to penicillin")[0], Body::Identity { id } if id.allergies.as_deref() == Some("Penicillin")));
    assert!(matches!(&bodies("blood type O positive")[0], Body::Identity { id } if id.blood.as_deref() == Some("O+")));
    assert!(matches!(&bodies("two units whole blood IV")[0], Body::Fluid { blood: true, volume_ml: Some(1000), .. }), "{:?}", bodies("two units whole blood IV"));
}

#[test]
fn silence_and_noise_produce_nothing() {
    for t in ["", "   ", ".", "..."] {
        let h = parse(t);
        assert!(h.items.is_empty() && h.notes.is_empty(), "{t:?}");
    }
}

fn warning(t: &str) -> Option<String> {
    parse(t).items.into_iter().find(|i| matches!(i.body, Body::Med { .. })).expect("no medicine").warn
}
#[test]
fn an_assumed_unit_or_route_is_said_out_loud() {
    assert_eq!(warning("ketamine 50 mg IN"), None);
    // What whisper-tiny really wrote for "ketamine fifty milligrams I N".
    assert_eq!(warning("Ketamine 50, milli-drami-n pulse 120").as_deref(), Some("Unit not heard, mg assumed. No route heard"));
    assert_eq!(warning("TXA 2 grams IV"), None);
}
#[test]
fn a_dose_in_the_wrong_unit_is_questioned() {
    assert_eq!(warning("fentanyl 50 mg IV").as_deref(), Some("50 mg is unusual for Fentanyl"));
    assert_eq!(warning("ketamine 50 mcg IV").as_deref(), Some("50 mcg is unusual for Ketamine"));
    assert_eq!(warning("fentanyl 50 mcg IV"), None);
    assert_eq!(warning("TXA 2000 mg IV"), None);
}

#[test]
fn part_doses_are_never_rounded() {
    for (said, dose, unit) in [("midazolam 2.5 mg IV", "2.5", "mg"), ("midazolam two point five milligrams IM", "2.5", "mg"), ("ketamine 0.5 mg IV", "0.5", "mg"), ("morphine point five mg IV", "0.5", "mg"), ("midazolam 2.5mg IV", "2.5", "mg"), ("fentanyl 12.5 mics IV at 1430", "12.5", "mcg"), ("TXA one point two five grams IV", "1.25", "g")] {
        let Body::Med { dose: d, unit: u, .. } = parse(said).items.remove(0).body else { panic!("{said}") };
        assert_eq!((d.as_deref(), u.as_deref()), (Some(dose), Some(unit)), "{said}");
    }
}
#[test]
fn an_amount_is_not_a_time() {
    assert_eq!(med("TXA 2000 mg IV"), ("TXA".into(), "2000".into(), "mg".into(), "IV".into(), None));
    assert_eq!(med("TXA 2000 mg IV at 2000"), ("TXA".into(), "2000".into(), "mg".into(), "IV".into(), Some(2000)));
    assert!(matches!(&parse("lactated ringers 1000 ml IV").items[0], i if i.hhmm.is_none() && matches!(i.body, Body::Fluid { volume_ml: Some(1000), .. })));
}
#[test]
fn saline_strength_and_litres() {
    assert_eq!(med("hypertonic saline 23.4% 30 ml IV").0, "Hypertonic saline 23.4%");
    let m = med("hypertonic saline 3 percent 250 IV");
    assert_eq!((m.0.as_str(), m.1.as_str(), m.2.as_str()), ("Hypertonic saline 3%", "250", "ml"));
    assert!(warning("hypertonic saline 250 ml IV").unwrap().contains("Strength not heard"));
    assert!(matches!(parse("lactated ringers 1.5 liters IV").items[0].body, Body::Fluid { volume_ml: Some(1500), .. }));
    assert_eq!(vit("sats 94% resp 24").spo2, Some(94));
}
