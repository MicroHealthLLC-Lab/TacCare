use taccare_core::body::{Limb, Region, Side};
use taccare_core::voice::{mend, parse, set_side, Command, Need};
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

/// Real misheard lines from whisper-tiny, and what must still reach the card.
#[test]
fn misheard_words_still_map() {
    let has = |t: &str, f: &dyn Fn(&Body) -> bool| { let h = parse(t); assert!(h.items.iter().any(|i| f(&i.body)), "{t}: {h:#?}") };
    for t in ["Gunshot wound to the left leg.", "Unshot wound to the left leg.", "gun shot wound left leg", "I was shot in the left leg", "ganshot wound to the left leg"] {
        has(t, &|b| matches!(b, Body::Wound { region: Region::LThigh, mechanism: Some(Mechanism::Gsw), .. }));
    }
    for t in ["Perniquet right leg 10 minutes ago.", "Turnik it right leg 10 minutes ago.", "Try to get right leg 10 minutes ago.", "turn it on the right leg"] {
        has(t, &|b| matches!(b, Body::Tq { limb: Limb::RLeg, .. }));
    }
    has("Imputation left leg below the knee", &|b| matches!(b, Body::Wound { kind: Some(k), .. } if k == "Amputation"));
    for t in ["LED blast, fragment wound right leg", "A Ed blast", "AED blast"] {
        has(t, &|b| matches!(b, Body::Mechanism { value: Mechanism::Ied, .. }));
    }
    has("left leg is bleeding badly", &|b| matches!(b, Body::Wound { region: Region::LThigh, .. }));
    assert!(parse("Perniquet right leg").items[0].warn.as_deref().unwrap().contains("Sounded like tourniquet"));
}

#[test]
fn ordinary_speech_is_not_turned_into_medicine() {
    for t in ["we should try to get him out of here", "turn it off", "chest compressions started", "the vitamins are in the truck", "evaluation is complete", "he is in good spirits", "the computation was off", "his wife is called Kathleen", "we turned around at the bridge"] {
        assert!(mend(t).1.is_empty(), "{t}: {:?}", mend(t));
    }
}

#[test]
fn what_does_not_map_is_kept_word_for_word() {
    let h = parse("Gunshot wound to the left arm, patient is allergic to dogs and his buddy Mike was here");
    assert!(h.items.iter().any(|i| matches!(&i.body, Body::Identity { id } if id.allergies.as_deref() == Some("Dogs"))), "{h:#?}");
    assert!(h.notes.iter().any(|n| n.contains("mike")), "{:?}", h.notes);
    let h = parse("Tourniquet right leg and his rifle went with sergeant lopez in the second truck");
    assert!(h.items.iter().any(|i| matches!(i.body, Body::Tq { .. })) && h.notes.iter().any(|n| n.contains("rifle")), "{h:#?}");
}

#[test]
fn what_the_phone_heard_in_the_microphone_test() {
    let says = |t: &str| format!("{:?}", parse(t).items.into_iter().map(|i| i.body).collect::<Vec<_>>());
    let notes = |t: &str| parse(t).notes;
    assert!(says("Headshot wound to the left leg.").contains("LThigh"), "{}", says("Headshot wound to the left leg."));
    let cut = "Headshot wound to the left.";
    assert!(says(cut).contains("Gsw") && notes(cut).len() == 1, "{} {:?}", says(cut), notes(cut));
    let eye = parse("tourniquet on the left eye.");
    assert!(says("tourniquet on the left eye.").contains("LArm") && eye.items[0].warn.is_some());
    let v = says("Heart rate 110, respirations 24 oxygen, 92%.");
    assert!(v.contains("spo2: Some(92)") && !v.contains("O2,"), "{v}");
    assert!(says("oxygen 10 liters").contains("proc: O2"));
    assert!(says("oxygen on").contains("proc: O2"));
    let a = says("amputation left leg below the knee, tourniquet high and tight");
    assert!(a.contains("LLowerLeg") && a.contains("LLeg"), "{a}");
    let g = says("Back the right groin was combat gauze.");
    assert!(g.contains("Groin") && !g.contains("UpperBack"), "{g}");
    let b = says("IED blast, fragment wounds both legs.");
    assert!(b.contains("RThigh") && b.contains("LThigh"), "{b}");
    let q = says("tourniquets on both legs");
    assert!(q.contains("RLeg") && q.contains("LLeg"), "{q}");
    assert!(says("gunshot wound to the upper back").contains("UpperBack"));
}

#[test]
fn in_is_a_route_only_when_it_is_said_as_one() {
    let route = |t: &str| parse(t).items.iter().find_map(|i| if let Body::Med { route, .. } = &i.body { Some(route.clone()) } else { None }).unwrap();
    assert_eq!(route("He's in two grams of TXA."), None);
    assert_eq!(route("Ketamine 50 mg in the left thigh"), None);
    assert_eq!(route("Ketamine fifty, in"), Some("IN".into()));
    assert_eq!(route("Ketamine 50 mg IN at 1432"), Some("IN".into()));
    assert_eq!(route("Ketamine 50 mg intranasal"), Some("IN".into()));
    assert!(parse("tourniquet on the left leg").items[0].warn.is_none());
    assert!(parse("chest seal right chest, apply").notes.is_empty());
}

#[test]
fn minutes_ago_is_a_time_and_never_a_dose() {
    let now = 1_797_400_000_000;
    let at = |t: &str| parse(t).items.last().unwrap().at(now, -300).map(|x| (now - x) / 60_000);
    assert_eq!(at("tourniquet right leg ten minutes ago"), Some(10));
    assert_eq!(at("Tourniquet right leg 10 minutes ago."), Some(10));
    assert_eq!(at("ten minutes ago tourniquet right leg"), Some(10));
    assert_eq!(at("tourniquet left arm an hour ago"), Some(60));
    assert_eq!(at("tourniquet left arm half an hour ago"), Some(30));
    assert_eq!(at("tourniquet left arm two hours ago"), Some(120));
    assert_eq!(at("tourniquet left arm"), None);
    assert_eq!(at("pulse 120 five minutes ago"), Some(5));
    let vague = &parse("tourniquet left arm a few minutes ago").items[0];
    assert!(vague.ago.is_none() && vague.warn.as_deref() == Some("Time not heard"));
    let m = parse("morphine ten minutes ago");
    assert!(matches!(&m.items[0], i if i.ago == Some(10) && matches!(&i.body, Body::Med { dose: None, .. })), "{:?}", m.items);
    let k = parse("ketamine 50 mg IM fifteen minutes ago");
    assert!(matches!(&k.items[0], i if i.ago == Some(15) && matches!(&i.body, Body::Med { dose: Some(d), .. } if d == "50")), "{:?}", k.items);
}

#[test]
fn an_eye_wound_is_always_checked() {
    let w = |t: &str| parse(t).items.into_iter().find(|i| matches!(i.body, Body::Wound { .. })).unwrap().warn;
    assert_eq!(w("gunshot wound right eye, tourniquet right leg 1432").as_deref(), Some("Eye or thigh?"));
    assert_eq!(w("gunshot wound right thigh, tourniquet right leg 1432"), None);
}

#[test]
fn a_blood_pressure_is_never_an_airway() {
    let h = parse("Ketamine 50 milligrams IM pulse wound 20, NPA 90 over 60, respirations.");
    let all = format!("{:?}", h.items);
    assert!(!all.contains("Npa") && all.contains("pulse: Some(120)") && all.contains("sys: Some(90)") && all.contains("dia: Some(60)"), "{all}");
    let v = h.items.iter().find(|i| matches!(i.body, Body::Vitals { .. })).unwrap();
    assert!(v.warn.as_deref().is_some_and(|w| w.contains("BP")) && h.items[0].warn.is_none(), "{:?}", h.items);
    assert!(format!("{:?}", parse("NPA placed").items).contains("Npa"));
    let t = parse("TXA to grams IV");
    assert!(matches!(&t.items[0].body, Body::Med { dose: Some(d), unit: Some(u), .. } if d == "2" && u == "g") && t.items[0].warn.is_some(), "{:?}", t.items);
}
