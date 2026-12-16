//! What TCCC says to do next for this casualty, how fast they need to leave, and whether they
//! are getting worse. Written rules only, each with its place in the TCCC Guidelines
//! (01 May 2026), so that the same record always gives the same advice. No model decides
//! anything here. NOT YET REVIEWED BY A CLINICIAN.
use crate::body::{Region, Side};
use crate::card::Card;
use crate::finding::{standing, Finding};
use crate::model::*;

const MIN: i64 = 60_000;
const HOUR: i64 = 60 * MIN;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    /// Could kill in minutes.
    Now,
    Next,
    /// Keep an eye on it, or finish the card.
    Watch,
}

/// What the button under a suggestion does.
#[derive(Clone, Debug, PartialEq)]
pub enum Go {
    /// "Done": these go on the card.
    Write(Vec<Body>),
    Side(Proc),
    Vitals,
    Meds(MedClass),
    Blood,
    Identity,
    /// Asks how long ago.
    Injured,
    /// A tourniquet: asks which limb.
    Limb,
    Nothing,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Advice {
    /// Stays the same while the reason does, so that "Not now" keeps it away.
    pub key: String,
    pub step: Option<Step>,
    pub level: Level,
    pub title: String,
    pub why: String,
    pub cite: &'static str,
    pub go: Go,
    /// Beyond this person's training: the title says to get someone.
    pub medic: bool,
}

/// What the card adds up to. Worked out once, used by every rule.
#[derive(Clone, Debug, Default)]
pub struct State {
    found: Vec<(Finding, Ms)>,
    pub latest: Vitals,
    /// When each sign was last taken: pulse, systolic, breaths, oxygen, AVPU, pain.
    at: [Option<Ms>; 6],
    /// Reasons to think of shock, in plain words. Empty means none seen.
    pub shock: Vec<String>,
    torso: bool,
    open_torso: bool,
    blast: bool,
    blunt: bool,
    open: bool,
}

impl State {
    pub fn of(c: &Card) -> State {
        let mut s = State { found: standing(&c.notes), ..Default::default() };
        let mut v: Vec<_> = c.vitals.iter().collect();
        v.sort_by_key(|x| x.1);
        for x in v {
            s.latest.merge(&x.2);
            let seen = [x.2.pulse.is_some(), x.2.sys.is_some(), x.2.resp.is_some(), x.2.spo2.is_some(), x.2.avpu.is_some(), x.2.pain.is_some()];
            for (k, _) in seen.iter().enumerate().filter(|x| *x.1) {
                s.at[k] = Some(x.1);
            }
        }
        use Mechanism::*;
        s.blast = c.mechanisms.iter().any(|m| matches!(m, Artillery | Grenade | Ied | Landmine | Rpg));
        s.blunt = c.mechanisms.iter().any(|m| matches!(m, Blunt | Fall | Mvc));
        let shot = c.mechanisms.contains(&Gsw) || s.blast;
        for w in &c.wounds {
            let k = w.kind.clone().unwrap_or_default().to_lowercase();
            let shut = ["blunt", "fracture", "crush", "injury", "bruise", "sprain"].iter().any(|x| k.contains(x)) && !k.contains("open") && !k.contains("fragment");
            let through = !shut && (shot || ["gunshot", "shot", "stab", "puncture", "fragment", "blast", "open", "evisceration", "impaled"].iter().any(|x| k.contains(x)));
            s.open |= !shut && !k.contains("burn");
            if trunk(w.region) {
                s.torso = true;
                s.open_torso |= through;
            }
        }
        s.open |= !c.tqs.is_empty() || s.has(Finding::OpenChest) || s.has(Finding::GutsOut) || s.has(Finding::Amputation) || c.has(Proc::ChestSeal) || c.has(Proc::WoundPacking);
        if s.has(Finding::OpenChest) || s.has(Finding::GutsOut) || c.has(Proc::ChestSeal) {
            s.torso = true;
            s.open_torso = true;
        }
        if s.has(Finding::RadialWeak) { s.shock.push("weak wrist pulse".into()) }
        if s.has(Finding::RadialNone) { s.shock.push("no wrist pulse".into()) }
        // Altered in the absence of a brain injury. Ketamine also does this, and the reason says so.
        let head = c.tbi || s.has(Finding::HeadHit);
        if let Some(a) = s.latest.avpu.filter(|a| *a != Avpu::A && !head) {
            let drug = c.meds.iter().any(|m| m.name.to_lowercase().contains("ketamine") && s.at[4].is_some_and(|t| t >= m.at && t - m.at < 30 * MIN));
            s.shock.push(format!("AVPU {}{}", a.letter(), if drug { ", which may be the ketamine" } else { "" }));
        }
        if let Some(b) = s.latest.sys.filter(|b| *b < 100) { s.shock.push(format!("systolic {b}")) }
        s
    }
    pub fn has(&self, f: Finding) -> bool {
        self.found.iter().any(|x| x.0 == f)
    }
    fn when(&self, f: Finding) -> Option<Ms> {
        self.found.iter().find(|x| x.0 == f).map(|x| x.1)
    }
    pub fn findings(&self) -> impl Iterator<Item = Finding> + '_ {
        self.found.iter().map(|f| f.0)
    }
}

fn trunk(r: Region) -> bool {
    matches!(r, Region::LChest | Region::RChest | Region::Abdomen | Region::Pelvis | Region::UpperBack | Region::LowerBack)
}
fn chest(r: Region) -> bool {
    matches!(r, Region::LChest | Region::RChest | Region::UpperBack)
}
fn proc(p: Proc) -> Body {
    Body::Proc { proc: p, region: None, side: None, kind: None, site: None, worked: None }
}
fn med(class: MedClass, name: &str, dose: &str, unit: &str, route: &str) -> Body {
    Body::Med { class, name: name.into(), dose: Some(dose.into()), unit: Some(unit.into()), route: Some(route.into()) }
}
fn mins(ms: i64) -> String {
    let m = ms.max(0) / MIN;
    if m < 60 { format!("{m} min") } else { format!("{} h {} min", m / 60, m % 60) }
}

struct List {
    tier: u8,
    out: Vec<Advice>,
}
impl List {
    /// `need` is the lowest level trained for this, as in the walk. Below it: get someone.
    #[allow(clippy::too_many_arguments)]
    fn add(&mut self, key: &str, step: Step, level: Level, need: u8, title: impl Into<String>, help: &str, why: impl Into<String>, cite: &'static str, go: Go) {
        let medic = self.tier < need;
        let (title, go) = if medic { (help.to_string(), Go::Nothing) } else { (title.into(), go) };
        self.out.push(Advice { key: key.into(), step: Some(step), level, title, why: why.into(), cite, go, medic });
    }
}

/// Everything worth doing now, the most urgent first.
pub fn next(c: &Card, role: &str, now: Ms) -> Vec<Advice> {
    let s = State::of(c);
    let t = crate::walk::tier(role);
    let mut l = List { tier: t, out: vec![] };
    let has = |f| s.has(f);
    let since_injury = c.injury_time.map(|i| now - i);
    let given = |n: &str| c.meds.iter().any(|m| m.name.to_lowercase().starts_with(n));
    let last = |n: &str| c.meds.iter().filter(|m| m.name.to_lowercase().contains(n)).map(|m| m.at).max();
    let on: Vec<_> = c.tqs.iter().filter(|(_, q)| q.on()).collect();
    let shock = !s.shock.is_empty();
    let shocked = s.shock.join(", ");
    let blood = c.fluids.iter().any(|f| f.blood);
    let amputee = has(Finding::Amputation) || c.wounds.iter().any(|w| w.kind.as_deref().is_some_and(|k| k.eq_ignore_ascii_case("amputation")));
    let hurt = s.open || s.torso || !c.wounds.is_empty() || !c.burns.is_empty() || !c.mechanisms.is_empty() || !s.found.is_empty() || c.tbi;
    use Level::*;

    if has(Finding::NoLife) {
        if s.torso || s.blast || s.blunt {
            let both = c.procs.iter().filter(|p| p.proc == Proc::NeedleD).filter_map(|p| p.side).fold([false; 2], |mut a, s| { a[(s == Side::R) as usize] = true; a });
            if both != [true; 2] {
                l.add("arrest", Step::R, Now, 2, "Decompress both sides of the chest", "No signs of life. Get someone to decompress both sides of the chest", "No breathing, pulse or response after a chest, blast or blunt injury. Do this before stopping treatment.", "Field Care 5a", Go::Side(Proc::NeedleD));
            }
        }
        l.add("cpr", Step::C, Now, 3, "No signs of life: decide on CPR with your leader", "No signs of life. Get a medic", "CPR in the field is not for blast or penetrating injuries with no pulse, breathing or other signs of life.", "Field Care 17", Go::Nothing);
        return l.out;
    }

    // M
    if has(Finding::Bleeding) {
        let (title, why, cite) = if on.is_empty() {
            ("Stop the bleeding: tourniquet, or pack and press", "Bleeding is not controlled. Limb: tourniquet 2 to 3 inches above it. Elsewhere: pack with combat gauze and press for 3 minutes.", "Field Care 3")
        } else {
            ("Tighten the tourniquet, or add a second beside it", "Bleeding is not controlled with a tourniquet on. Pack and press any wound a tourniquet cannot reach.", "Field Care 3a")
        };
        l.add("bleed", Step::M, Now, 1, title, "", why, cite, Go::Write(vec![Body::Note { text: Finding::BleedingStopped.note().into() }]));
    }
    if amputee && c.tqs.is_empty() {
        l.add("amp", Step::M, Now, 1, "Tourniquet on the torn limb", "", "An amputation is recorded and no tourniquet. Any traumatic amputation gets one.", "Field Care 3a", Go::Limb);
    }

    // A
    if has(Finding::AirwayBlocked) && !c.has(Proc::Cric) && !c.has(Proc::EtTube) {
        l.add("airway", Step::A, Now, 1, "Open the airway", "", format!("The airway is not clear. Suction. Awake: let them sit up and lean forward. Not awake: recovery position, head tilted back.{}", if t >= 3 { " If that fails, surgical cric." } else { " If that fails, they need a surgical airway from a medic." }), "Field Care 4a", Go::Write(vec![Body::Note { text: Finding::AirwayClear.note().into() }]));
    }
    if matches!(s.latest.avpu, Some(Avpu::U | Avpu::P)) && !c.has(Proc::AirwayPosition) && !c.has(Proc::Cric) && !c.has(Proc::EtTube) {
        l.add("roll", Step::A, Now, 1, "Recovery position, head tilted back", "", format!("AVPU {}. Chin away from the chest.", s.latest.avpu.map_or("", Avpu::letter)), "Field Care 4d", Go::Write(vec![proc(Proc::AirwayPosition)]));
    }
    if (has(Finding::FaceBurn) || c.burns.iter().any(|b| b.1 == Region::Face)) && !c.has(Proc::Cric) && !c.has(Proc::EtTube) {
        l.add("faceburn", Step::A, if has(Finding::BreathHard) { Now } else { Next }, 1, "Watch the airway closely", "", "The face is burned, or they breathed smoke. The airway can swell shut. With trouble breathing or falling oxygen they need an early surgical airway.", "Field Care 15b", Go::Vitals);
    }

    // R
    let hole = has(Finding::OpenChest) || c.wounds.iter().any(|w| chest(w.region) && s.open_torso && !w.kind.as_deref().unwrap_or("").to_lowercase().contains("fracture"));
    if hole && !c.has(Proc::ChestSeal) {
        l.add("seal", Step::R, Now, 2, "Chest seal on the hole", "Chest wound. Get a combat lifesaver or medic for a chest seal", "An open chest wound is recorded and no seal. Vented if you have it. Then watch for trouble breathing.", "Field Care 5b", one_side(c).map_or(Go::Side(Proc::ChestSeal), |(side, region)| Go::Write(vec![Body::Proc { proc: Proc::ChestSeal, region: Some(region), side: Some(side), kind: None, site: None, worked: None }])));
    }
    let low = if c.tbi { 92 } else { 90 };
    let sats = s.latest.spo2.filter(|o| *o < low);
    let mut tension: Vec<String> = vec![];
    if has(Finding::BreathHard) { tension.push("breathing is hard".into()) }
    if has(Finding::QuietSide) { tension.push("no breath sounds on one side".into()) }
    if let Some(r) = s.latest.resp.filter(|r| *r >= 30) { tension.push(format!("{r} breaths a minute")) }
    if let Some(o) = s.latest.spo2.filter(|o| *o < 90) { tension.push(format!("oxygen {o}%")) }
    if shock { tension.push(format!("signs of shock ({shocked})")) }
    let needle = c.procs.iter().filter(|p| p.proc == Proc::NeedleD).map(|p| p.at).max();
    // Shock alone, with no chest sign, is more often bleeding: shown, but not first.
    let lung = tension.len() > usize::from(shock);
    let mut chested = false;
    if (s.torso || s.blast) && !tension.is_empty() {
        let fresh = needle.is_none_or(|n| {
            let later = |at: Option<Ms>| at.is_some_and(|a| a > n);
            later(s.when(Finding::BreathHard)) || s.latest.spo2.is_some_and(|o| o < 90) && later(s.at[3])
        });
        if fresh {
            chested = true;
            let burp = if c.has(Proc::ChestSeal) { "First lift an edge of the chest seal, or take it off. If that does not help: " } else { "" };
            let what = tension.join(", ");
            if needle.is_some() {
                l.add("needle2", Step::R, Now, 2, "Breathing is still bad: needle again", "The needle has not worked. Get a medic now", format!("After the needle: {what}. If it never helped, use the other site on the same side. If it helped and came back, the same site. New needle each time."), "Field Care 5a", Go::Side(Proc::NeedleD));
            } else {
                l.add("needle", Step::R, if lung { Now } else { Next }, 2, if c.has(Proc::ChestSeal) { "Burp the chest seal, then needle the chest" } else if lung { "Needle decompression on the hurt side" } else { "Check the chest for trapped air" }, "May be air trapped in the chest. Get a combat lifesaver or medic now", format!("Chest, belly or blast injury with {what}. {burp}14 or 10 gauge, 3.25 inch, 5th space at the front of the armpit or 2nd space mid-collarbone."), "Field Care 5a", Go::Side(Proc::NeedleD));
            }
        }
    }
    if let Some(o) = sats.filter(|_| !chested || c.tbi) {
        l.add("oxygen", Step::R, Now, 2, "Help them breathe: nose airway and bag, oxygen if you have it", "Oxygen is low. Get a combat lifesaver or medic now", format!("Oxygen {o}%{}. It can read wrong in shock or with cold hands.", if c.tbi { ", and a head injury needs 92% or more" } else { "" }), "Field Care 5c", Go::Write(vec![proc(Proc::Npa), proc(Proc::Bvm)]));
    } else if has(Finding::BreathHard) && !chested {
        l.add("breath", Step::R, Now, 1, "Check the airway and the chest", "", "Breathing is hard. Look for a hole, listen to both sides, and read the oxygen level.", "Field Care 5a", Go::Vitals);
    }

    // C
    if shock {
        let why = format!("Signs of shock: {shocked}.");
        if blood {
            l.add("shockblood", Step::C, Now, 3, "Still in shock: check all bleeding, then more blood", "Still in shock after blood. Tell a medic now", format!("{why} Check after each unit. Stop when the wrist pulse is back, they are clearer, or systolic is 100. If it does not work, think of trapped air in the chest."), "Field Care 6e", Go::Blood);
        } else {
            l.add("shock", Step::C, Now, 3, "Treat for shock: blood, if your protocol allows", "Signs of shock. Get a medic now, they may need blood", format!("{why} Check every tourniquet and dressing again. Cold stored low titer O whole blood first."), "Field Care 6e", Go::Blood);
        }
        if t >= 3 && !c.has(Proc::IvAccess) && !c.has(Proc::IoAccess) {
            l.add("iv", Step::C, Next, 3, "IV or saline lock, 18 gauge", "", format!("{why} If you cannot get a vein quickly, go IO."), "Field Care 6c", Go::Write(vec![proc(Proc::IvAccess)]));
        }
    }
    let severe: Vec<&str> = [(shock, "signs of shock"), (amputee, "an amputation"), (s.open_torso, "a wound into the trunk"), (!on.is_empty() || c.has(Proc::TqJunctional) || c.has(Proc::TqTruncal) || blood, "severe bleeding"), (c.tbi, "a serious head injury"), ((s.blast || s.blunt) && s.latest.avpu.is_some_and(|a| a != Avpu::A), "altered after a blast or blunt injury")].into_iter().filter(|x| x.0).map(|x| x.1).collect();
    if !severe.is_empty() && !given("txa") {
        let why = severe.join(", ");
        match since_injury {
            Some(a) if a <= 3 * HOUR => l.add("txa", Step::C, if a > 2 * HOUR { Now } else { Next }, 3, "TXA 2 g, slow IV or IO push", "They may need TXA. Tell a medic the time of injury", format!("For {why}. {} left of the 3 hours since injury.", mins(3 * HOUR - a)), "Field Care 6d", Go::Write(vec![med(MedClass::Other, "TXA", "2", "g", if c.has(Proc::IoAccess) && !c.has(Proc::IvAccess) { "IO" } else { "IV" })])),
            Some(_) => {}
            None => l.add("injured", Step::C, Next, 1, "Record the time of injury", "", format!("TXA may be needed for {why}, and only within 3 hours of injury."), "Field Care 6d", Go::Injured),
        }
    }
    if blood && !c.meds.iter().any(|m| m.name.to_lowercase().starts_with("calcium")) {
        l.add("calcium", Step::C, Next, 3, "Calcium 1 g, IV or IO", "Blood was given. Remind the medic about calcium", "After the first blood product: 30 ml of calcium gluconate 10%, or 10 ml of calcium chloride 10%.", "Field Care 6e", Go::Meds(MedClass::Other));
    }
    if !c.has(Proc::PelvicBinder) && (s.blast || s.blunt) {
        let leg = amputee && c.tqs.keys().any(|k| matches!(k, crate::body::Limb::LLeg | crate::body::Limb::RLeg));
        let r: Vec<&str> = [(has(Finding::PelvisHurt), "the pelvis hurts or looks broken"), (leg, "a leg is torn off"), (s.latest.avpu == Some(Avpu::U), "they are unconscious"), (shock, "signs of shock")].into_iter().filter(|x| x.0).map(|x| x.1).collect();
        if !r.is_empty() {
            l.add("binder", Step::C, Next, 3, "Pelvic binder", "The pelvis may be broken. They need a pelvic binder from a medic", format!("Blast or blunt injury, and {}.", r.join(", ")), "Field Care 6a", Go::Write(vec![Body::Proc { proc: Proc::PelvicBinder, region: Some(Region::Pelvis), side: None, kind: None, site: None, worked: None }]));
        }
    }
    for (limb, q) in &on {
        let (age, name) = (now - q.applied, limb.words());
        let key = format!("tq{limb:?}");
        if age > 6 * HOUR {
            l.add(&format!("{key}6"), Step::C, Watch, 1, format!("Leave the {name} tourniquet on"), "", format!("On for {}. Over 6 hours it is not removed without close monitoring and a lab.", mins(age)), "Field Care 6a", Go::Nothing);
        } else if age > 2 * HOUR && t < 3 {
            l.add(&format!("{key}2"), Step::C, Watch, 1, format!("Leave the {name} tourniquet on, and tell a medic"), "", format!("On for {}. After 2 hours only a medic decides on changing it.", mins(age)), "Field Care 6a", Go::Nothing);
        } else if age > 30 * MIN && !shock && !amputee && !has(Finding::Bleeding) {
            l.add(&format!("{key}c"), Step::C, if age > 90 * MIN { Next } else { Watch }, 3, format!("Can the {name} tourniquet be changed to a dressing?"), &format!("Ask a medic about changing the {name} tourniquet to a dressing"), format!("On for {}. Aim for under 2 hours, if they are not in shock, you can watch the wound, and it is not an amputation.", mins(age)), "Field Care 6a", Go::Write(vec![Body::Tq { limb: **limb, action: TqAction::Converted, kind: None }]));
        } else if q.last == TqAction::Applied && age > 5 * MIN {
            l.add(&format!("{key}r"), Step::C, Next, 1, format!("Check the {name} tourniquet"), "", format!("Is the bleeding stopped, and the pulse below it gone? On for {}. If not, tighten it or add a second.", mins(age)), "Field Care 6a", Go::Write(vec![Body::Tq { limb: **limb, action: TqAction::Reassessed, kind: None }]));
        }
    }

    // H
    if !c.has(Proc::Hypothermia) && (shock || !on.is_empty() || c.burn().0 > 10.0 || s.open_torso || c.tbi || has(Finding::Cold) || blood) {
        l.add("warm", Step::H, Next, 1, "Keep them warm", "", "Badly hurt people lose heat fast. Off the ground, wet clothes off, heat on the chest and under the arms but not on the skin, then wrap them up.", "Field Care 7", Go::Write(vec![proc(Proc::Hypothermia)]));
    }
    if !c.tbi && has(Finding::NotObeying) && has(Finding::HeadHit) {
        match since_injury {
            Some(a) if a < 10 * MIN => l.add("tbi10", Step::H, Next, 1, "Check again at 10 minutes: can they follow a command?", "", "Head injury, not following commands. Still the same 10 minutes after the injury means a serious brain injury.", "Field Care 8b", Go::Vitals),
            _ => l.add("tbi", Step::H, Now, 1, "Mark a suspected serious head injury", "", "Head injury, and does not follow simple commands. More than 10 minutes after the injury this is moderate or severe, and they need a neurosurgeon within 5 hours.", "Field Care 8b", Go::Write(vec![Body::Tbi { on: true }])),
        }
    }
    if has(Finding::Pupils) {
        if !given("hypertonic") {
            l.add("herniation", Step::H, Now, 4, "Hypertonic saline, IV or IO over at least 10 minutes", "Pressure is building in the head. Get a medic now", "Unequal or fixed pupils, or posturing. 250 ml of 3% or 5%, or 30 ml of 23.4%, then a flush. Once more at 20 minutes if there is no response.", "Field Care 8d", Go::Meds(MedClass::Other));
        }
    }
    if c.tbi {
        if !shock {
            l.add("raise", Step::H, Watch, 1, "Raise the head and upper body over 30 degrees", "", "Serious head injury and no sign of shock. Head facing forward, collar loose.", "Field Care 8c", Go::Nothing);
        }
        if s.at[4].is_none_or(|a| now - a > 10 * MIN) {
            l.add("neuro", Step::H, Next, 1, "Check how they respond again", "", format!("Serious head injury: every 5 to 10 minutes. {}", s.at[4].map_or("AVPU is not recorded.".into(), |a| format!("Last AVPU {} ago.", mins(now - a)))), "Field Care 8f", Go::Vitals);
        }
    }

    // P
    let allergy = c.identity.allergies.as_deref();
    let pain = s.latest.pain.filter(|p| *p > 0);
    let gut = has(Finding::GutsOut) || c.wounds.iter().any(|w| w.kind.as_deref().is_some_and(|k| k.eq_ignore_ascii_case("evisceration")));
    let swallow = s.latest.avpu.unwrap_or(Avpu::A) == Avpu::A && !shock && !gut && !c.tbi && !has(Finding::Vomiting) && !has(Finding::CannotSwallow);
    let listed = allergy.is_some_and(|a| a != crate::content::NKDA);
    if (pain.is_some() || s.open) && allergy.is_none() {
        l.add("allergy", Step::P, Next, 1, "Ask about drug allergies", "", "Not recorded. Ask before any drug, and check the dog tags.", "Field Care 11", Go::Identity);
    }
    if let Some(n) = pain {
        let pills = given("acetaminophen") || given("meloxicam") || has(Finding::PillsTaken);
        let ket = last("ketamine");
        if !pills && swallow && !listed {
            l.add("pills", Step::P, Next, 1, "Give the wound pill pack", "", format!("Pain {n} of 10, awake and able to swallow. Acetaminophen 1300 mg, meloxicam 15 mg, suzetrigine 100 mg, by mouth."), "Field Care 11a", Go::Write(crate::content::PILL_PACK.iter().map(|m| med(m.class, m.name, m.dose, m.unit, m.route)).collect()));
        } else if n >= 4 && ket.is_none_or(|k| now - k >= 30 * MIN) {
            if s.latest.avpu.is_none() && t >= 3 {
                l.add("avpu", Step::P, Next, 3, "Record AVPU before ketamine", "", "The guidelines want it on the card first.", "Field Care 11c", Go::Vitals);
            } else {
                let again = ket.map_or(String::new(), |k| format!(" Last dose {} ago; it may be repeated every 30 minutes.", mins(now - k)));
                l.add("ketamine", Step::P, Next, 3, "Ketamine, if they cannot fight on", "Strong pain. Ask a medic for ketamine", format!("Pain {n} of 10.{again} 100 mg IM, 50 mg IN, or 25 mg IV or IO over 1 minute. Take their weapon first.{}{}", if listed { format!(" Allergies on the card: {}.", allergy.unwrap_or("")) } else { String::new() }, if c.tbi { " Take care with a head injury: it can hide a change." } else { "" }), "Field Care 11b", Go::Meds(MedClass::Analgesic));
            }
        }
    }
    let drowsy = last("ketamine").is_some() || s.latest.avpu.is_some_and(|a| a != Avpu::A);
    if drowsy && !c.has(Proc::Disarmed) && !c.notes.iter().any(|n| n.2.to_lowercase().contains("weapon")) {
        l.add("disarm", Step::P, Next, 1, "Take their weapon and radio", "", if last("ketamine").is_some() { "Ketamine was given." } else { "They are not fully alert." }, "Field Care 11c", Go::Write(vec![proc(Proc::Disarmed)]));
    }

    // A, antibiotics
    if s.open && !c.meds.iter().any(|m| m.class == MedClass::Antibiotic) {
        if listed {
            l.add("abx", Step::Abx, Next, 5, "", "Open wound: ask a medic which antibiotic", format!("Allergies on the card: {}.", allergy.unwrap_or("")), "Field Care 12", Go::Nothing);
        } else if swallow {
            l.add("abx", Step::Abx, Next, 2, "Cefadroxil 1 g by mouth", "Open wound. Ask a medic for an antibiotic", "All open combat wounds get an antibiotic. Awake and able to swallow. Not with a penicillin or cephalosporin allergy.", "Field Care 12b", Go::Write(vec![med(MedClass::Antibiotic, "Cefadroxil", "1", "g", "PO")]));
        } else {
            l.add("abx", Step::Abx, Next, 3, "Ceftriaxone 2 g, IV, IO or IM", "Open wound. Ask a medic for an antibiotic", "All open combat wounds get an antibiotic, and this casualty should not take pills. Not with a penicillin or cephalosporin allergy.", "Field Care 12c", Go::Meds(MedClass::Antibiotic));
        }
    }

    // W
    if gut && !c.has(Proc::EviscerationCover) {
        l.add("gut", Step::W, Next, 1, "Cover the bowel with something moist and clean", "", "Rinse it. Do not force anything back in. Nothing to eat or drink.", "Field Care 13b", Go::Write(vec![Body::Proc { proc: Proc::EviscerationCover, region: Some(Region::Abdomen), side: None, kind: None, site: None, worked: None }]));
    }
    if (has(Finding::EyeHurt) || c.wounds.iter().any(|w| matches!(w.region, Region::LEye | Region::REye))) && !c.has(Proc::EyeShield) {
        l.add("eye", Step::W, Next, 1, "Check what they see, then a hard eye shield", "", "An eye is hurt. No pressure on it, so no pressure patch.", "Field Care 9", Go::Side(Proc::EyeShield));
    }
    let (burn, _) = c.burn();
    if burn > 20.0 && !c.fluids.iter().any(|f| !f.blood) {
        l.add("burnfluid", Step::W, Next, 3, "Start burn fluids", "Burns over 20%. They need fluids by IV from a medic", format!("Burns about {}% of the body. Percent burned times 10 ml an hour for 40 to 80 kg, and 100 ml an hour more for every 10 kg over 80. Blood for shock comes first.", burn.round()), "Field Care 15e", Go::Nothing);
    }
    let dressed = [Proc::DressingOther, Proc::DressingPressure, Proc::DressingHemostatic, Proc::WoundPacking, Proc::ChestSeal, Proc::EviscerationCover, Proc::EyeShield].iter().any(|p| c.has(*p));
    if !c.wounds.is_empty() && s.open && !dressed {
        l.add("dress", Step::W, Watch, 1, "Dress the wounds, and look for more", "", "Wounds are recorded and no dressing. Check front and back.", "Field Care 13a", Go::Write(vec![proc(Proc::DressingOther)]));
    }
    // S
    if (has(Finding::Fracture) || c.wounds.iter().any(|w| w.kind.as_deref().is_some_and(|k| k.to_lowercase().contains("fracture")) && !trunk(w.region))) && !c.has(Proc::Splint) {
        l.add("splint", Step::S, Next, 2, "Splint it, then feel for a pulse below", "Keep it still. Ask for a splint", "A broken limb is recorded and no splint.", "Field Care 16", Go::Write(vec![proc(Proc::Splint)]));
    }

    // The card itself
    if hurt && s.latest.avpu.is_none() {
        l.add("mind", Step::C, Next, 1, "Record AVPU and the wrist pulse", "", "Together they are the first look for shock.", "Field Care 3d", Go::Vitals);
    } else if hurt && s.latest.pulse.is_none() && !has(Finding::RadialStrong) && !has(Finding::RadialWeak) && !has(Finding::RadialNone) {
        l.add("pulse", Step::C, Watch, 1, "Feel and count the pulse", "", "No pulse is recorded. Weak or missing at the wrist means shock.", "Field Care 6b", Go::Vitals);
    } else if shock && s.at.iter().flatten().max().is_some_and(|a| now - a > 10 * MIN) {
        l.add("again", Step::C, Next, 1, "Check them again", "", format!("Signs of shock, and the last vitals are {} old.", mins(now - s.at.iter().flatten().max().unwrap_or(&now))), "Field Care 6e", Go::Vitals);
    }
    // Steps in guideline order within each level.
    l.out.sort_by_key(|a| a.level);
    l.out
}

/// Things on the card that do not fit together or need care.
pub fn cautions(c: &Card) -> Vec<String> {
    let mut out = vec![];
    if let Some(a) = c.identity.allergies.as_deref().filter(|a| *a != crate::content::NKDA) {
        let a = a.to_lowercase();
        for m in &c.meds {
            let n = m.name.to_lowercase();
            let ceph = ["cefadroxil", "cephalexin", "ceftriaxone", "cefazolin"].iter().any(|x| n.starts_with(x));
            let family = ceph && (a.contains("cephalosporin") || a.contains("penicillin")) || n.starts_with("ertapenem") && a.contains("penicillin") || n.starts_with("moxifloxacin") && a.contains("fluoroquinolone") || (n.starts_with("meloxicam") || n.starts_with("ketorolac") || n.starts_with("ibuprofen")) && (a.contains("nsaid") || a.contains("aspirin")) || a.contains(n.split(' ').next().unwrap_or("-"));
            if family {
                out.push(format!("{} was recorded, and the card lists an allergy: {}. Watch for a reaction and tell a medic.", m.name, c.identity.allergies.as_deref().unwrap_or("")));
            }
        }
    }
    if let (Some(i), Some(m)) = (c.injury_time, c.meds.iter().find(|m| m.name.starts_with("TXA"))) {
        if m.at - i > 3 * HOUR {
            out.push("TXA is recorded more than 3 hours after the injury. Check both times.".into());
        }
    }
    let mut d: Vec<&str> = vec![];
    for m in &c.meds {
        let n = m.name.to_lowercase();
        if n.starts_with("midazolam") || n.starts_with("diazepam") { d.push("benzo") }
        if n.contains("ketamine") || n.starts_with("morphine") || n.starts_with("fentanyl") || n.starts_with("hydromorphone") { d.push("ket") }
    }
    if d.contains(&"benzo") && d.contains(&"ket") {
        out.push("A benzodiazepine is recorded with ketamine or an opioid. The guidelines advise against that. Watch the breathing.".into());
    }
    out
}

/// The side of the chest that is hurt, when only one is.
fn one_side(c: &Card) -> Option<(Side, Region)> {
    let mut r: Vec<Region> = c.wounds.iter().map(|w| w.region).filter(|r| matches!(r, Region::LChest | Region::RChest)).collect();
    r.sort_by_key(|r| r.label());
    r.dedup();
    let back = c.wounds.iter().any(|w| matches!(w.region, Region::UpperBack));
    match r[..] { [Region::LChest] if !back => Some((Side::L, Region::LChest)), [Region::RChest] if !back => Some((Side::R, Region::RChest)), _ => None }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Category {
    pub value: Evac,
    pub why: Vec<String>,
}

/// The evacuation category the card points to, or what is missing before one can be suggested.
/// Definitions: Supplement A, Triage in TCCC, section 2. Examples: Ranger Medic Handbook 2025, page 28.
pub fn category(c: &Card) -> Result<Category, Vec<&'static str>> {
    let s = State::of(c);
    let has = |f| s.has(f);
    let mut u: Vec<String> = vec![];
    let mut add = |yes: bool, t: &str| if yes { u.push(t.into()) };
    if !s.shock.is_empty() { add(true, &format!("signs of shock: {}", s.shock.join(", "))) }
    add(has(Finding::NoLife), "no signs of life recorded");
    add(has(Finding::Bleeding), "bleeding not controlled");
    add(c.has(Proc::TqJunctional) || c.has(Proc::TqTruncal), "bleeding that needed a junctional or truncal tourniquet");
    add(has(Finding::Amputation) || c.wounds.iter().any(|w| w.kind.as_deref().is_some_and(|k| k.eq_ignore_ascii_case("amputation"))), "amputation");
    add(has(Finding::AirwayBlocked) || [Proc::Cric, Proc::EtTube, Proc::Sga].iter().any(|p| c.has(*p)), "airway trouble");
    add(has(Finding::FaceBurn) || c.burns.iter().any(|b| b.1 == Region::Face), "face burned, or smoke breathed in");
    add(c.has(Proc::NeedleD) || c.has(Proc::ChestTube) || c.has(Proc::FingerThoracostomy), "chest decompressed");
    add(has(Finding::BreathHard) || has(Finding::QuietSide), "breathing trouble");
    if let Some(o) = s.latest.spo2.filter(|o| *o < if c.tbi { 92 } else { 90 }) { add(true, &format!("oxygen {o}%")) }
    add(s.open_torso, "a wound to the chest, belly or pelvis");
    add(c.wounds.iter().any(|w| matches!(w.region, Region::Neck | Region::Groin)), "a wound to the neck or groin");
    add(c.tbi, "suspected serious head injury");
    add(has(Finding::Pupils), "unequal or fixed pupils, or posturing");
    if c.tbi || has(Finding::HeadHit) { if let Some(a) = s.latest.avpu.filter(|a| *a != Avpu::A) { add(true, &format!("head injury with AVPU {}", a.letter())) } }
    let (burn, _) = c.burn();
    if burn > 20.0 { add(true, &format!("burns about {}%", burn.round())) }
    add(c.fluids.iter().any(|f| f.blood), "blood was given");
    if !u.is_empty() {
        return Ok(Category { value: Evac::Urgent, why: u });
    }
    let mut p: Vec<String> = vec![];
    let mut add = |yes: bool, t: &str| if yes { p.push(t.into()) };
    add(c.tqs.values().any(|q| q.on()), "a tourniquet is on, bleeding controlled");
    add(c.tqs.values().any(|q| !q.on()) || c.has(Proc::WoundPacking) || c.has(Proc::DressingHemostatic), "heavy bleeding, now controlled");
    add(has(Finding::Fracture) || c.wounds.iter().any(|w| w.kind.as_deref().is_some_and(|k| k.to_lowercase().contains("fracture"))) || c.has(Proc::Splint), "a broken bone");
    add(has(Finding::PelvisHurt) || c.has(Proc::PelvicBinder), "the pelvis may be broken");
    add(has(Finding::EyeHurt) || c.has(Proc::EyeShield) || c.wounds.iter().any(|w| matches!(w.region, Region::LEye | Region::REye)), "an eye is hurt");
    if burn >= 10.0 { add(true, &format!("burns about {}%", burn.round())) }
    add(s.torso, "an injury to the trunk");
    add(has(Finding::HeadHit), "a head injury");
    if !p.is_empty() {
        return Ok(Category { value: Evac::Priority, why: p });
    }
    let mut missing = vec![];
    if c.wounds.is_empty() && c.burns.is_empty() && c.mechanisms.is_empty() && s.found.is_empty() { missing.push("what is hurt") }
    if s.latest.avpu.is_none() { missing.push("AVPU") }
    if s.latest.pulse.is_none() && !has(Finding::RadialStrong) { missing.push("pulse") }
    if missing.is_empty() { Ok(Category { value: Evac::Routine, why: vec!["alert, with a pulse, and nothing recorded that needs more".into()] }) } else { Err(missing) }
}

fn rank(e: Evac) -> u8 {
    match e { Evac::Urgent | Evac::UrgentSurgical => 0, Evac::Priority => 1, Evac::Routine => 2, Evac::Convenience => 3 }
}

/// A category worth putting in front of the person: none is set, or the card has become worse
/// than the one that is. A lower one is never pushed.
pub fn raise(c: &Card) -> Option<Category> {
    category(c).ok().filter(|k| c.evac.is_none_or(|e| rank(k.value) < rank(e)))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    Worse,
    Better,
}

/// Signs that moved enough to matter between the last two readings, at most two hours apart.
pub fn trend(c: &Card) -> Vec<(Way, String)> {
    let mut v: Vec<_> = c.vitals.iter().collect();
    v.sort_by_key(|x| x.1);
    let mut out = vec![];
    let mut look = |name: &str, unit: &str, get: &dyn Fn(&Vitals) -> Option<i32>, judge: &dyn Fn(i32, i32) -> Option<Way>| {
        let s: Vec<(Ms, i32)> = v.iter().filter_map(|x| get(&x.2).map(|n| (x.1, n))).collect();
        if let [.., (t0, a), (t1, b)] = s[..] {
            if t1 - t0 <= 2 * HOUR {
                if let Some(w) = judge(a, b) {
                    out.push((w, format!("{name} {a}{unit} to {b}{unit} in {}", mins(t1 - t0))));
                }
            }
        }
    };
    use Way::*;
    look("Pulse", "", &|v| v.pulse.map(i32::from), &|a, b| if b >= a + 15 && b > 100 || b < 50 && b + 15 <= a { Some(Worse) } else if b + 15 <= a && a > 100 { Some(Better) } else { None });
    look("Systolic", "", &|v| v.sys.map(i32::from), &|a, b| if b + 15 <= a && b < 110 { Some(Worse) } else if b >= a + 10 && a < 100 { Some(Better) } else { None });
    look("Breaths", "", &|v| v.resp.map(i32::from), &|a, b| if b >= a + 6 && b > 20 || b < 10 && b < a { Some(Worse) } else if b + 6 <= a && a > 20 && b >= 10 { Some(Better) } else { None });
    look("Oxygen", "%", &|v| v.spo2.map(i32::from), &|a, b| if b + 3 <= a && b < 95 { Some(Worse) } else if b >= a + 3 && a < 95 { Some(Better) } else { None });
    let n = |v: &Vitals| v.avpu.map(|a| Avpu::ALL.iter().position(|x| *x == a).unwrap_or(0) as i32);
    let s: Vec<(Ms, i32)> = v.iter().filter_map(|x| n(&x.2).map(|n| (x.1, n))).collect();
    if let [.., (t0, a), (t1, b)] = s[..] {
        if a != b && t1 - t0 <= 2 * HOUR {
            let w = |n: i32| Avpu::ALL[n as usize].letter();
            out.push((if b > a { Worse } else { Better }, format!("AVPU {} to {}", w(a), w(b))));
        }
    }
    out
}

/// How they are, in a few lines. Every line comes from the record or a rule above.
pub fn assess(c: &Card, role: &str, now: Ms) -> String {
    let s = State::of(c);
    let mut out: Vec<String> = vec![];
    let (worse, better): (Vec<_>, Vec<_>) = trend(c).into_iter().partition(|t| t.0 == Way::Worse);
    let join = |v: Vec<(Way, String)>| v.into_iter().map(|t| t.1).collect::<Vec<_>>().join("; ");
    if !worse.is_empty() { out.push(format!("Getting worse: {}.", join(worse))) }
    if !better.is_empty() { out.push(format!("Better: {}.", join(better))) }
    if out.is_empty() { out.push(if c.vitals.len() < 2 { "Not enough vitals yet to see a trend.".into() } else { "Vitals are about the same as before.".into() }) }
    if !s.shock.is_empty() { out.push(format!("Signs of shock: {}.", s.shock.join(", "))) }
    out.push(match category(c) {
        Ok(k) => format!("The card points to {}: {}.{}", k.value.label(), k.why.join("; "), match c.evac { Some(e) if rank(e) != rank(k.value) => format!(" It is set to {}.", e.label()), _ => String::new() }),
        Err(m) => format!("No evacuation category to suggest yet. Missing: {}.", m.join(", ")),
    });
    let n = next(c, role, now);
    if !n.is_empty() { out.push(format!("Next: {}.", n.iter().take(3).map(|a| a.title.clone()).collect::<Vec<_>>().join("; "))) }
    out.extend(cautions(c));
    out.join("\n")
}

/// All open casualties, who goes first at the top. A suggested category is marked as such.
pub fn order(cards: &[Card]) -> Vec<(usize, Option<Evac>, bool)> {
    let mut v: Vec<(usize, Option<Evac>, bool)> = cards.iter().enumerate().filter(|(_, c)| !c.closed).map(|(i, c)| match raise(c) {
        Some(k) => (i, Some(k.value), true),
        None => (i, c.evac, false),
    }).collect();
    v.sort_by_key(|(i, e, _)| (e.map_or(9, rank), usize::from(State::of(&cards[*i]).shock.is_empty()), cards[*i].number));
    v
}

/// What this card says about the passage on screen, so that an answer fits the casualty.
pub fn here(c: &Card, cite: &str, now: Ms) -> Vec<String> {
    let s = State::of(c);
    let sec = cite.rsplit(' ').next().unwrap_or("");
    let mut out: Vec<String> = vec![];
    let meds = |pick: &dyn Fn(&str) -> bool| c.meds.iter().filter(|m| pick(&m.name.to_lowercase())).map(|m| format!("{} {} given {} ago", m.name, m.dose_text(), mins(now - m.at))).collect::<Vec<_>>();
    let allergy = || match c.identity.allergies.as_deref() { None => "Allergies are not recorded.".to_string(), Some(a) if a == crate::content::NKDA => "No known drug allergies.".into(), Some(a) => format!("Allergies: {a}. Ask a medic first.") };
    let shock = || if s.shock.is_empty() { "No signs of shock recorded.".to_string() } else { format!("Signs of shock: {}.", s.shock.join(", ")) };
    let is = |p: &str| sec.starts_with(p);
    if !cite.contains("Field Care") { return out }
    if is("3a") || is("6a(2)") || is("6a(3)") || is("6a(4)") {
        for (l, q) in c.tqs.iter().filter(|(_, q)| q.on()) { out.push(format!("Tourniquet on the {} for {}.", l.words(), mins(now - q.applied))) }
        if is("6a(3)") && !c.tqs.is_empty() { out.push(shock()) }
    }
    if is("5") { if let Some(o) = s.latest.spo2 { out.push(format!("Oxygen {o}%.")) } if c.has(Proc::ChestSeal) { out.push("A chest seal is on.".into()) } if c.has(Proc::NeedleD) { out.push("The chest has been needled.".into()) } }
    if is("3d") || is("6b") || is("6e") || is("6f") || is("6c") { out.push(shock()) }
    if is("6d") {
        let t = meds(&|n| n.starts_with("txa"));
        out.push(match (t.first(), c.injury_time) { (Some(t), _) => format!("{t}."), (None, None) => "TXA is not recorded. Neither is the time of injury.".into(), (None, Some(i)) if now - i > 3 * HOUR => format!("Injured {} ago: past the 3 hours.", mins(now - i)), (None, Some(i)) => format!("Injured {} ago, {} left. TXA is not recorded.", mins(now - i), mins(3 * HOUR - (now - i))) });
    }
    if is("8") { out.push(if c.tbi { "A serious head injury is marked.".into() } else { "No serious head injury is marked.".into() }); if let Some(a) = s.latest.avpu { out.push(format!("AVPU {}.", a.letter())) } }
    if is("11") || is("13c") { out.extend(meds(&|n| n.contains("ketamine") || n.starts_with("acetaminophen") || n.starts_with("morphine") || n.starts_with("fentanyl")).into_iter().map(|m| m + ".")); if let Some(p) = s.latest.pain { out.push(format!("Pain {p} of 10.")) } out.push(allergy()) }
    if is("12") || is("9") { out.push(allergy()); let a: Vec<_> = c.meds.iter().filter(|m| m.class == MedClass::Antibiotic).map(|m| format!("{} given {} ago.", m.name, mins(now - m.at))).collect(); if a.is_empty() { out.push("No antibiotic is recorded.".into()) } else { out.extend(a) } }
    if is("14") || is("15") { let b = c.burn().0; if b > 0.0 { out.push(format!("Burns about {}% of the body.", b.ceil())) } }
    out
}
