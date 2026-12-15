//! Clinical pick lists. Source: TCCC Guidelines, 01 May 2026, and DD Form 1380, JUL 2025.
//! Quick picks record what was given. They are not orders. Clinician review is pending.
use crate::model::{MedClass, Mechanism, Proc, Step};

pub const VERSION: &str = "TCCC-2026-05-01/DD1380-JUL2025/1";

pub struct MedPick {
    pub class: MedClass,
    pub name: &'static str,
    pub dose: &'static str,
    pub unit: &'static str,
    pub route: &'static str,
    /// Shown first only to paramedic and provider roles.
    pub advanced: bool,
}

const fn m(class: MedClass, name: &'static str, dose: &'static str, unit: &'static str, route: &'static str) -> MedPick {
    MedPick { class, name, dose, unit, route, advanced: false }
}
const fn adv(class: MedClass, name: &'static str, dose: &'static str, unit: &'static str, route: &'static str) -> MedPick {
    MedPick { class, name, dose, unit, route, advanced: true }
}
use MedClass::{Analgesic, Antibiotic, Other};

pub const MEDS: &[MedPick] = &[
    m(Analgesic, "Ketamine", "50", "mg", "IN"),
    m(Analgesic, "Ketamine", "100", "mg", "IM"),
    m(Analgesic, "Ketamine", "25", "mg", "IV"),
    m(Analgesic, "Ketamine", "25", "mg", "IO"),
    m(Analgesic, "Esketamine", "14", "mg", "IN"),
    m(Analgesic, "Esketamine", "28", "mg", "IN"),
    adv(Analgesic, "Ketamine (sedation)", "300", "mg", "IM"),
    m(Antibiotic, "Cefadroxil", "1", "g", "PO"),
    m(Antibiotic, "Cephalexin", "500", "mg", "PO"),
    m(Antibiotic, "Ceftriaxone", "2", "g", "IV"),
    m(Antibiotic, "Ceftriaxone", "2", "g", "IO"),
    m(Antibiotic, "Ceftriaxone", "2", "g", "IM"),
    m(Other, "TXA", "2", "g", "IV"),
    m(Other, "TXA", "2", "g", "IO"),
    m(Other, "Calcium gluconate 10%", "30", "ml", "IV"),
    m(Other, "Calcium chloride 10%", "10", "ml", "IV"),
    m(Other, "Ondansetron", "4", "mg", "ODT"),
    m(Other, "Ondansetron", "4", "mg", "IV"),
    adv(Other, "Hypertonic saline 3%", "250", "ml", "IV"),
    adv(Other, "Hypertonic saline 23.4%", "30", "ml", "IV"),
    adv(Other, "Midazolam", "2", "mg", "IV"),
];

/// The TCCC Combat Wound Medication Pack (guideline section 11a), first doses.
pub const PILL_PACK: &[MedPick] = &[
    m(Analgesic, "Acetaminophen", "1300", "mg", "PO"),
    m(Analgesic, "Meloxicam", "15", "mg", "PO"),
    m(Analgesic, "Suzetrigine", "100", "mg", "PO"),
];

pub const ROUTES: &[&str] = &["IV", "IO", "IM", "IN", "PO", "ODT"];
pub const OTHER_MEDS: &[(&str, MedClass)] = &[("Fentanyl", Analgesic), ("Morphine", Analgesic), ("Moxifloxacin", Antibiotic), ("Ertapenem", Antibiotic), ("Naloxone", Other), ("Lidocaine", Other)];
pub const BLOOD: &[(&str, u32)] = &[("Cold LTOWB", 500), ("Fresh LTOWB", 500), ("Plasma", 250), ("RBC", 350), ("Platelets", 250), ("Dried plasma", 250)];
pub const FLUIDS: &[(&str, u32)] = &[("Lactated Ringer's", 500), ("Normal saline", 500), ("Hextend", 500)];
pub const TQ_TYPES: &[&str] = &["CAT", "SOF-T", "TMT", "TX2", "Improvised"];
pub const HEMOSTATIC: &[&str] = &["Combat Gauze", "Celox Gauze", "ChitoGauze", "XStat", "iTClamp"];
pub const SERVICES: &[&str] = &["USA", "USAF", "USCG", "USN", "USMC", "USSF", "US CIV", "NON US"];
pub const BLOOD_TYPES: &[&str] = &["O+", "O-", "A+", "A-", "B+", "B-", "AB+", "AB-"];
/// Ranks by service, as they are written on the card.
pub const RANKS: &[(&str, &[(&str, &str)])] = &[
    ("USA", &[("PVT", "Private"), ("PV2", "Private second class"), ("PFC", "Private first class"), ("SPC", "Specialist"), ("CPL", "Corporal"), ("SGT", "Sergeant"), ("SSG", "Staff sergeant"), ("SFC", "Sergeant first class"), ("MSG", "Master sergeant"), ("1SG", "First sergeant"), ("SGM", "Sergeant major"), ("CSM", "Command sergeant major"), ("WO1", "Warrant officer 1"), ("CW2", "Chief warrant officer 2"), ("CW3", "Chief warrant officer 3"), ("CW4", "Chief warrant officer 4"), ("CW5", "Chief warrant officer 5"), ("2LT", "Second lieutenant"), ("1LT", "First lieutenant"), ("CPT", "Captain"), ("MAJ", "Major"), ("LTC", "Lieutenant colonel"), ("COL", "Colonel"), ("BG", "Brigadier general"), ("MG", "Major general"), ("LTG", "Lieutenant general"), ("GEN", "General")]),
    ("USMC", &[("PVT", "Private"), ("PFC", "Private first class"), ("LCPL", "Lance corporal"), ("CPL", "Corporal"), ("SGT", "Sergeant"), ("SSGT", "Staff sergeant"), ("GYSGT", "Gunnery sergeant"), ("MSGT", "Master sergeant"), ("1STSGT", "First sergeant"), ("MGYSGT", "Master gunnery sergeant"), ("SGTMAJ", "Sergeant major"), ("WO1", "Warrant officer 1"), ("CWO2", "Chief warrant officer 2"), ("CWO3", "Chief warrant officer 3"), ("CWO4", "Chief warrant officer 4"), ("CWO5", "Chief warrant officer 5"), ("2NDLT", "Second lieutenant"), ("1STLT", "First lieutenant"), ("CAPT", "Captain"), ("MAJ", "Major"), ("LTCOL", "Lieutenant colonel"), ("COL", "Colonel")]),
    ("USN", &[("SR", "Seaman recruit"), ("SA", "Seaman apprentice"), ("SN", "Seaman"), ("HR", "Hospitalman recruit"), ("HA", "Hospitalman apprentice"), ("HN", "Hospitalman"), ("HM3", "Hospital corpsman third class"), ("HM2", "Hospital corpsman second class"), ("HM1", "Hospital corpsman first class"), ("HMC", "Chief hospital corpsman"), ("PO3", "Petty officer third class"), ("PO2", "Petty officer second class"), ("PO1", "Petty officer first class"), ("CPO", "Chief petty officer"), ("SCPO", "Senior chief petty officer"), ("MCPO", "Master chief petty officer"), ("CWO2", "Chief warrant officer 2"), ("CWO3", "Chief warrant officer 3"), ("CWO4", "Chief warrant officer 4"), ("CWO5", "Chief warrant officer 5"), ("ENS", "Ensign"), ("LTJG", "Lieutenant junior grade"), ("LT", "Lieutenant"), ("LCDR", "Lieutenant commander"), ("CDR", "Commander"), ("CAPT", "Captain")]),
    ("USAF", &[("AB", "Airman basic"), ("AMN", "Airman"), ("A1C", "Airman first class"), ("SRA", "Senior airman"), ("SSGT", "Staff sergeant"), ("TSGT", "Technical sergeant"), ("MSGT", "Master sergeant"), ("SMSGT", "Senior master sergeant"), ("CMSGT", "Chief master sergeant"), ("2NDLT", "Second lieutenant"), ("1STLT", "First lieutenant"), ("CAPT", "Captain"), ("MAJ", "Major"), ("LTCOL", "Lieutenant colonel"), ("COL", "Colonel")]),
    ("USSF", &[("SPC1", "Specialist 1"), ("SPC2", "Specialist 2"), ("SPC3", "Specialist 3"), ("SPC4", "Specialist 4"), ("SGT", "Sergeant"), ("TSGT", "Technical sergeant"), ("MSGT", "Master sergeant"), ("SMSGT", "Senior master sergeant"), ("CMSGT", "Chief master sergeant"), ("2NDLT", "Second lieutenant"), ("1STLT", "First lieutenant"), ("CAPT", "Captain"), ("MAJ", "Major"), ("LTCOL", "Lieutenant colonel"), ("COL", "Colonel")]),
    ("USCG", &[("SR", "Seaman recruit"), ("SA", "Seaman apprentice"), ("SN", "Seaman"), ("PO3", "Petty officer third class"), ("PO2", "Petty officer second class"), ("PO1", "Petty officer first class"), ("CPO", "Chief petty officer"), ("SCPO", "Senior chief petty officer"), ("MCPO", "Master chief petty officer"), ("ENS", "Ensign"), ("LTJG", "Lieutenant junior grade"), ("LT", "Lieutenant"), ("LCDR", "Lieutenant commander"), ("CDR", "Commander"), ("CAPT", "Captain")]),
    ("US CIV", &[("CIV", "Civilian"), ("CTR", "Contractor")]),
];
pub const SERVICE_NAMES: &[(&str, &str)] = &[("USA", "Army"), ("USMC", "Marine Corps"), ("USN", "Navy"), ("USAF", "Air Force"), ("USSF", "Space Force"), ("USCG", "Coast Guard"), ("US CIV", "US civilian or contractor"), ("NON US", "Not US")];
pub const NKDA: &str = "NKDA";
pub const ALLERGIES: &[&str] = &["Penicillin", "Cephalosporins", "Sulfa", "Latex", "Aspirin", "NSAIDs", "Acetaminophen", "Morphine", "Codeine", "Fentanyl", "Ketamine", "Lidocaine", "Fluoroquinolones", "Macrolides", "Tetracyclines", "Iodine", "Chlorhexidine", "Adhesive tape", "Shellfish", "Peanuts", "Eggs", "Bee stings"];
pub const MORE_MECHANISMS: &[&str] = &["Helicopter crash", "Parachute landing", "Drone strike", "Crush", "Stab or cut", "Building collapse", "Smoke inhalation", "Electrical", "Drowning", "Cold injury", "Heat injury", "Chemical", "Radiation", "Animal bite", "Training injury", "Assault"];
pub const NOTES: &[&str] = &["Weapons cleared and secured", "Radio and comms gear removed", "Sensitive items with unit", "Mental status changed", "Interpreter needed", "Detainee, guard present", "Glasses or hearing aids with casualty", "Personal effects sent along", "Family member present", "Refused treatment", "Blood donor for another casualty", "CPR in progress", "Died of wounds"];
/// Names only, so a drug is spelled one way. Picking one records it and suggests no dose.
pub const DRUG_NAMES: &[(&str, MedClass)] = &[("Hydromorphone", Analgesic), ("Ibuprofen", Analgesic), ("Ketorolac", Analgesic), ("Cefazolin", Antibiotic), ("Clindamycin", Antibiotic), ("Levofloxacin", Antibiotic), ("Albuterol", Other), ("Atropine", Other), ("Dexamethasone", Other), ("Diazepam", Other), ("Diphenhydramine", Other), ("Epinephrine", Other), ("Levetiracetam", Other), ("Lorazepam", Other), ("Pralidoxime", Other), ("Sodium bicarbonate", Other)];
pub const ROLES: &[(&str, &str)] = &[
    ("asm", "Service member"),
    ("cls", "Combat lifesaver"),
    ("medic", "Medic"),
    ("corpsman", "Corpsman"),
    ("flight", "Flight medic"),
    ("paramedic", "Paramedic"),
    ("nurse", "Nurse"),
    ("np", "Nurse practitioner"),
    ("pa", "Physician assistant"),
    ("physician", "Physician"),
    ("other", "Other"),
];

pub fn is_advanced(role: &str) -> bool {
    matches!(role, "flight" | "paramedic" | "nurse" | "np" | "pa" | "physician")
}

/// RxNorm ingredient codes, each looked up on RxNav 2026-12-15.
pub fn rxnorm(name: &str) -> Option<&'static str> {
    let n = name.to_ascii_lowercase();
    const T: &[(&str, &str)] = &[
        ("esketamine", "2119365"), ("ketamine", "6130"), ("midazolam", "6960"), ("ondansetron", "26225"), ("txa", "10691"), ("tranexamic", "10691"),
        ("calcium gluconate", "1908"), ("calcium chloride", "1901"), ("cefadroxil", "2177"), ("cephalexin", "2231"), ("ceftriaxone", "2193"),
        ("acetaminophen", "161"), ("meloxicam", "41493"), ("suzetrigine", "2704819"), ("fentanyl", "4337"), ("morphine", "7052"),
        ("hypertonic saline", "9863"), ("moxifloxacin", "139462"), ("ertapenem", "325642"), ("naloxone", "7242"),
    ];
    T.iter().find(|(k, _)| n.starts_with(k)).map(|(_, c)| *c)
}

impl Proc {
    pub fn label(self) -> &'static str {
        match self {
            Proc::TqJunctional => "Junctional TQ",
            Proc::TqTruncal => "Truncal TQ",
            Proc::DressingHemostatic => "Hemostatic dressing",
            Proc::DressingPressure => "Pressure dressing",
            Proc::DressingOther => "Dressing",
            Proc::WoundPacking => "Wound packed",
            Proc::AirwayIntact => "Airway intact",
            Proc::AirwayPosition => "Airway positioned",
            Proc::Suction => "Suction",
            Proc::Npa => "NPA",
            Proc::Cric => "CRIC",
            Proc::EtTube => "ET-Tube",
            Proc::Sga => "SGA",
            Proc::O2 => "O2",
            Proc::NeedleD => "Needle-D",
            Proc::ChestTube => "Chest-Tube",
            Proc::FingerThoracostomy => "Finger thoracostomy",
            Proc::ChestSeal => "Chest-Seal",
            Proc::Bvm => "BVM",
            Proc::IvAccess => "IV access",
            Proc::IoAccess => "IO access",
            Proc::PelvicBinder => "Pelvic binder",
            Proc::EyeShield => "Eye-Shield",
            Proc::Splint => "Splint",
            Proc::Hypothermia => "Hypothermia prevention",
            Proc::EviscerationCover => "Evisceration cover",
            Proc::Disarmed => "Disarmed",
        }
    }
    pub fn step(self) -> Option<Step> {
        Some(match self {
            Proc::TqJunctional | Proc::TqTruncal | Proc::DressingHemostatic | Proc::DressingPressure | Proc::WoundPacking => Step::M,
            Proc::AirwayIntact | Proc::AirwayPosition | Proc::Suction | Proc::Npa | Proc::Cric | Proc::EtTube | Proc::Sga => Step::A,
            Proc::O2 | Proc::NeedleD | Proc::ChestTube | Proc::FingerThoracostomy | Proc::ChestSeal | Proc::Bvm => Step::R,
            Proc::IvAccess | Proc::IoAccess | Proc::PelvicBinder => Step::C,
            Proc::Hypothermia => Step::H,
            Proc::DressingOther | Proc::EyeShield | Proc::EviscerationCover => Step::W,
            Proc::Splint => Step::S,
            Proc::Disarmed => return None,
        })
    }
    /// SNOMED CT procedure, each looked up on tx.fhir.org 2026-12-15. `None` is sent as text.
    pub fn snomed(self) -> Option<(&'static str, &'static str)> {
        Some(match self {
            Proc::TqJunctional | Proc::TqTruncal => ("20655006", "Application of tourniquet"),
            Proc::DressingPressure => ("26906007", "Application of dressing, pressure"),
            Proc::DressingHemostatic | Proc::DressingOther => ("3895009", "Application of dressing"),
            Proc::WoundPacking => ("241019003", "Packing of wound"),
            Proc::Suction => ("230040009", "Airway suction technique"),
            Proc::Npa => ("182692007", "Nasopharyngeal airway insertion"),
            Proc::Cric => ("173067007", "Cricothyroidotomy"),
            Proc::EtTube => ("112798008", "Insertion of endotracheal tube"),
            Proc::O2 => ("57485005", "Oxygen therapy"),
            Proc::NeedleD => ("1290622004", "Needle chest decompression"),
            Proc::ChestTube => ("1381505000", "Insertion of drainage tube into pleural cavity"),
            Proc::Bvm => ("425696007", "Respiratory assist, manual, using bag-valve-mask"),
            Proc::IvAccess => ("392231009", "Intravenous cannulation"),
            Proc::IoAccess => ("430824005", "Intraosseous cannulation"),
            Proc::EyeShield => ("225696009", "Applying eye shield"),
            Proc::Splint => ("79321009", "Application of splint"),
            Proc::Hypothermia => ("241744004", "Reduction of heat loss by insulation"),
            _ => return None,
        })
    }
}

impl Mechanism {
    pub fn wound_word(self) -> &'static str {
        match self {
            Mechanism::Gsw => "Gunshot wound",
            Mechanism::Burn => "Burn",
            Mechanism::Blunt | Mechanism::Fall | Mechanism::Mvc => "Blunt injury",
            Mechanism::Artillery | Mechanism::Grenade | Mechanism::Ied | Mechanism::Landmine | Mechanism::Rpg => "Blast or fragment injury",
            Mechanism::Other => "Injury",
        }
    }
}
