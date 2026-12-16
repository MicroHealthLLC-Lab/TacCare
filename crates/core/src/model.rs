//! The record: an append-only list of events. Nothing is edited in place. A correction
//! is a `Void` of the old event plus a new one.
use crate::body::{Limb, Region, Side, View};
use serde::{Deserialize, Serialize};

/// Milliseconds since 1970, UTC.
pub type Ms = i64;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Method {
    Tap,
    Voice,
    Photo,
    Scan,
    Roster,
    Handoff,
    Sync,
    /// Found by the AI in a note, then accepted by a person.
    Ai,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Author {
    pub id: String,
    pub name: String,
    pub role: String,
    /// False when recorded from the locked app and not yet claimed by the owner.
    pub verified: bool,
}

impl Author {
    /// "SMITH, JO (medic)", or what little is known.
    pub fn called(&self) -> String {
        let name = if self.name.trim().is_empty() { "someone" } else { self.name.trim() };
        match self.role.trim() {
            "" | "Other" | "other" => name.to_string(),
            r => format!("{name} ({r})"),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Event {
    pub id: String,
    pub casualty: String,
    /// When it happened.
    pub at: Ms,
    /// When this device wrote it down.
    pub recorded: Ms,
    pub author: Author,
    pub device: String,
    pub method: Method,
    /// Voice and photo entries start false until a person accepts them.
    pub confirmed: bool,
    /// Something to look at before accepting it, such as a unit that was assumed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub check: Option<String>,
    pub body: Body,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Evac {
    Urgent,
    UrgentSurgical,
    Priority,
    Routine,
    Convenience,
}

impl Evac {
    pub fn label(self) -> &'static str {
        match self {
            Evac::Urgent => "Urgent",
            Evac::UrgentSurgical => "Urgent Surgical",
            Evac::Priority => "Priority",
            Evac::Routine => "Routine",
            Evac::Convenience => "Convenience",
        }
    }
    /// The three boxes printed on the DD 1380.
    pub fn card_box(self) -> &'static str {
        match self {
            Evac::Urgent | Evac::UrgentSurgical => "Urgent",
            Evac::Priority => "Priority",
            Evac::Routine | Evac::Convenience => "Routine",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Mechanism {
    Artillery,
    Blunt,
    Burn,
    Fall,
    Grenade,
    Gsw,
    Ied,
    Landmine,
    Mvc,
    Rpg,
    Other,
}

impl Mechanism {
    pub const ALL: [Mechanism; 11] = [
        Mechanism::Artillery,
        Mechanism::Blunt,
        Mechanism::Burn,
        Mechanism::Fall,
        Mechanism::Grenade,
        Mechanism::Gsw,
        Mechanism::Ied,
        Mechanism::Landmine,
        Mechanism::Mvc,
        Mechanism::Rpg,
        Mechanism::Other,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Mechanism::Artillery => "Artillery",
            Mechanism::Blunt => "Blunt",
            Mechanism::Burn => "Burn",
            Mechanism::Fall => "Fall",
            Mechanism::Grenade => "Grenade",
            Mechanism::Gsw => "GSW",
            Mechanism::Ied => "IED",
            Mechanism::Landmine => "Landmine",
            Mechanism::Mvc => "MVC",
            Mechanism::Rpg => "RPG",
            Mechanism::Other => "Other",
        }
    }
}

/// Interventions with no limb-tourniquet semantics.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Proc {
    TqJunctional,
    TqTruncal,
    DressingHemostatic,
    DressingPressure,
    DressingOther,
    WoundPacking,
    AirwayIntact,
    AirwayPosition,
    Suction,
    Npa,
    Cric,
    EtTube,
    Sga,
    O2,
    NeedleD,
    ChestTube,
    FingerThoracostomy,
    ChestSeal,
    Bvm,
    IvAccess,
    IoAccess,
    PelvicBinder,
    EyeShield,
    Splint,
    Hypothermia,
    EviscerationCover,
    Disarmed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TqAction {
    Applied,
    Reassessed,
    Reapplied,
    Converted,
    Removed,
}

impl TqAction {
    pub fn label(self) -> &'static str {
        match self {
            TqAction::Applied => "Applied",
            TqAction::Reassessed => "Reassessed",
            TqAction::Reapplied => "Reapplied",
            TqAction::Converted => "Converted",
            TqAction::Removed => "Removed",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum MedClass {
    Analgesic,
    Antibiotic,
    Other,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Avpu {
    A,
    V,
    P,
    U,
}

impl Avpu {
    pub const ALL: [Avpu; 4] = [Avpu::A, Avpu::V, Avpu::P, Avpu::U];
    pub fn letter(self) -> &'static str {
        match self {
            Avpu::A => "A",
            Avpu::V => "V",
            Avpu::P => "P",
            Avpu::U => "U",
        }
    }
    pub fn word(self) -> &'static str {
        match self {
            Avpu::A => "Alert",
            Avpu::V => "Voice",
            Avpu::P => "Pain",
            Avpu::U => "Unresponsive",
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Vitals {
    pub pulse: Option<u16>,
    /// Radial, carotid, femoral...
    pub pulse_site: Option<String>,
    pub sys: Option<u16>,
    pub dia: Option<u16>,
    pub resp: Option<u16>,
    pub spo2: Option<u16>,
    pub avpu: Option<Avpu>,
    pub pain: Option<u8>,
    pub etco2: Option<u16>,
}

impl Vitals {
    pub fn is_empty(&self) -> bool {
        *self == Vitals::default()
    }
    /// Fill the gaps in `self` from `other`.
    pub fn merge(&mut self, o: &Vitals) {
        macro_rules! m { ($($f:ident),*) => { $( if o.$f.is_some() { self.$f = o.$f.clone(); } )* } }
        m!(pulse, pulse_site, sys, dia, resp, spo2, avpu, pain, etco2);
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Identity {
    pub last: Option<String>,
    pub first: Option<String>,
    pub mi: Option<String>,
    pub rank: Option<String>,
    pub service: Option<String>,
    pub unit: Option<String>,
    pub sex: Option<String>,
    pub dod_id: Option<String>,
    pub last4: Option<String>,
    pub blood: Option<String>,
    /// "NKDA" is an explicit statement. `None` means not recorded.
    pub allergies: Option<String>,
    pub weight_lb: Option<u16>,
}

impl Identity {
    pub fn merge(&mut self, o: &Identity) {
        macro_rules! m { ($($f:ident),*) => { $( if o.$f.is_some() { self.$f = o.$f.clone(); } )* } }
        m!(last, first, mi, rank, service, unit, sex, dod_id, last4, blood, allergies, weight_lb);
    }
    pub fn is_empty(&self) -> bool {
        *self == Identity::default()
    }
    pub fn display(&self) -> Option<String> {
        match (&self.last, &self.first) {
            (Some(l), Some(f)) => Some(format!("{l}, {f}")),
            (Some(l), None) => Some(l.clone()),
            (None, Some(f)) => Some(f.clone()),
            _ => None,
        }
    }
    /// First initial, last initial, last four, as the DD 1380 instructions define it.
    pub fn battle_roster(&self) -> Option<String> {
        let f = self.first.as_ref()?.chars().find(|c| c.is_alphabetic())?;
        let l = self.last.as_ref()?.chars().find(|c| c.is_alphabetic())?;
        let n = self.last4.as_ref()?;
        Some(format!("{}{}{}", f.to_uppercase(), l.to_uppercase(), n))
    }
}

/// One MARCH-PAWS step.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Step {
    M,
    A,
    R,
    C,
    H,
    P,
    Abx,
    W,
    S,
}

impl Step {
    pub const ALL: [Step; 9] = [Step::M, Step::A, Step::R, Step::C, Step::H, Step::P, Step::Abx, Step::W, Step::S];
    pub fn letter(self) -> &'static str {
        match self {
            Step::M => "M",
            Step::A | Step::Abx => "A",
            Step::R => "R",
            Step::C => "C",
            Step::H => "H",
            Step::P => "P",
            Step::W => "W",
            Step::S => "S",
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Step::M => "Massive bleeding",
            Step::A => "Airway",
            Step::R => "Respiration",
            Step::C => "Circulation",
            Step::H => "Hypothermia, head",
            Step::P => "Pain",
            Step::Abx => "Antibiotics",
            Step::W => "Wounds",
            Step::S => "Splinting",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "t")]
pub enum Body {
    Created { number: u32 },
    Identity { id: Identity },
    /// Unlink a wrongly attached identity.
    IdentityCleared,
    Evac { value: Evac },
    Mechanism { value: Mechanism, on: bool, text: Option<String> },
    InjuryTime,
    Wound { region: Region, view: View, mechanism: Option<Mechanism>, kind: Option<String> },
    Burn { region: Region, view: View },
    Tq { limb: Limb, action: TqAction, kind: Option<String> },
    Proc { proc: Proc, region: Option<Region>, side: Option<Side>, kind: Option<String>, site: Option<String>, worked: Option<bool> },
    Vitals { v: Vitals },
    Med { class: MedClass, name: String, dose: Option<String>, unit: Option<String>, route: Option<String> },
    Fluid { blood: bool, name: String, volume_ml: Option<u32>, route: Option<String> },
    Note { text: String },
    Photo { photo: String },
    /// What a photo appears to show. Never clinical fact until confirmed.
    PhotoFinding { photo: String, text: String },
    /// "Checked, nothing needed" for one MARCH-PAWS step.
    StepClear { step: Step },
    Tbi { on: bool },
    Void { target: String },
    Confirm { target: String },
    Claim { by: Author },
    Closed,
    Reopened,
    /// Care passed from one person to the next, phone to phone.
    Handover { from: Author, to: Author },
    /// A question in Chat and what it was told. `cite` is empty for an answer from the record.
    Chat { ask: String, answer: String, cite: String },
    /// One answer in "Walk me through", and the entries it wrote.
    Walk { ask: String, pick: String, #[serde(default)] wrote: Vec<String> },
}
