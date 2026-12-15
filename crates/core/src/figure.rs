//! The shape of the casualty figure, shared by the screen and the printed card.
use crate::body::{Limb, Region, Side, View};

/// Outline of each part for the side of the figure on the viewer's left; the right side
/// is the mirror image. Grid is 200 by 400.
pub const HALF: &[(Region, Region, &str)] = &[
    (Region::RUpperArm, Region::LUpperArm, "M66 71 C54 71 46 79 44 92 L39 131 C43 135 51 136 55 134 L64 100 Z"),
    (Region::RForearm, Region::LForearm, "M38 135 C43 139 50 140 54 138 L47 178 C43 180 38 179 35 177 Z"),
    (Region::RHand, Region::LHand, "M34 181 C38 183 43 184 47 182 L49 196 C49 206 45 213 40 213 C33 213 29 206 29 198 Z"),
    (Region::RThigh, Region::LThigh, "M67 186 L86 186 L98 203 L95 264 C88 269 77 269 71 264 C66 240 64 212 67 186 Z"),
    (Region::RLowerLeg, Region::LLowerLeg, "M71 269 C77 273 88 273 95 269 C97 290 93 318 91 341 C87 344 80 344 77 341 C71 320 69 292 71 269 Z"),
    (Region::RFoot, Region::LFoot, "M77 346 C81 348 87 348 91 346 L92 362 C90 371 70 371 68 364 C68 358 75 353 77 346 Z"),
];
pub const FRONT: &[(Region, &str)] = &[
    (Region::Head, "M100 8 C86 8 79 18 79 30 L121 30 C121 18 114 8 100 8 Z"),
    (Region::Face, "M79 33 L121 33 C121 47 111 57 100 57 C89 57 79 47 79 33 Z"),
    (Region::Neck, "M91 58 C97 61 103 61 109 58 L111 68 C104 71 96 71 89 68 Z"),
    (Region::RChest, "M98.5 73 L88 71 C80 73 72 71 68 73 C64 84 67 104 69 122 L98.5 122 Z"),
    (Region::LChest, "M101.5 73 L112 71 C120 73 128 71 132 73 C136 84 133 104 131 122 L101.5 122 Z"),
    (Region::Abdomen, "M69 126 L131 126 C130 138 130 148 132 158 L68 158 C70 148 70 138 69 126 Z"),
    (Region::Pelvis, "M68 162 L132 162 L134 182 L66 182 Z"),
    (Region::Groin, "M89 186 L111 186 L100 201 Z"),
];
pub const BACK: &[(Region, &str)] = &[
    (Region::Head, "M100 8 C86 8 79 18 79 32 C79 47 89 57 100 57 C111 57 121 47 121 32 C121 18 114 8 100 8 Z"),
    (Region::Neck, "M91 60 C97 62 103 62 109 60 L111 68 C104 71 96 71 89 68 Z"),
    (Region::UpperBack, "M88 71 C80 73 72 71 68 73 C64 84 67 104 69 122 L131 122 C133 104 136 84 132 73 C128 71 120 73 112 71 C104 75 96 75 88 71 Z"),
    (Region::LowerBack, "M69 126 L131 126 C130 138 130 146 132 154 L68 154 C70 146 70 138 69 126 Z"),
    (Region::Buttocks, "M68 158 L132 158 L134 184 L112 184 L100 198 L88 184 L66 184 Z"),
];

pub fn center(r: Region, view: View) -> (f32, f32) {
    let left = match r {
        Region::RUpperArm | Region::LUpperArm => Some((53.0, 100.0)),
        Region::RForearm | Region::LForearm => Some((44.0, 157.0)),
        Region::RHand | Region::LHand => Some((39.0, 197.0)),
        Region::RThigh | Region::LThigh => Some((82.0, 228.0)),
        Region::RLowerLeg | Region::LLowerLeg => Some((83.0, 305.0)),
        Region::RFoot | Region::LFoot => Some((80.0, 360.0)),
        Region::REye | Region::LEye => Some((90.0, 40.0)),
        Region::RChest | Region::LChest => Some((83.0, 98.0)),
        _ => None,
    };
    if let Some((x, y)) = left {
        let on_left = (r.side() == Some(Side::R)) == (view == View::Front);
        return (if on_left { x } else { 200.0 - x }, y);
    }
    match r {
        Region::Head => (100.0, if view == View::Front { 20.0 } else { 32.0 }),
        Region::Face => (100.0, 49.0),
        Region::Neck => (100.0, 64.0),
        Region::Abdomen => (100.0, 142.0),
        Region::Pelvis => (100.0, 172.0),
        Region::Groin => (100.0, 191.0),
        Region::UpperBack => (100.0, 98.0),
        Region::LowerBack => (100.0, 140.0),
        _ => (100.0, 174.0),
    }
}

/// Red band across a limb that has a tourniquet on it.
pub fn band(l: Limb, view: View) -> &'static str {
    let left = matches!(l, Limb::RArm | Limb::RLeg) == (view == View::Front);
    match (matches!(l, Limb::RArm | Limb::LArm), left) {
        (true, true) => "M43 84 L66 90",
        (true, false) => "M157 84 L134 90",
        (false, true) => "M63 206 L98 209",
        (false, false) => "M137 206 L102 209",
    }
}

