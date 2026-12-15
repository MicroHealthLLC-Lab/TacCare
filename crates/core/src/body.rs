//! Body regions, limbs, SNOMED CT body-site codes and Rule-of-Nines burn area.
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum View {
    Front,
    Back,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Side {
    R,
    L,
}

impl Side {
    pub fn word(self) -> &'static str {
        match self {
            Side::R => "right",
            Side::L => "left",
        }
    }
}

/// The four tourniquet boxes on the DD 1380.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Limb {
    RArm,
    LArm,
    RLeg,
    LLeg,
}

impl Limb {
    pub const ALL: [Limb; 4] = [Limb::RArm, Limb::LArm, Limb::RLeg, Limb::LLeg];
    pub fn label(self) -> &'static str {
        match self {
            Limb::RArm => "R Arm",
            Limb::LArm => "L Arm",
            Limb::RLeg => "R Leg",
            Limb::LLeg => "L Leg",
        }
    }
    pub fn words(self) -> &'static str {
        match self {
            Limb::RArm => "right arm",
            Limb::LArm => "left arm",
            Limb::RLeg => "right leg",
            Limb::LLeg => "left leg",
        }
    }
    pub fn snomed(self) -> (&'static str, &'static str) {
        match self {
            Limb::RArm => ("6921000", "Structure of right upper limb"),
            Limb::LArm => ("80768000", "Structure of left upper limb"),
            Limb::RLeg => ("62175007", "Structure of right lower limb"),
            Limb::LLeg => ("32153003", "Structure of left lower limb"),
        }
    }
    pub fn new(side: Side, leg: bool) -> Limb {
        match (side, leg) {
            (Side::R, false) => Limb::RArm,
            (Side::L, false) => Limb::LArm,
            (Side::R, true) => Limb::RLeg,
            (Side::L, true) => Limb::LLeg,
        }
    }
}

macro_rules! regions {
    ($($id:ident, $label:literal, $words:literal, $side:expr, $front:literal, $back:literal, $code:expr;)*) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
        pub enum Region { $($id),* }
        impl Region {
            pub const ALL: &'static [Region] = &[$(Region::$id),*];
            pub fn label(self) -> &'static str { match self { $(Region::$id => $label),* } }
            pub fn words(self) -> &'static str { match self { $(Region::$id => $words),* } }
            pub fn side(self) -> Option<Side> { match self { $(Region::$id => $side),* } }
            /// Percent of body surface on (front, back). Sums to the Rule of Nines per limb.
            pub fn tbsa(self) -> (f32, f32) { match self { $(Region::$id => ($front, $back)),* } }
            /// SNOMED CT body structure, where one was verified against a terminology server.
            pub fn snomed(self) -> Option<(&'static str, &'static str)> { match self { $(Region::$id => $code),* } }
        }
    };
}

use Side::{L, R};
regions! {
    Head, "Head", "head", None, 2.5, 4.5, Some(("69536005", "Head structure"));
    Face, "Face", "face", None, 1.8, 0.0, Some(("89545001", "Face structure"));
    REye, "R Eye", "right eye", Some(R), 0.1, 0.0, Some(("726680007", "Structure of right eye region"));
    LEye, "L Eye", "left eye", Some(L), 0.1, 0.0, Some(("726675003", "Structure of left eye region"));
    Neck, "Neck", "neck", None, 0.0, 0.0, Some(("45048000", "Neck structure"));
    RChest, "R Chest", "right chest", Some(R), 4.5, 0.0, Some(("51872008", "Right thorax structure"));
    LChest, "L Chest", "left chest", Some(L), 4.5, 0.0, Some(("40768004", "Left thorax structure"));
    Abdomen, "Abdomen", "abdomen", None, 7.0, 0.0, Some(("302553009", "Entire abdomen"));
    Pelvis, "Pelvis", "pelvis", None, 2.0, 0.0, Some(("12921003", "Pelvic region"));
    Groin, "Groin", "groin", None, 1.0, 0.0, None;
    UpperBack, "Upper Back", "upper back", None, 0.0, 9.0, Some(("304037003", "Structure of upper back"));
    LowerBack, "Lower Back", "lower back", None, 0.0, 5.0, Some(("37822005", "Lower back structure"));
    Buttocks, "Buttocks", "buttocks", None, 0.0, 4.0, None;
    RUpperArm, "R Upper Arm", "right upper arm", Some(R), 2.0, 2.0, Some(("368209003", "Right upper arm structure"));
    LUpperArm, "L Upper Arm", "left upper arm", Some(L), 2.0, 2.0, Some(("368208006", "Left upper arm structure"));
    RForearm, "R Forearm", "right forearm", Some(R), 1.5, 1.5, Some(("64262003", "Structure of right forearm"));
    LForearm, "L Forearm", "left forearm", Some(L), 1.5, 1.5, Some(("66480008", "Structure of left forearm"));
    RHand, "R Hand", "right hand", Some(R), 1.0, 1.0, Some(("78791008", "Structure of right hand"));
    LHand, "L Hand", "left hand", Some(L), 1.0, 1.0, Some(("85151006", "Structure of left hand"));
    RThigh, "R Thigh", "right thigh", Some(R), 4.5, 4.5, Some(("11207009", "Structure of right thigh"));
    LThigh, "L Thigh", "left thigh", Some(L), 4.5, 4.5, Some(("61396006", "Structure of left thigh"));
    RLowerLeg, "R Lower Leg", "right lower leg", Some(R), 3.5, 3.5, Some(("32696007", "Structure of right lower leg"));
    LLowerLeg, "L Lower Leg", "left lower leg", Some(L), 3.5, 3.5, Some(("48979004", "Structure of left lower leg"));
    RFoot, "R Foot", "right foot", Some(R), 1.0, 1.0, Some(("7769000", "Structure of right foot"));
    LFoot, "L Foot", "left foot", Some(L), 1.0, 1.0, Some(("22335008", "Structure of left foot"));
}

impl Region {
    pub fn limb(self) -> Option<Limb> {
        use Region::*;
        match self {
            RUpperArm | RForearm | RHand => Some(Limb::RArm),
            LUpperArm | LForearm | LHand => Some(Limb::LArm),
            RThigh | RLowerLeg | RFoot => Some(Limb::RLeg),
            LThigh | LLowerLeg | LFoot => Some(Limb::LLeg),
            _ => None,
        }
    }
    pub fn is_eye(self) -> bool {
        matches!(self, Region::REye | Region::LEye)
    }
    pub fn is_chest(self) -> bool {
        matches!(self, Region::RChest | Region::LChest | Region::UpperBack)
    }
}

/// Exact burn percentage for the marked regions, and the value rounded to the nearest
/// 10 percent that the guidelines ask for.
pub fn burn_tbsa(marked: &[(Region, View)]) -> (f32, u32) {
    let mut seen: Vec<(Region, View)> = marked.to_vec();
    seen.sort();
    seen.dedup();
    let exact: f32 = seen
        .iter()
        .map(|(r, v)| match v {
            View::Front => r.tbsa().0,
            View::Back => r.tbsa().1,
        })
        .sum();
    (exact, ((exact / 10.0).round() as u32) * 10)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_whole_body_is_one_hundred_percent_and_each_limb_is_a_nine() {
        let total: f32 = Region::ALL.iter().map(|r| r.tbsa().0 + r.tbsa().1).sum();
        assert!((total - 100.0).abs() < 0.01, "{total}");
        for (limb, want) in [(Limb::RArm, 9.0), (Limb::LArm, 9.0), (Limb::RLeg, 18.0), (Limb::LLeg, 18.0)] {
            let s: f32 = Region::ALL.iter().filter(|r| r.limb() == Some(limb)).map(|r| r.tbsa().0 + r.tbsa().1).sum();
            assert!((s - want).abs() < 0.01, "{limb:?} {s}");
        }
    }

    #[test]
    fn burns_round_to_the_nearest_ten_and_ignore_double_marks() {
        let leg = [(Region::RThigh, View::Front), (Region::RThigh, View::Back), (Region::RLowerLeg, View::Front), (Region::RLowerLeg, View::Back), (Region::RThigh, View::Front)];
        let (exact, rounded) = burn_tbsa(&leg);
        assert_eq!((exact, rounded), (16.0, 20));
    }
}
