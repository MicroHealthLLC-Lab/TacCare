//! Walk me through: the TCCC Guidelines (01 May 2026) as a fixed series of questions and
//! actions for one casualty. No model chooses a step here. Who may do what follows the Joint
//! Trauma System "TCCC Skill Sets by Responder Level", master list of 25 January 2024.
//! NOT YET REVIEWED BY A CLINICIAN.
//!
//! The script is ordinary code that asks in order and stops at the first question without an
//! answer. Answers are entries in the record, so a walk can be stopped, resumed, taken back one
//! step, or handed to the next person.
use crate::body::{Limb, Region, Side, View};
use crate::card::{voided, Card};
use crate::content::PILL_PACK;
use crate::model::*;
use crate::spoken::{self, Say};
use std::collections::HashMap;

pub const START: &str = "start";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Ask,
    Do,
    /// Beyond this person's training, or the steps ran out: get someone.
    Medic,
    End,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Number {
    Pain,
    Spo2,
    Pulse,
    Resp,
}

impl Number {
    pub fn range(self) -> (u16, u16) {
        match self {
            Number::Pain => (0, 10),
            Number::Spo2 => (40, 100),
            Number::Pulse => (20, 250),
            Number::Resp => (2, 80),
        }
    }
    pub fn writes(self, n: u16) -> Vec<Body> {
        let mut v = Vitals::default();
        match self {
            Number::Pain => v.pain = Some(n as u8),
            Number::Spo2 => v.spo2 = Some(n),
            Number::Pulse => v.pulse = Some(n),
            Number::Resp => v.resp = Some(n),
        }
        vec![Body::Vitals { v }]
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Choice {
    pub key: String,
    pub label: String,
    /// What goes on the card when this is picked.
    pub writes: Vec<Body>,
    /// Other ways a person may say it.
    pub heard: Vec<&'static str>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Prompt {
    pub id: String,
    pub step: Option<Step>,
    pub kind: Kind,
    pub title: String,
    pub more: String,
    /// Where the guidelines say it, such as "Field Care 3a".
    pub cite: &'static str,
    pub choices: Vec<Choice>,
    pub number: Option<Number>,
    /// Seconds to hold, counted down on screen.
    pub timer: Option<u32>,
}

impl Prompt {
    /// What the phone says aloud.
    pub fn speech(&self) -> String {
        let s = format!("{} {}", self.title, self.more);
        s.trim().to_string()
    }
    pub fn writes(&self, pick: &str) -> Vec<Body> {
        if let (Some(k), Ok(n)) = (self.number, pick.parse::<u16>()) {
            return k.writes(n);
        }
        self.choices.iter().find(|c| c.key == pick).map(|c| c.writes.clone()).unwrap_or_default()
    }
    pub fn label(&self, pick: &str) -> String {
        self.choices.iter().find(|c| c.key == pick).map_or(pick.to_string(), |c| c.label.clone())
    }
    pub fn accepts(&self, pick: &str) -> bool {
        self.choices.iter().any(|c| c.key == pick) || self.number.is_some_and(|k| pick.parse().is_ok_and(|n: u16| (k.range().0..=k.range().1).contains(&n)))
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Walk {
    pub started: bool,
    pub now: Option<Prompt>,
    /// Question, answer, and the entry that holds it.
    pub trail: Vec<(String, String, String)>,
}

/// 1 all service members, 2 combat lifesaver, 3 medic or corpsman, 4 paramedic or provider.
pub fn tier(role: &str) -> u8 {
    match role {
        "cls" => 2,
        "medic" | "corpsman" => 3,
        r if crate::content::is_advanced(r) => 4,
        _ => 1,
    }
}

struct P(Prompt);
fn p(kind: Kind, title: impl Into<String>, more: impl Into<String>, cite: &'static str) -> P {
    P(Prompt { id: String::new(), step: None, kind, title: title.into(), more: more.into(), cite, choices: vec![], number: None, timer: None })
}
fn ask(title: impl Into<String>, more: impl Into<String>, cite: &'static str) -> P {
    p(Kind::Ask, title, more, cite)
}
impl P {
    fn or(mut self, key: &str, label: impl Into<String>, heard: &[&'static str], writes: Vec<Body>) -> P {
        self.0.choices.push(Choice { key: key.into(), label: label.into(), writes, heard: heard.to_vec() });
        self
    }
    fn yes(self, w: Vec<Body>) -> P {
        self.or("yes", "Yes", &["yes", "yeah", "yep", "yup", "affirmative", "correct", "he is", "she is", "they are", "there is"], w)
    }
    fn no(self, w: Vec<Body>) -> P {
        self.or("no", "No", &["no", "nope", "nah", "negative", "none", "he is not", "she is not", "they are not", "there is not", "isn't", "aren't", "doesn't", "don't", "can't"], w)
    }
    fn unsure(self) -> P {
        self.or("unsure", "Not sure", &["not sure", "unsure", "don't know", "do not know", "no idea", "maybe", "can't tell", "cannot tell"], vec![])
    }
    fn number(mut self, n: Number) -> P {
        self.0.number = Some(n);
        self
    }
    fn hold(mut self, secs: u32) -> P {
        self.0.timer = Some(secs);
        self
    }
}

fn proc(p: Proc) -> Body {
    Body::Proc { proc: p, region: None, side: None, kind: None, site: None, worked: None }
}
fn proc_at(p: Proc, region: Option<Region>, side: Option<Side>) -> Body {
    Body::Proc { proc: p, region, side, kind: None, site: None, worked: None }
}
fn note(t: impl Into<String>) -> Body {
    Body::Note { text: t.into() }
}
fn avpu(a: Avpu) -> Vec<Body> {
    vec![Body::Vitals { v: Vitals { avpu: Some(a), ..Default::default() } }]
}

/// Where heavy bleeding can be, and what stops it there.
const PLACES: &[(&str, &str, &[&str])] = &[
    ("LArm", "Left arm", &["left arm", "left hand", "left forearm", "left elbow", "left wrist"]),
    ("RArm", "Right arm", &["right arm", "right hand", "right forearm", "right elbow", "right wrist"]),
    ("LLeg", "Left leg", &["left leg", "left thigh", "left foot", "left knee", "left calf", "left shin", "left lower leg"]),
    ("RLeg", "Right leg", &["right leg", "right thigh", "right foot", "right knee", "right calf", "right shin", "right lower leg"]),
    ("groin", "Groin", &["groin", "crotch", "left groin", "right groin", "hip"]),
    ("armpit", "Armpit or shoulder", &["armpit", "arm pit", "shoulder", "left armpit", "right armpit", "left shoulder", "right shoulder"]),
    ("neck", "Neck", &["neck", "throat"]),
    ("head", "Head or face", &["head", "face", "scalp", "skull"]),
    ("chest", "Chest or back", &["chest", "back", "upper back", "ribs"]),
    ("belly", "Belly or pelvis", &["belly", "stomach", "abdomen", "gut", "pelvis", "buttock"]),
];

fn limb(key: &str) -> Option<Limb> {
    Some(match key { "LArm" => Limb::LArm, "RArm" => Limb::RArm, "LLeg" => Limb::LLeg, "RLeg" => Limb::RLeg, _ => return None })
}

struct W<'a> {
    a: &'a HashMap<String, (String, String)>,
    /// The card as it was when the walk began.
    card: &'a Card,
    /// The card as it is now, for advice only. Which questions come never depends on it.
    full: &'a dyn Fn() -> Card,
    /// Where the bleeding being treated is, as the note about it says.
    place: String,
    tier: u8,
    clock: &'a dyn Fn(Ms) -> String,
    now: Ms,
    step: Option<Step>,
    /// Limbs with a tourniquet on, as far as this walk knows.
    on: Vec<Limb>,
    out: Walk,
}

impl W<'_> {
    /// The answer, or `None` to stop here and ask.
    fn q(&mut self, id: impl Into<String>, p: P) -> Option<String> {
        let id = id.into();
        let p = Prompt { step: self.step, id: id.clone(), ..p.0 };
        match self.a.get(&id).filter(|a| p.accepts(&a.0)) {
            Some((pick, event)) => {
                self.out.trail.push((p.title.clone(), p.label(pick), event.clone()));
                Some(pick.clone())
            }
            None => {
                self.out.now = Some(p);
                None
            }
        }
    }
    fn yes(&mut self, id: impl Into<String>, p: P) -> Option<bool> {
        Some(self.q(id, p)? == "yes")
    }
    /// One thing to do. True when it was done.
    fn act(&mut self, id: impl Into<String>, title: impl Into<String>, more: impl Into<String>, cite: &'static str, w: Vec<Body>) -> Option<bool> {
        self.act_for(id, title, more, cite, w, None)
    }
    fn act_for(&mut self, id: impl Into<String>, title: impl Into<String>, more: impl Into<String>, cite: &'static str, w: Vec<Body>, hold: Option<u32>) -> Option<bool> {
        let mut q = p(Kind::Do, title, more, cite).or("done", "Done", &["done", "finished", "complete", "completed", "ok", "okay", "got it", "it's on", "it is on", "next", "already done", "i did"], w).or("cant", "I can't", &["can't", "cannot", "can not", "unable", "don't have", "do not have", "skip"], vec![]);
        q.0.timer = hold;
        Some(self.q(id, q)? == "done")
    }
    fn medic(&mut self, id: impl Into<String>, title: impl Into<String>, more: impl Into<String>, cite: &'static str) -> Option<()> {
        self.q(id, p(Kind::Medic, title, more, cite).or("next", "Keep going", &["next", "keep going", "continue", "ok", "okay", "done"], vec![])).map(|_| ())
    }

    /// Hemostatic gauze and pressure, with one change of dressing.
    fn pack(&mut self, id: &str, place: &str, what: Vec<Body>) -> Option<bool> {
        if self.act_for(format!("{id}.pack"), format!("Pack the {place} wound with Combat Gauze. Press hard."), "Push the gauze right down to where it is bleeding. Hold hard pressure for 3 minutes. Do not lift to look.", "Field Care 3b", what.clone(), Some(180))? {
            if self.stopped(&format!("{id}.packok"))? {
                return Some(true);
            }
            self.act_for(format!("{id}.repack"), "Take the gauze out. Pack it again with a fresh one.", "Same kind or a different kind. Press hard for another 3 minutes. Leave XStat in if you used it, and pack over it.", "Field Care 3b", what, Some(180))?;
            if self.stopped(&format!("{id}.repackok"))? {
                return Some(true);
            }
        }
        self.medic(format!("{id}.help"), "Keep pressing. Get a medic now.", "Do not let go of the pressure while you wait.", "Field Care 3b")?;
        Some(false)
    }
    /// Only for the question on screen: answered ones are not written again.
    fn was_bleeding(&self, id: &str) -> bool {
        !self.a.contains_key(id) && crate::finding::standing(&(self.full)().notes).iter().any(|f| f.0 == crate::finding::Finding::Bleeding)
    }
    fn stopped(&mut self, id: &str) -> Option<bool> {
        // Without this the card would go on saying that it bleeds.
        let dry = vec![note(format!("Bleeding stopped: {}", self.place))];
        self.yes(id, ask("Has the bleeding stopped?", "", "Field Care 3a").or("yes", "Yes, stopped", &["yes", "yeah", "yep", "stopped", "it stopped", "bleeding stopped", "has stopped", "affirmative"], dry).or("no", "No, still bleeding", &["no", "nope", "negative", "still bleeding", "not stopped", "hasn't stopped", "has not stopped", "didn't stop", "did not stop"], vec![]))
    }
    /// A tourniquet, a second one beside it, then packing.
    fn tourniquet(&mut self, id: &str, l: Limb) -> Option<()> {
        let w = l.words();
        self.place = w.to_string();
        let on = vec![Body::Tq { limb: l, action: TqAction::Applied, kind: None }];
        if !self.act(format!("{id}.tq"), format!("Put a tourniquet on the {w}."), "On the skin, 2 to 3 inches above the bleeding. Tighten it until the bleeding stops.", "Field Care 3a", on.clone())? {
            return self.pack(id, w, vec![proc(Proc::WoundPacking), proc(Proc::DressingHemostatic)]).map(|_| ());
        }
        if !self.on.contains(&l) {
            self.on.push(l);
        }
        if self.stopped(&format!("{id}.tqok"))? {
            return Some(());
        }
        if self.act(format!("{id}.tq2"), "Put a second tourniquet right beside the first.", "Side by side. Tighten it until the bleeding stops.", "Field Care 3a", on)? && self.stopped(&format!("{id}.tq2ok"))? {
            return Some(());
        }
        self.pack(id, w, vec![proc(Proc::WoundPacking), proc(Proc::DressingHemostatic)]).map(|_| ())
    }

    fn under_fire(&mut self) -> Option<()> {
        if !self.yes("fire", ask("Are you still under fire?", "", "Under Fire 1").yes(vec![]).no(vec![]))? {
            return Some(());
        }
        self.act("cover", "Return fire. Take cover.", "", "Under Fire 1", vec![])?;
        if self.yes("f.burn", ask("Is the casualty on fire, or in something burning?", "", "Under Fire 5").yes(vec![]).no(vec![]))? {
            self.act("f.out", "Get them out. Put the fire out.", "Do whatever it takes to stop the burning.", "Under Fire 5", vec![])?;
        }
        let mut q = ask("Is an arm or leg bleeding badly?", "Pick the worst one.", "Under Fire 6");
        for k in &PLACES[..4] {
            q = q.or(k.0, k.1, k.2, vec![]);
        }
        let pick = self.q("f.limb", q.or("no", "No", &["no", "nope", "negative", "none"], vec![]))?;
        if let Some(l) = limb(&pick) {
            self.act("f.tq", format!("Tourniquet on the {}, high and tight.", l.words()), "Over the uniform, as high as it goes. If they can do it themselves, tell them to.", "Under Fire 6", vec![Body::Tq { limb: l, action: TqAction::Applied, kind: None }])?;
        }
        self.act("f.move", "Move to cover.", "If they can move, tell them to. If not, drag or carry them when you can.", "Under Fire 3", vec![])?;
        self.q("f.safe", ask("Safe enough to treat?", "I will wait. Tap when you are behind cover.", "Field Care 1").or("yes", "Yes, go on", &["yes", "yeah", "yep", "go", "go on", "safe", "we are safe", "affirmative"], vec![]))?;
        Some(())
    }

    /// Every heavy bleed, one after another. Fills in the limbs that bled.
    fn bleeding(&mut self, limbs: &mut Vec<Limb>) -> Option<()> {
        self.step = Some(Step::M);
        // A tourniquet that is already on comes first: is it working?
        let on: Vec<(Limb, Ms)> = self.card.tqs.iter().filter(|t| t.1.on()).map(|(l, t)| (*l, t.applied)).collect();
        for (l, at) in on {
            let id = format!("m.had.{l:?}");
            limbs.push(l);
            self.on.push(l);
            let title = format!("The card shows a tourniquet on the {} since {}. Has the bleeding stopped?", l.words(), (self.clock)(at));
            if !self.yes(&id, ask(title, "", "Field Care 6a").yes([Body::Tq { limb: l, action: TqAction::Reassessed, kind: None }].into_iter().chain(self.was_bleeding(&id).then(|| note(format!("Bleeding stopped: {}", l.words())))).collect()).no(vec![]))? {
                self.tourniquet(&id, l)?;
            }
        }
        if let Some(l) = self.a.get("f.limb").and_then(|a| limb(&a.0)).filter(|_| self.a.get("f.tq").is_some_and(|a| a.0 == "done")) {
            for v in [&mut *limbs, &mut self.on] {
                if !v.contains(&l) {
                    v.push(l);
                }
            }
            self.place = l.words().to_string();
            if !self.stopped("m.fire")? {
                self.tourniquet("m.fire", l)?;
            }
        }
        for n in 1..=8 {
            let first = n == 1 && limbs.is_empty();
            let id = format!("m{n}");
            let more = "Blood that spurts, pools or soaks through. Check neck, armpits, groin, arms, legs and back.";
            let a = self.q(&id, ask(if first { "Is there heavy bleeding?" } else { "Is there heavy bleeding anywhere else?" }, more, "Field Care 3a").yes(vec![]).no(vec![]).unsure())?;
            if a == "no" {
                break;
            }
            if a == "unsure" {
                self.act(format!("{id}.look"), "Look and feel for blood.", "Run your hands over the neck, armpits, groin, arms, legs and back. Check your hands for blood after each.", "Field Care 3a", vec![])?;
                continue;
            }
            let mut q = ask("Where is it bleeding?", "Worst one first.", "Field Care 3");
            for (k, label, heard) in PLACES {
                q = q.or(k, *label, heard, vec![note(format!("Heavy bleeding: {}", label.to_lowercase()))]);
            }
            let at = self.q(format!("{id}.where"), q)?;
            self.place = PLACES.iter().find(|p| p.0 == at).map_or(at.clone(), |p| p.1.to_lowercase());
            if let Some(l) = limb(&at) {
                if !limbs.contains(&l) {
                    limbs.push(l);
                }
                self.tourniquet(&id, l)?;
                continue;
            }
            let packed = |r: Option<Region>| vec![proc_at(Proc::WoundPacking, r, None), proc_at(Proc::DressingHemostatic, r, None)];
            match at.as_str() {
                "groin" | "armpit" => {
                    let r = (at == "groin").then_some(Region::Groin);
                    if self.tier >= 3 && self.act(format!("{id}.junc"), "Put on a junctional tourniquet, if you have one ready.", "Do not wait for it. While it is being made ready, pack and press.", "Field Care 3b", vec![Body::Proc { proc: Proc::TqJunctional, region: r, side: None, kind: None, site: Some(at.clone()), worked: None }])? && self.stopped(&format!("{id}.juncok"))? {
                        continue;
                    }
                    self.pack(&id, &at, packed(r))?;
                }
                "neck" => {
                    self.pack(&id, "neck", packed(Some(Region::Neck)))?;
                    self.act(format!("{id}.watch"), "Watch the neck and the breathing.", "A growing lump can close the airway. If you see one, call a medic at once.", "Field Care 3c", vec![])?;
                }
                "head" => {
                    self.act_for(format!("{id}.head"), "Lay Combat Gauze on the wound. Press gently.", "Do not push anything into a skull wound. Keep pressure off the eyes.", "Field Care 8e", vec![proc_at(Proc::DressingHemostatic, Some(Region::Head), None)], Some(180))?;
                    if !self.stopped(&format!("{id}.headok"))? {
                        self.medic(format!("{id}.help"), "Keep gentle pressure on. Get a medic now.", "", "Field Care 8e")?;
                    }
                }
                _ => {
                    let chest = at == "chest";
                    self.act_for(format!("{id}.torso"), "Put Combat Gauze on the bleeding and press hard.", if chest { "We will seal any hole in the chest in a moment." } else { "Hold for 3 minutes. Do not push guts back in." }, "Field Care 3b", vec![proc_at(Proc::DressingHemostatic, (!chest).then_some(Region::Abdomen), None)], Some(180))?;
                    if !self.stopped(&format!("{id}.torsook"))? {
                        self.medic(format!("{id}.help"), "Keep pressing. Get a medic now.", "", "Field Care 3b")?;
                    }
                }
            }
        }
        Some(())
    }

    fn torso_hurt(&self) -> bool {
        self.card.wounds.iter().any(|w| w.region.is_chest() || matches!(w.region, Region::Abdomen | Region::LowerBack))
    }

    fn script(&mut self) -> Option<()> {
        let t = self.tier;
        self.under_fire()?;
        let mut limbs = vec![];
        self.bleeding(&mut limbs)?;
        if !self.on.is_empty() {
            let w = self.on.iter().map(|l| l.words()).collect::<Vec<_>>().join(", ");
            self.act("m.mark", "Write the time on the tourniquet.", format!("Use a permanent marker. The card already has the time: {w}."), "Field Care 6a", vec![])?;
        }

        // Awake, and a pulse at the wrist: the first look for shock.
        let mut q = ask("Talk to them. How do they respond?", "If they do not answer, tap the shoulder, then pinch hard.", "Field Care 3d");
        for (k, l, h, a) in [("A", "Awake and talking", &["awake", "alert", "talking", "awake and talking", "fine", "normal"][..], Avpu::A), ("V", "Only when I speak", &["voice", "when i speak", "responds to voice", "to voice", "confused"][..], Avpu::V), ("P", "Only to pain", &["pain", "to pain", "responds to pain", "only pain"][..], Avpu::P), ("U", "Not at all", &["nothing", "not at all", "unresponsive", "unconscious", "no response", "out cold", "no"][..], Avpu::U)] {
            q = q.or(k, l, h, avpu(a));
        }
        let mind = self.q("avpu", q)?;
        let pulse = self.q("radial", ask("Feel for a pulse at the wrist.", "Thumb side, two fingers.", "Field Care 3d").or("strong", "Strong", &["strong", "good", "normal", "yes"], vec![note("Radial pulse strong")]).or("weak", "Weak", &["weak", "faint", "thready"], vec![note("Radial pulse weak")]).or("none", "None", &["none", "no", "no pulse", "absent", "nothing", "can't feel", "cannot feel"], vec![note("Radial pulse absent")]))?;

        if mind == "U" && pulse == "none" && !self.yes("life", ask("Any breathing, or a pulse in the neck?", "Look at the chest. Feel beside the windpipe for 10 seconds.", "Field Care 17").yes(vec![]).no(vec![note("No breathing, no pulse, no response")]))? {
            return self.arrest();
        }

        let torn = if limbs.is_empty() { false } else { self.yes("torn", ask("Is an arm or leg torn off, fully or partly?", "", "Field Care 6a").yes(vec![note("Amputation, full or partial")]).no(vec![]))? };
        let mut mech = self.card.mechanisms.iter().copied().collect::<Vec<_>>();
        if mech.is_empty() {
            let mut q = ask("What hurt them?", "", "Field Care 18c");
            for (m, l, h) in [(Mechanism::Gsw, "Gunshot", &["gunshot", "shot", "bullet", "gun", "shot wound", "chat wound", "gun shot"][..]), (Mechanism::Ied, "IED", &["ied", "i e d", "bomb", "explosion", "blast"][..]), (Mechanism::Grenade, "Grenade", &["grenade"][..]), (Mechanism::Artillery, "Artillery", &["artillery", "mortar", "shrapnel", "shelling"][..]), (Mechanism::Landmine, "Landmine", &["landmine", "land mine", "mine"][..]), (Mechanism::Rpg, "RPG", &["rpg", "rocket", "r p g"][..]), (Mechanism::Mvc, "Vehicle crash", &["vehicle", "crash", "rollover", "car"][..]), (Mechanism::Fall, "Fall", &["fall", "fell"][..]), (Mechanism::Blunt, "Hit by something", &["hit", "blunt", "crushed"][..]), (Mechanism::Burn, "Burn", &["burn", "burned", "fire"][..])] {
                q = q.or(&format!("{m:?}"), l, h, vec![Body::Mechanism { value: m, on: true, text: None }]);
            }
            let k = self.q("mech", q.or("other", "Something else", &["something else", "other", "don't know", "not sure"], vec![]))?;
            mech.extend(Mechanism::ALL.into_iter().filter(|m| format!("{m:?}") == k));
        }
        let blast = mech.iter().any(|m| matches!(m, Mechanism::Artillery | Mechanism::Grenade | Mechanism::Ied | Mechanism::Landmine | Mechanism::Rpg));
        let blunt = mech.iter().any(|m| matches!(m, Mechanism::Blunt | Mechanism::Fall | Mechanism::Mvc));
        let shock = pulse != "strong" || mind != "A";

        self.step = Some(Step::A);
        if mind == "A" {
            self.act("a.sit", "Let them sit or lean however they breathe best.", "Do not force them to lie flat.", "Field Care 4c", vec![])?;
        } else {
            self.act("a.roll", "Roll them onto their side. Tilt the head back.", "Recovery position, chin away from the chest.", "Field Care 4d", vec![proc(Proc::AirwayPosition)])?;
        }
        if self.yes("a.clear", ask("Is the airway clear?", "Look in the mouth. Listen for snoring, gurgling or no air at all.", "Field Care 4a").or("yes", "Clear", &["yes", "clear", "it's clear", "good", "affirmative"], vec![proc(Proc::AirwayIntact)]).or("no", "Not clear", &["no", "not clear", "blocked", "gurgling", "snoring", "isn't clear", "negative"], vec![]))? {
        } else {
            self.act("a.suck", "Clear out what you can see. Use suction if you have it.", "Blood, teeth, dirt. Let an awake casualty lean forward so it drains.", "Field Care 4e", vec![])?;
            if !self.yes("a.clear2", ask("Is the airway clear now?", "", "Field Care 4f").or("yes", "Clear", &["yes", "clear", "it's clear", "good"], vec![proc(Proc::AirwayIntact)]).or("no", "Still not clear", &["no", "not clear", "still not clear", "blocked", "negative"], vec![]))? {
                if t >= 3 {
                    self.act("a.cric", "Do a surgical cric.", "Cuffed airway, 6 to 7 mm inside, under 10 mm outside, 5 to 8 cm long. Lidocaine if they are awake. Confirm with continuous end-tidal CO2.", "Field Care 4f", vec![proc(Proc::Cric)])?;
                } else {
                    self.medic("a.help", "They need a surgical airway. Get a medic now.", "Keep them on their side, or leaning forward if awake.", "Field Care 4f")?;
                }
            }
        }

        self.step = Some(Step::R);
        let hole = self.q("r.hole", ask("Is there a hole in the chest?", "Check front, back, sides and armpits. Open the shirt.", "Field Care 5b").or("L", "Left side", &["left", "left side", "left chest"], vec![Body::Wound { region: Region::LChest, view: View::Front, mechanism: None, kind: Some("Open chest wound".into()) }]).or("R", "Right side", &["right", "right side", "right chest"], vec![Body::Wound { region: Region::RChest, view: View::Front, mechanism: None, kind: Some("Open chest wound".into()) }]).or("both", "Both sides", &["both", "both sides"], [Region::LChest, Region::RChest].map(|region| Body::Wound { region, view: View::Front, mechanism: None, kind: Some("Open chest wound".into()) }).to_vec()).no(vec![]))?;
        let sides: Vec<Side> = match hole.as_str() { "L" => vec![Side::L], "R" => vec![Side::R], "both" => vec![Side::L, Side::R], _ => vec![] };
        let mut sealed = self.card.procs.iter().any(|p| p.proc == Proc::ChestSeal);
        if !sides.is_empty() {
            if t >= 2 {
                sealed |= self.act("r.seal", if sides.len() == 2 { "Put a chest seal on each hole." } else { "Put a chest seal over the hole." }, "Vented if you have it. If not, one without a vent. Wipe the skin dry first. Then keep watching the breathing.", "Field Care 5b", sides.iter().map(|s| proc_at(Proc::ChestSeal, None, Some(*s))).collect())?;
            } else {
                self.medic("r.sealhelp", "This needs a chest seal. Get a combat lifesaver or medic now.", "", "Field Care 5b")?;
            }
        }
        let torso = !sides.is_empty() || blast || self.torso_hurt() || self.yes("r.hit", ask("Did the chest or belly take a hard hit, or any wound?", "", "Field Care 5a").yes(vec![]).no(vec![]))?;
        if torso {
            let a = self.q("r.tp", ask("Any of these?", "Breathing is hard and getting worse. Breathing is very fast. One side of the chest has no breath sounds. Oxygen is under 90. They are in shock.", "Field Care 5a").yes(vec![]).no(vec![]).unsure())?;
            if a == "yes" || a == "unsure" && shock {
                self.decompress(&sides, sealed)?;
            }
        }
        let ox = self.q("r.ox", ask("Put the oxygen clip on a finger. What does it read?", "It can be wrong in shock or when the hand is cold.", "Field Care 5c").number(Number::Spo2).or("none", "No clip", &["no clip", "don't have", "do not have", "none", "no reading", "skip"], vec![]))?;
        if ox.parse::<u16>().is_ok_and(|n| n < 90) {
            if t >= 2 {
                self.act("r.bvm", "Put in a nose airway. Breathe for them with the bag.", "Only if they cannot breathe well enough on their own. Use the right size airway and a 1000 ml bag and mask. Give oxygen if you have it.", "Field Care 5e", vec![proc(Proc::Npa), proc(Proc::Bvm)])?;
            }
            self.medic("r.oxhelp", "Oxygen is low. Tell a medic now.", "", "Field Care 5e")?;
        }

        self.step = Some(Step::C);
        if blast || blunt || torn {
            let legs = torn && limbs.iter().any(|l| matches!(l, Limb::LLeg | Limb::RLeg));
            if legs || mind == "U" || shock || self.yes("c.pelvis", ask("Does the pelvis hurt, or look broken?", "Ask them. Do not rock the hips.", "Field Care 6a").yes(vec![]).no(vec![]))? {
                if t >= 3 {
                    self.act("c.binder", "Put on a pelvic binder.", "", "Field Care 6a", vec![proc_at(Proc::PelvicBinder, Some(Region::Pelvis), None)])?;
                } else {
                    self.medic("c.binderhelp", "The pelvis may be broken. They need a pelvic binder from a medic.", "Move them as little as you can.", "Field Care 6a")?;
                }
            }
        }
        for l in self.on.clone() {
            self.recheck_tq(l, shock, torn)?;
        }
        if shock {
            if t >= 3 {
                self.act("c.iv", "Start an IV or saline lock, 18 gauge.", "If you cannot get one quickly, go IO.", "Field Care 6c", vec![proc(Proc::IvAccess)])?;
                self.act("c.txa", "Give TXA, 2 grams, slow IV or IO push.", "Only within 3 hours of the injury. For severe bleeding, shock, major amputation, torso wounds, or a serious head injury.", "Field Care 6d", vec![Body::Med { class: MedClass::Other, name: "TXA".into(), dose: Some("2".into()), unit: Some("g".into()), route: Some("IV".into()) }])?;
                self.medic("c.blood", "They need blood now, if your unit's protocol allows it.", "Cold stored low titer O whole blood first. Check again after each unit. Stop when the wrist pulse is back, they are clearer, or systolic is 100. After the first unit give 1 gram of calcium: 30 ml calcium gluconate 10%, or 10 ml calcium chloride 10%.", "Field Care 6e")?;
            } else {
                self.medic("c.shock", "These are signs of shock. Get a medic now. They may need blood.", "Check every tourniquet and dressing again while you wait.", "Field Care 6b")?;
            }
        }

        self.step = Some(Step::H);
        self.act("h.warm", "Keep them warm.", "Get something under them, off the ground. Take off wet clothes. Heat blanket on the chest and under the arms, not touching skin. Then wrap them up.", "Field Care 7", vec![proc(Proc::Hypothermia)])?;
        let head = self.yes("h.head", ask("Did they take a blow or wound to the head?", "", "Field Care 8").yes(vec![]).no(vec![]))?;
        let mut tbi = false;
        if head && !self.yes("h.obey", ask("Ask for a thumbs up, or two fingers. Can they do it?", "", "Field Care 8b").yes(vec![]).no(vec![]))? {
            tbi = self.yes("h.ten", ask("Is it more than 10 minutes since they were hurt?", "", "Field Care 8b").yes(vec![Body::Tbi { on: true }]).no(vec![note("Head injury, not following commands. Check again at 10 minutes.")]))?;
            if tbi {
                if pulse == "strong" {
                    self.act("h.raise", "Raise the head and upper body.", "More than 30 degrees. Head facing forward. Loosen any collar.", "Field Care 8c", vec![])?;
                }
                self.medic("h.help", "This may be a serious brain injury. Get them out as soon as you can.", "Surgery within 5 hours helps. Keep oxygen at 92 or higher. Check them every 5 to 10 minutes.", "Field Care 8b")?;
                if self.yes("h.pupil", ask("Is one pupil bigger than the other, or is the body stiffening?", "", "Field Care 8d").yes(vec![note("Unequal or fixed pupils, or posturing")]).no(vec![]))? {
                    self.medic("h.hern", "Tell a medic now. Pressure is building in the head.", if t >= 3 { "Hypertonic saline, 250 ml of 3% or 5%, or 30 ml of 23.4%, IV or IO over at least 10 minutes, then a flush. Repeat once at 20 minutes if there is no response." } else { "" }, "Field Care 8d")?;
                }
            }
        }
        self.step = Some(Step::W);
        let eye = self.q("w.eye", ask("Is an eye hurt?", "", "Field Care 9").or("L", "Left eye", &["left", "left eye"], vec![]).or("R", "Right eye", &["right", "right eye"], vec![]).or("both", "Both", &["both", "both eyes"], vec![]).no(vec![]))?;
        let eyes: &[Side] = match eye.as_str() { "L" => &[Side::L], "R" => &[Side::R], "both" => &[Side::L, Side::R], _ => &[] };
        if !eyes.is_empty() {
            self.act("w.see", "Check what they can see.", "Can they read, count fingers, or see light? Say it, and it goes on the card.", "Field Care 9", vec![])?;
            self.act("w.shield", "Cover the eye with a hard eye shield.", "No pressure on the eye. Do not use a pressure patch.", "Field Care 9", eyes.iter().map(|s| proc_at(Proc::EyeShield, Some(if *s == Side::L { Region::LEye } else { Region::REye }), Some(*s))).collect())?;
        }
        // Before any pill: an open belly means nothing by mouth.
        let gut = self.yes("w.gut", ask("Are guts showing?", "", "Field Care 13b").yes(vec![Body::Wound { region: Region::Abdomen, view: View::Front, mechanism: None, kind: Some("Evisceration".into()) }]).no(vec![]))?;
        if gut {
            self.act("w.cover", "Rinse with clean water. Cover with something wet and clean.", "A moist dressing, or clear plastic taped down. Do not push anything back in by force. Nothing to eat or drink.", "Field Care 13b", vec![proc_at(Proc::EviscerationCover, Some(Region::Abdomen), None)])?;
        }

        self.step = Some(Step::P);
        let swallow = mind == "A" && !gut && !tbi;
        let pain = if mind == "A" { self.q("p.pain", ask("How bad is the pain, 0 to 10?", "Ask them.", "Field Care 11").number(Number::Pain).or("none", "Can't say", &["can't say", "cannot say", "don't know", "won't say"], vec![]))? } else { "none".into() };
        let wound = !limbs.is_empty() || !sides.is_empty() || gut || !eyes.is_empty() || !self.card.wounds.is_empty() || self.yes("p.wound", ask("Is there any open wound?", "", "Field Care 12").yes(vec![]).no(vec![]))?;
        let hurts = pain.parse::<u16>().map_or(mind != "A", |n| n > 0);
        let mut safe = true;
        if hurts || wound {
            safe = match self.card.identity.allergies.as_deref() {
                Some(a) if a == crate::content::NKDA => true,
                Some(a) => {
                    self.medic("p.allergy", format!("The card lists allergies: {a}."), "Ask a medic before giving any drug.", "Field Care 11")?;
                    false
                }
                None => {
                    let a = self.q("p.ask", ask("Any drug allergies?", if mind == "A" { "Ask them. Check the dog tags too." } else { "They cannot tell you. Check the dog tags." }, "Field Care 11").or("no", "None", &["no", "none", "nope", "no allergies", "negative", "nkda"], vec![Body::Identity { id: Identity { allergies: Some(crate::content::NKDA.into()), ..Default::default() } }]).or("yes", "Yes", &["yes", "yeah", "yep", "allergic"], vec![note("Has a drug allergy. Find out which.")]).unsure())?;
                    if a == "yes" {
                        self.medic("p.stop", "Ask a medic before giving any drug.", "", "Field Care 11")?;
                    }
                    a != "yes"
                }
            };
        }
        if safe && hurts {
            if swallow {
                let pills = PILL_PACK.iter().map(|m| Body::Med { class: m.class, name: m.name.into(), dose: Some(m.dose.into()), unit: Some(m.unit.into()), route: Some(m.route.into()) }).collect();
                if self.yes("p.took", ask("Have they already taken their wound pill pack?", "", "Field Care 11b").yes(vec![note("Pill pack taken before this check")]).no(vec![]))? {
                } else {
                    self.act("p.pack", "Give the wound pill pack for pain.", "Acetaminophen 1300 mg, meloxicam 15 mg and suzetrigine 100 mg, by mouth. Done writes these doses. If you gave anything else, change it on the card.", "Field Care 11a", pills)?;
                }
            }
            if t >= 3 {
                let k = |d: &str, r: &str| vec![Body::Med { class: MedClass::Analgesic, name: "Ketamine".into(), dose: Some(d.into()), unit: Some("mg".into()), route: Some(r.into()) }, proc(Proc::Disarmed)];
                self.q("p.ket", ask("If they cannot fight on: ketamine. Which did you give?", "Take their weapon first. IV or IO goes in slowly, over 1 minute. Can be repeated every 30 minutes. Watch airway and breathing. Take care with a head injury.", "Field Care 11b").or("IM", "100 mg IM", &["hundred", "i m", "100", "im"], k("100", "IM")).or("IN", "50 mg nose", &["fifty", "nose", "50", "nasal"], k("50", "IN")).or("IV", "25 mg IV", &["twenty five", "i v", "25", "iv"], k("25", "IV")).or("none", "None", &["none", "no", "not needed", "skip"], vec![]))?;
            } else if !swallow || pain.parse::<u16>().is_ok_and(|n| n >= 7) {
                self.medic("p.more", "For stronger pain relief, ask a medic.", if swallow { "" } else { "Give nothing by mouth." }, "Field Care 11b")?;
            }
        }

        self.step = Some(Step::Abx);
        if wound && safe {
            if swallow && t >= 2 && pulse == "strong" {
                self.act("x.oral", "Give cefadroxil, 1 gram, by mouth.", "One dose a day. Not if they are allergic to penicillin or cephalosporins: ask a medic.", "Field Care 12b", vec![Body::Med { class: MedClass::Antibiotic, name: "Cefadroxil".into(), dose: Some("1".into()), unit: Some("g".into()), route: Some("PO".into()) }])?;
            } else if t >= 3 {
                self.act("x.shot", "Give ceftriaxone, 2 grams, IV, IO or IM.", "Once a day. Done writes IV. If you used another route, change it on the card.", "Field Care 12c", vec![Body::Med { class: MedClass::Antibiotic, name: "Ceftriaxone".into(), dose: Some("2".into()), unit: Some("g".into()), route: Some("IV".into()) }])?;
            } else {
                self.medic("x.help", "They need an antibiotic. Ask a medic.", "", "Field Care 12")?;
            }
        }

        self.step = Some(Step::W);
        for n in 1..=8 {
            let id = format!("w{n}");
            let mut q = ask(if n == 1 { "Roll and check. Any wound not dressed yet?" } else { "Any other wound not dressed?" }, "Front and back, head to toe.", "Field Care 14");
            for (r, l, h) in [(None, "Left arm", &["left arm", "left hand", "left forearm"][..]), (None, "Right arm", &["right arm", "right hand", "right forearm"][..]), (None, "Left leg", &["left leg", "left thigh", "left foot"][..]), (None, "Right leg", &["right leg", "right thigh", "right foot"][..]), (Some(Region::Head), "Head", &["head", "scalp"][..]), (Some(Region::Face), "Face", &["face", "jaw"][..]), (Some(Region::Neck), "Neck", &["neck"][..]), (Some(Region::Abdomen), "Belly", &["belly", "stomach", "abdomen"][..]), (Some(Region::UpperBack), "Upper back", &["upper back", "back"][..]), (Some(Region::LowerBack), "Lower back", &["lower back"][..]), (Some(Region::Buttocks), "Buttocks", &["buttocks", "buttock", "butt"][..])] {
                q = q.or(l, l, h, match r { Some(region) => vec![Body::Wound { region, view: if matches!(region, Region::UpperBack | Region::LowerBack | Region::Buttocks) { View::Back } else { View::Front }, mechanism: None, kind: Some("Wound".into()) }], None => vec![note(format!("Wound: {}", l.to_lowercase()))] });
            }
            let at = self.q(&id, q.or("no", "No more", &["no", "none", "nope", "no more", "that's all", "negative"], vec![]))?;
            if at == "no" {
                break;
            }
            if at == "Upper back" && t >= 2 {
                self.act(format!("{id}.seal"), "A hole there can reach the lung. Put a chest seal on it.", "Vented if you have it.", "Field Care 5b", vec![proc_at(Proc::ChestSeal, Some(Region::UpperBack), None)])?;
            } else {
                let region = [("Head", Region::Head), ("Face", Region::Face), ("Neck", Region::Neck), ("Belly", Region::Abdomen), ("Lower back", Region::LowerBack), ("Buttocks", Region::Buttocks)].iter().find(|r| r.0 == at).map(|r| r.1);
                self.act(format!("{id}.dress"), format!("Dress the {} wound.", at.to_lowercase()), if at == "Head" { "Cover it. Do not push anything into a skull wound." } else { "" }, "Field Care 13a", vec![proc_at(Proc::DressingOther, region, None)])?;
            }
        }
        if mech.contains(&Mechanism::Burn) || self.yes("b.any", ask("Any burns?", "", "Field Care 15").yes(vec![]).no(vec![]))? {
            self.act("b.cover", "Cover the burns with dry, clean dressings.", "Mark the burned parts on the Body screen: it works out the percentage. Burned skin loses heat fast, so wrap them up.", "Field Care 15d", vec![note("Burns covered with dry dressings")])?;
            if self.yes("b.face", ask("Is the face burned, or were they burned in a closed space?", "", "Field Care 15b").yes(vec![note("Face burned, or burned in a closed space")]).no(vec![]))? {
                self.medic("b.air", "The airway can swell shut. Get a medic now.", "Keep checking the breathing and the oxygen.", "Field Care 15b")?;
            }
            if self.yes("b.big", ask("Is more than a fifth of the body burned?", "One whole arm is 9 percent. One whole leg is 18. The front of the body is 18.", "Field Care 15e").yes(vec![]).no(vec![]))? {
                self.medic("b.fluid", if t >= 3 { "Start burn fluids." } else { "They need fluids by IV. Get a medic." }, if t >= 3 { "Percent burned times 10 ml an hour, for 40 to 80 kg. Add 100 ml an hour for every 10 kg over 80. Blood for shock comes first." } else { "" }, "Field Care 15e")?;
            }
        }

        self.step = Some(Step::S);
        for n in 1..=4 {
            let id = format!("s{n}");
            let mut q = ask(if n == 1 { "Any broken arm or leg?" } else { "Any other broken arm or leg?" }, "", "Field Care 16");
            for k in &PLACES[..4] {
                q = q.or(k.0, k.1, k.2, vec![note(format!("Suspected fracture: {}", k.1.to_lowercase()))]);
            }
            let Some(l) = limb(&self.q(&id, q.or("no", "No", &["no", "none", "nope", "negative"], vec![]))?) else { break };
            if t >= 2 {
                let side = if matches!(l, Limb::LArm | Limb::LLeg) { Side::L } else { Side::R };
                self.act(format!("{id}.splint"), format!("Splint the {}.", l.words()), "Then feel for a pulse below the splint. If it is gone, loosen and try again.", "Field Care 16", vec![Body::Proc { proc: Proc::Splint, region: None, side: Some(side), kind: None, site: Some(l.words().into()), worked: None }])?;
            } else {
                self.medic(format!("{id}.help"), "Keep it still. Ask a combat lifesaver or medic to splint it.", "", "Field Care 16")?;
            }
        }

        self.step = None;
        self.q("z.pulse", ask("Count the pulse. How many in a minute?", "Count for 15 seconds and times it by 4.", "Field Care 19").number(Number::Pulse).or("none", "Skip", &["skip", "can't", "next"], vec![]))?;
        self.q("z.resp", ask("Count the breaths. How many in a minute?", "Count for 15 seconds and times it by 4.", "Field Care 19").number(Number::Resp).or("none", "Skip", &["skip", "can't", "next"], vec![]))?;
        if self.card.evac.is_none() {
            // The same rules as the next steps. Still the person's choice, so nothing is picked for them.
            let points = (!self.a.contains_key("z.evac")).then(|| crate::advice::category(&(self.full)()).ok()).flatten();
            let hint = match points {
                Some(k) => format!("The card points to {}: {}. Your call, or your leader's.", k.value.label(), k.why.iter().take(2).cloned().collect::<Vec<_>>().join(", ")),
                None => "Your call, or your leader's.".to_string(),
            };
            let mut q = ask("How fast do they need to leave?", &hint, "Field Care 18b");
            for (e, h) in [(Evac::Urgent, &["urgent"][..]), (Evac::UrgentSurgical, &["urgent surgical", "surgical"][..]), (Evac::Priority, &["priority"][..]), (Evac::Routine, &["routine"][..])] {
                q = q.or(&format!("{e:?}"), e.label(), h, vec![Body::Evac { value: e }]);
            }
            self.q("z.evac", q.unsure())?;
        }
        self.act("z.call", "Tell your leader. Call for evacuation.", "What happened, what is hurt, how they are, what you did. It is under Menu, Hand off, MIST.", "Field Care 18", vec![])?;
        self.act("z.talk", "Keep talking to them.", "Tell them what you are doing. Tie down loose bandages and blankets for the move.", "Field Care 18a", vec![])?;
        self.again()
    }

    /// Round after round until someone takes over.
    fn again(&mut self) -> Option<()> {
        let limbs = self.on.clone();
        for n in 1..=60 {
            let id = format!("n{n}");
            self.step = None;
            self.q(&id, p(Kind::End, "That is everything for now.", "Check them again every 5 to 10 minutes, and any time they change.", "Field Care 8f").or("again", "Check again", &["check again", "again", "recheck", "check", "start"], vec![]))?;
            self.step = Some(Step::M);
            let again = if limbs.is_empty() { "Any new bleeding?" } else { "Is any tourniquet or dressing bleeding?" };
            if self.yes(format!("{id}.bleed"), ask(again, "Look at every one.", "Field Care 6e").yes(vec![note("Bleeding again at recheck")]).no(limbs.iter().map(|l| Body::Tq { limb: *l, action: TqAction::Reassessed, kind: None }).chain(self.was_bleeding(&format!("{id}.bleed")).then(|| note("Bleeding stopped"))).collect()))? {
                self.act(format!("{id}.fix"), "Tighten the tourniquet, or add one beside it. Press on other wounds.", "Pack again with fresh gauze if it soaks through.", "Field Care 3", vec![])?;
                self.medic(format!("{id}.bleedhelp"), "Tell a medic it is bleeding again.", "", "Field Care 6e")?;
            }
            self.step = Some(Step::R);
            if !self.yes(format!("{id}.air"), ask("Are they breathing easily?", "", "Field Care 5b").yes(vec![]).no(vec![note("Breathing worse at recheck")]))? {
                let seal = self.a.get("r.seal").is_some_and(|a| a.0 == "done") || self.card.procs.iter().any(|p| p.proc == Proc::ChestSeal);
                if seal {
                    self.act(format!("{id}.burp"), "Lift an edge of the chest seal to let air out.", "If that does not help, take it off.", "Field Care 5b", vec![note("Chest seal burped")])?;
                }
                self.medic(format!("{id}.airhelp"), "Breathing is worse. Get a medic now.", if self.tier >= 2 { "If the chest was hurt, they may need the needle again, at the same place, with a new needle." } else { "" }, "Field Care 5a")?;
            }
            self.step = Some(Step::C);
            let mut q = ask("How do they respond now?", "", "Field Care 8f");
            for (k, l, h, a) in [("A", "Awake and talking", &["awake", "alert", "talking", "fine"][..], Avpu::A), ("V", "Only when I speak", &["voice", "to voice", "when i speak", "confused"][..], Avpu::V), ("P", "Only to pain", &["pain", "to pain"][..], Avpu::P), ("U", "Not at all", &["nothing", "not at all", "unresponsive", "unconscious", "no"][..], Avpu::U)] {
                q = q.or(k, l, h, avpu(a));
            }
            if self.q(format!("{id}.avpu"), q)? != "A" {
                self.act(format!("{id}.roll"), "Keep them on their side, head tilted back.", "", "Field Care 4d", vec![proc(Proc::AirwayPosition)])?;
                self.medic(format!("{id}.mindhelp"), "Tell a medic how they are responding.", "", "Field Care 6e")?;
            }
        }
        None
    }

    fn decompress(&mut self, sides: &[Side], sealed: bool) -> Option<()> {
        if sealed {
            self.act("r.burp", "Lift an edge of the chest seal to let air out.", "If that does not help, take it off.", "Field Care 5a", vec![note("Chest seal burped")])?;
            if self.better("r.burpok")? {
                return Some(());
            }
        }
        if self.tier < 2 {
            return self.medic("r.ndhelp", "Air may be trapped in the chest. Get a combat lifesaver or medic now.", "This can kill in minutes.", "Field Care 5a");
        }
        let side = match sides {
            [s] => *s,
            _ => if self.q("r.side", ask("Which side is worse?", "The side that was hurt, or the side with no breath sounds.", "Field Care 5a").or("L", "Left", &["left", "left side"], vec![]).or("R", "Right", &["right", "right side"], vec![]))? == "L" { Side::L } else { Side::R },
        };
        let w = side.word();
        let how = "14 or 10 gauge, 3.25 inch needle. Straight in, just over the top of the rib. All the way to the hub. Hold 5 to 10 seconds. Take the needle out and leave the tube in.";
        let nd = |site: &str| vec![Body::Proc { proc: Proc::NeedleD, region: None, side: Some(side), kind: None, site: Some(site.into()), worked: None }];
        let site = self.q("r.nd", ask(format!("Needle the {w} side of the chest. Where did you put it?"), format!("Side: fifth rib space, front edge of the armpit. Or front: second rib space, middle of the collarbone, never toward the middle from the nipple. {how}"), "Field Care 5a").hold(10).or("5", "Side, 5th space", &["fifth", "side", "armpit", "5th"], nd("5th ICS AAL")).or("2", "Front, 2nd space", &["second", "front", "collarbone", "2nd"], nd("2nd ICS MCL")).or("cant", "I can't", &["can't", "cannot", "don't have"], vec![]))?;
        if site != "cant" {
            if self.better("r.ndok")? {
                return Some(());
            }
            let (other, code) = if site == "5" { ("front, second rib space, middle of the collarbone", "2nd ICS MCL") } else { ("side, fifth rib space, front edge of the armpit", "5th ICS AAL") };
            self.act_for("r.nd2", format!("Needle the {w} side again, at the other spot."), format!("New needle. This time: {other}. {how}"), "Field Care 5a", nd(code), Some(10))?;
            if self.better("r.nd2ok")? {
                return Some(());
            }
        }
        self.medic("r.still", "Get a medic now. The other side may need it too.", "Keep watching the breathing. We will go on to circulation.", "Field Care 5a")
    }
    fn better(&mut self, id: &str) -> Option<bool> {
        self.yes(id, ask("Is it better?", "Easier breathing, a hiss of air, oxygen 90 or higher, or they wake up.", "Field Care 5a").or("yes", "Better", &["yes", "better", "it's better", "improved", "yeah", "hissing"], vec![note("Breathing better after treatment")]).or("no", "No better", &["no", "not better", "no better", "worse", "the same", "same", "no change"], vec![note("Breathing no better after treatment")]))
    }

    fn recheck_tq(&mut self, l: Limb, shock: bool, torn: bool) -> Option<()> {
        let w = l.words();
        let id = format!("c.{l:?}");
        let tq = |action| vec![Body::Tq { limb: l, action, kind: None }];
        let had = self.card.tqs.get(&l).filter(|t| t.on()).map(|t| t.applied);
        let fire = self.a.get("f.limb").is_some_and(|a| limb(&a.0) == Some(l)) && self.a.get("f.tq").is_some_and(|a| a.0 == "done");
        if fire {
            let a = self.q(format!("{id}.need"), ask(format!("Open the clothing on the {w}. Does it still need the tourniquet?"), "Look at the wound itself.", "Field Care 6a").yes(vec![]).no(vec![]).unsure())?;
            if a == "no" && self.act(format!("{id}.off"), "Take the tourniquet off.", "Loosen it slowly and watch. If it bleeds, tighten it again and tap I can't.", "Field Care 6a", tq(TqAction::Removed))? {
                self.on.retain(|x| *x != l);
                return Some(());
            }
            self.act(format!("{id}.move"), "Put a second tourniquet on the skin, then loosen the first.", "2 to 3 inches above the bleeding. Make sure the bleeding stays stopped.", "Field Care 6a", tq(TqAction::Reapplied))?;
        }
        if torn {
            return Some(());
        }
        if self.yes(format!("{id}.pulse"), ask(format!("Feel for a pulse below the tourniquet on the {w}. Is there one?"), "Wrist for an arm. Top of the foot or behind the ankle for a leg.", "Field Care 6a").yes(vec![]).no(tq(TqAction::Reassessed)))? {
            self.act(format!("{id}.tight"), "Tighten it, or put a second one beside it.", "Until the pulse below it and the bleeding are both gone.", "Field Care 6a", tq(TqAction::Reassessed))?;
        }
        // Change to a dressing: not in shock, can be watched, not an amputation, and in time.
        let hours = had.map_or(0, |t| (self.now - t) / 3_600_000);
        if shock || self.tier < 2 || hours >= if self.tier == 2 { 2 } else { 6 } {
            return Some(());
        }
        if self.yes(format!("{id}.conv"), ask(format!("Can you watch the {w} wound closely from now on?"), "If so, the tourniquet should be changed to a dressing, within 2 hours.", "Field Care 6a").yes(vec![]).no(vec![]))?
            && self.act_for(format!("{id}.dress"), format!("Pack the {w} wound and hold pressure. Put on a pressure dressing."), "Combat Gauze, 3 minutes of hard pressure. Then slowly loosen the tourniquet and watch. Leave it in place, ready to tighten.", "Field Care 6a", vec![proc(Proc::DressingHemostatic), proc(Proc::DressingPressure)], Some(180))?
        {
            let ok = self.yes(format!("{id}.convok"), ask("Is the bleeding still stopped?", "", "Field Care 6a").or("yes", "Yes, stopped", &["yes", "stopped", "yeah", "yep"], tq(TqAction::Converted)).or("no", "No. I tightened it again", &["no", "bleeding", "still bleeding", "tightened"], tq(TqAction::Reassessed)))?;
            if ok {
                self.on.retain(|x| *x != l);
            }
        }
        Some(())
    }

    /// No pulse, no breathing, no response.
    fn arrest(&mut self) -> Option<()> {
        self.step = Some(Step::R);
        if self.yes("k.torso", ask("Is the chest or body badly hurt, or were they near a blast?", "", "Field Care 17b").yes(vec![]).no(vec![]))? {
            if self.tier >= 2 {
                let both = [Side::L, Side::R].map(|s| proc_at(Proc::NeedleD, None, Some(s))).to_vec();
                self.act_for("k.both", "Needle both sides of the chest.", "14 or 10 gauge, 3.25 inch. Fifth rib space at the front edge of the armpit, or second rib space at the middle of the collarbone. Just over the rib, to the hub, hold 5 to 10 seconds, leave the tube in.", "Field Care 17b", both, Some(10))?;
                if self.yes("k.back", ask("Any pulse or breathing now?", "", "Field Care 5a").yes(vec![note("Pulse or breathing came back after needle decompression")]).no(vec![]))? {
                    self.medic("k.alive", "Get a medic now. Stay with them.", "Keep the airway open and watch the breathing.", "Field Care 5a")?;
                    return self.again();
                }
            } else {
                self.medic("k.help", "Get a combat lifesaver or medic now. Both sides of the chest may need the needle.", "", "Field Care 17b")?;
            }
        }
        self.medic("k.stop", "Get a medic to decide what is next.", "The guidelines say CPR will not work on the battlefield after a blast or a penetrating wound with no signs of life, and should not be tried. Others may need you.", "Field Care 17a")?;
        self.again()
    }
}

/// Where the walk stands for this casualty.
pub fn state(events: &[Event], role: &str, now: Ms, clock: &dyn Fn(Ms) -> String) -> Walk {
    let dead = voided(events);
    let live = || events.iter().filter(|e| !dead.contains(e.id.as_str()));
    let Some(start) = live().filter(|e| matches!(&e.body, Body::Walk { ask, .. } if ask == START)).max_by_key(|e| e.recorded) else { return Walk::default() };
    let before: Vec<Event> = events.iter().take_while(|e| e.id != start.id).cloned().collect();
    let card = Card::build(&before);
    // Built only where it is used: this runs on every tap.
    let full = || Card::build(events);
    let a: HashMap<String, (String, String)> = events.iter().skip_while(|e| e.id != start.id).filter(|e| !dead.contains(e.id.as_str())).filter_map(|e| match &e.body {
        Body::Walk { ask, pick, .. } if ask != START => Some((ask.clone(), (pick.clone(), e.id.clone()))),
        _ => None,
    }).collect();
    let mut w = W { a: &a, card: &card, full: &full, place: String::new(), tier: tier(role), clock, now, step: None, on: vec![], out: Walk { started: true, ..Default::default() } };
    let _ = w.script();
    w.out
}

#[derive(Clone, Debug, PartialEq)]
pub enum Heard {
    Pick(String),
    Back,
    Repeat,
    Stop,
    /// Not an answer to this question.
    Other,
}

fn norm(s: &str) -> String {
    let s: String = s.to_lowercase().replace('\u{2019}', "'").chars().map(|c| if c.is_alphanumeric() || c == '\'' { c } else { ' ' }).collect();
    format!(" {} ", s.split_whitespace().collect::<Vec<_>>().join(" "))
}

/// A spoken or typed answer. Two answers that fit equally well are no answer.
pub fn hear(p: &Prompt, text: &str) -> Heard {
    let t = norm(text);
    let has = |w: &str| t.contains(&format!(" {w} "));
    let n = t.split_whitespace().count();
    if n == 0 {
        return Heard::Other;
    }
    if has("go back") || n <= 2 && has("back") && !p.choices.iter().any(|c| c.heard.contains(&"back")) {
        return Heard::Back;
    }
    if has("repeat") || has("say again") || has("say that again") || n <= 3 && has("what") {
        return Heard::Repeat;
    }
    if has("stop walking") || has("stop the walk") || n == 1 && has("stop") {
        return Heard::Stop;
    }
    if let Some(k) = p.number {
        // Whisper writes a lone short word twice now and then, and some tens its own way.
        let mut parts: Vec<String> = text.to_lowercase().split(['.', ',', '!', '?']).map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
        parts.dedup();
        let fixed = parts.join(" ").split_whitespace().map(|w| match w { "niney" | "ninty" | "ninedy" | "nighty" => "ninety", "eightly" | "eighy" | "eigthy" => "eighty", "fourty" => "forty", w => w }).collect::<Vec<_>>().join(" ");
        let d: String = spoken::field(&fixed, Say::Digits);
        if p.accepts(&d) {
            return Heard::Pick(d);
        }
        if !d.is_empty() && k != Number::Pain {
            return Heard::Other;
        }
    }
    // A question is for Chat, whatever words are in it.
    if text.trim_end().ends_with('?') || ["how", "why", "when", "where", "what", "which", "should", "can i", "do i"].iter().any(|w| t.starts_with(&format!(" {w} "))) {
        return Heard::Other;
    }
    // The longest phrase of each choice that was said.
    let said = |c: &Choice| c.heard.iter().map(|w| w.to_string()).chain([norm(&c.label).trim().to_string()]).filter(|w| has(w)).max_by_key(|w| w.len());
    let mut best: Vec<(String, &Choice)> = p.choices.iter().filter_map(|c| said(c).map(|w| (w, c))).collect();
    best.sort_by_key(|x| std::cmp::Reverse(x.0.len()));
    match best.as_slice() {
        [] => Heard::Other,
        [(_, c)] => Heard::Pick(c.key.clone()),
        [(x, a), (y, b), ..] => {
            // "No better" holds "better": the longer one was meant. Otherwise "yes, no wait" and
            // "left leg and right arm" are two answers, and the question is asked again.
            let inside = x.len() > y.len() && norm(x).contains(&norm(y));
            let clash = matches!((a.key.as_str(), b.key.as_str()), ("yes", "no") | ("no", "yes")) && x.len() <= y.len() + 3 || limb(&a.key).is_some() && limb(&b.key).is_some() || x.len() == y.len();
            if inside || !clash { Heard::Pick(a.key.clone()) } else { Heard::Other }
        }
    }
}
