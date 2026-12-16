//! The card is a view over the events, rebuilt whenever they change.
use crate::body::{burn_tbsa, Limb, Region, Side, View};
use crate::content;
use crate::model::*;
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet, HashSet};

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct TqState {
    pub event: String,
    pub kind: Option<String>,
    pub applied: Ms,
    pub last: TqAction,
    pub last_at: Ms,
    pub confirmed: bool,
}

impl TqState {
    /// Still constricting the limb.
    pub fn on(&self) -> bool {
        !matches!(self.last, TqAction::Converted | TqAction::Removed)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct WoundMark {
    pub event: String,
    pub region: Region,
    pub view: View,
    pub mechanism: Option<Mechanism>,
    pub kind: Option<String>,
    pub confirmed: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ProcMark {
    pub event: String,
    pub proc: Proc,
    pub region: Option<Region>,
    pub side: Option<Side>,
    pub kind: Option<String>,
    pub site: Option<String>,
    pub worked: Option<bool>,
    pub at: Ms,
    pub confirmed: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct MedMark {
    pub event: String,
    pub class: MedClass,
    pub name: String,
    pub dose: Option<String>,
    pub unit: Option<String>,
    pub route: Option<String>,
    pub at: Ms,
    pub confirmed: bool,
}

impl MedMark {
    pub fn dose_text(&self) -> String {
        [self.dose.clone().map(|d| format!("{d} {}", self.unit.clone().unwrap_or_default()).trim().to_string()), self.route.clone()].into_iter().flatten().collect::<Vec<_>>().join(" ")
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct FluidMark {
    pub event: String,
    pub blood: bool,
    pub name: String,
    pub volume_ml: Option<u32>,
    pub route: Option<String>,
    pub at: Ms,
    pub confirmed: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Card {
    pub casualty: String,
    pub number: u32,
    pub created: Ms,
    pub identity: Identity,
    pub evac: Option<Evac>,
    pub injury_time: Option<Ms>,
    pub mechanisms: BTreeSet<Mechanism>,
    pub mechanism_text: Option<String>,
    pub wounds: Vec<WoundMark>,
    pub burns: Vec<(String, Region, View)>,
    pub tqs: BTreeMap<Limb, TqState>,
    pub procs: Vec<ProcMark>,
    pub vitals: Vec<(String, Ms, Vitals, bool)>,
    pub meds: Vec<MedMark>,
    pub fluids: Vec<FluidMark>,
    pub notes: Vec<(String, Ms, String, bool)>,
    pub photos: Vec<(String, Ms)>,
    pub findings: Vec<(String, String, String, bool)>,
    pub steps_clear: BTreeSet<Step>,
    pub tbi: bool,
    pub closed: bool,
    pub unconfirmed: usize,
    pub first_responder: Option<Author>,
    pub last_activity: Ms,
}

/// Ids of events that were voided.
pub fn voided(events: &[Event]) -> HashSet<&str> {
    events.iter().filter_map(|e| if let Body::Void { target } = &e.body { Some(target.as_str()) } else { None }).collect()
}

/// Ids of events a person accepted after the fact.
pub fn confirmed_later(events: &[Event]) -> HashSet<&str> {
    events.iter().filter_map(|e| if let Body::Confirm { target } = &e.body { Some(target.as_str()) } else { None }).collect()
}

impl Card {
    pub fn build(events: &[Event]) -> Card {
        let dead = voided(events);
        let ok = confirmed_later(events);
        let mut c = Card::default();
        let mut live: Vec<&Event> = events.iter().filter(|e| !dead.contains(e.id.as_str())).collect();
        live.sort_by(|a, b| (a.at, a.recorded, &a.id).cmp(&(b.at, b.recorded, &b.id)));
        for e in live {
            let conf = e.confirmed || ok.contains(e.id.as_str());
            if !conf {
                c.unconfirmed += 1;
            }
            if c.casualty.is_empty() {
                c.casualty = e.casualty.clone();
            }
            c.last_activity = c.last_activity.max(e.recorded);
            let id = || e.id.clone();
            match &e.body {
                Body::Created { number } => {
                    c.number = *number;
                    c.created = e.at;
                    c.first_responder = Some(e.author.clone());
                }
                Body::Identity { id } => c.identity.merge(id),
                Body::IdentityCleared => c.identity = Identity::default(),
                Body::Evac { value } => c.evac = Some(*value),
                Body::Mechanism { value, on, text } => {
                    if *on {
                        c.mechanisms.insert(*value);
                    } else {
                        c.mechanisms.remove(value);
                    }
                    if *value == Mechanism::Other {
                        c.mechanism_text = if *on { text.clone() } else { None };
                    }
                }
                Body::InjuryTime => c.injury_time = Some(e.at),
                Body::Wound { region, view, mechanism, kind } => c.wounds.push(WoundMark { event: id(), region: *region, view: *view, mechanism: *mechanism, kind: kind.clone(), confirmed: conf }),
                Body::Burn { region, view } => c.burns.push((id(), *region, *view)),
                Body::Tq { limb, action, kind } => {
                    // A second "applied" on a limb whose tourniquet is still on keeps the first
                    // time: limb time counts from the first constriction.
                    let fresh = c.tqs.get(limb).is_none_or(|t| !t.on());
                    if *action == TqAction::Applied && fresh {
                        c.tqs.insert(*limb, TqState { event: id(), kind: kind.clone(), applied: e.at, last: *action, last_at: e.at, confirmed: conf });
                    } else {
                        let t = c.tqs.entry(*limb).or_insert(TqState { event: id(), kind: kind.clone(), applied: e.at, last: *action, last_at: e.at, confirmed: conf });
                        t.last = if *action == TqAction::Applied { TqAction::Reapplied } else { *action };
                        t.last_at = e.at;
                        if kind.is_some() {
                            t.kind = kind.clone();
                        }
                    }
                }
                Body::Proc { proc, region, side, kind, site, worked } => c.procs.push(ProcMark {
                    event: id(), proc: *proc, region: *region, side: *side, kind: kind.clone(), site: site.clone(), worked: *worked, at: e.at, confirmed: conf,
                }),
                Body::Vitals { v } => c.vitals.push((id(), e.at, v.clone(), conf)),
                Body::Med { class, name, dose, unit, route } => c.meds.push(MedMark {
                    event: id(), class: *class, name: name.clone(), dose: dose.clone(), unit: unit.clone(), route: route.clone(), at: e.at, confirmed: conf,
                }),
                Body::Fluid { blood, name, volume_ml, route } => c.fluids.push(FluidMark { event: id(), blood: *blood, name: name.clone(), volume_ml: *volume_ml, route: route.clone(), at: e.at, confirmed: conf }),
                Body::Note { text } => c.notes.push((id(), e.at, text.clone(), conf)),
                Body::Photo { photo } => c.photos.push((photo.clone(), e.at)),
                Body::PhotoFinding { photo, text } => c.findings.push((id(), photo.clone(), text.clone(), conf)),
                Body::StepClear { step } => {
                    c.steps_clear.insert(*step);
                }
                Body::Tbi { on } => c.tbi = *on,
                Body::Claim { by } => {
                    if c.first_responder.as_ref().is_none_or(|a| !a.verified) {
                        c.first_responder = Some(by.clone());
                    }
                }
                Body::Closed => c.closed = true,
                Body::Reopened => c.closed = false,
                Body::Void { .. } | Body::Confirm { .. } | Body::Handover { .. } | Body::Walk { .. } | Body::Chat { .. } => {}
            }
        }
        c
    }

    pub fn label(&self) -> String {
        format!("C{}", self.number)
    }

    pub fn has(&self, p: Proc) -> bool {
        self.procs.iter().any(|m| m.proc == p)
    }

    /// The longest-running tourniquet that is still on.
    pub fn oldest_tq(&self) -> Option<(Limb, &TqState)> {
        self.tqs.iter().filter(|(_, t)| t.on()).min_by_key(|(_, t)| t.applied).map(|(l, t)| (*l, t))
    }

    pub fn burn(&self) -> (f32, u32) {
        burn_tbsa(&self.burns.iter().map(|(_, r, v)| (*r, *v)).collect::<Vec<_>>())
    }

    /// The injury time for clinical windows: as recorded, never guessed.
    pub fn time_of_injury(&self) -> Option<Ms> {
        self.injury_time
    }

    /// Interventions that have no box on the DD 1380 and therefore print under NOTES.
    pub fn off_form_notes(&self, time: impl Fn(Ms) -> String) -> Vec<String> {
        let mut out = Vec::new();
        for p in &self.procs {
            let on_form = matches!(p.proc, Proc::TqJunctional | Proc::TqTruncal | Proc::DressingHemostatic | Proc::DressingPressure | Proc::DressingOther | Proc::AirwayIntact | Proc::Npa | Proc::Cric | Proc::EtTube | Proc::Sga | Proc::O2 | Proc::NeedleD | Proc::ChestTube | Proc::ChestSeal | Proc::EyeShield | Proc::Splint | Proc::Hypothermia);
            if !on_form {
                let place = p.region.map(|r| r.label()).or(p.side.map(|s| if s == Side::R { "R" } else { "L" })).map(|s| format!(" {s}")).unwrap_or_default();
                out.push(format!("{}{place} {}", p.proc.label(), time(p.at)));
            }
        }
        for (l, t) in &self.tqs {
            if t.last != TqAction::Applied {
                out.push(format!("TQ {} {} {}", l.label(), t.last.label().to_lowercase(), time(t.last_at)));
            }
        }
        if !self.burns.is_empty() {
            let (exact, rounded) = self.burn();
            // Rounding to tens is for fluid rates. A small burn must not read as zero.
            out.push(if rounded < 10 { format!("Burns about {}% TBSA", exact.ceil()) } else { format!("Burns about {rounded}% TBSA") });
        }
        if self.tbi {
            out.push("Suspected moderate/severe TBI".into());
        }
        out
    }

    /// MARCH-PAWS progress: 2 = something recorded, 1 = checked and clear, 0 = nothing recorded.
    pub fn step_state(&self, s: Step) -> u8 {
        let done = self.procs.iter().any(|p| p.proc.step() == Some(s))
            || match s {
                Step::M => !self.tqs.is_empty(),
                Step::C => !self.fluids.is_empty() || self.meds.iter().any(|m| m.name.starts_with("TXA") || m.name.starts_with("Calcium")),
                Step::H => self.tbi,
                Step::P => self.meds.iter().any(|m| m.class == MedClass::Analgesic),
                Step::Abx => self.meds.iter().any(|m| m.class == MedClass::Antibiotic),
                Step::W => !self.burns.is_empty(),
                _ => false,
            };
        if done {
            2
        } else if self.steps_clear.contains(&s) {
            1
        } else {
            0
        }
    }

    pub fn took_pill_pack(&self) -> bool {
        content::PILL_PACK.iter().all(|p| self.meds.iter().any(|m| m.name == p.name))
    }
}
