//! How much sound a surface takes in, by the Havok material of the triangle a ray meets.
//!
//! The codes are nif.xml's `Fallout3HavokMaterial` [documented: 32 materials, then the
//! same again as platforms, stairs and stair platforms (code mod 32); audio.md §11.1].
//! The absorption of each is ours [design]: starting values in the range textbook tables
//! give for such surfaces (bare stone and metal take in little, cloth, earth and growth a
//! lot, more of the high band than the low), to be tuned by ear. Small loose things
//! (bottles, cans, guns) take the value of what they are made of; the sound filter passes
//! most of them anyway.

/// The 32 material names, by code mod 32 [documented: nif.xml `Fallout3HavokMaterial`].
pub const NAMES: [&str; 32] = [
    "STONE",
    "CLOTH",
    "DIRT",
    "GLASS",
    "GRASS",
    "METAL",
    "ORGANIC",
    "SKIN",
    "WATER",
    "WOOD",
    "HEAVY_STONE",
    "HEAVY_METAL",
    "HEAVY_WOOD",
    "CHAIN",
    "BOTTLECAP",
    "ELEVATOR",
    "HOLLOW_METAL",
    "SHEET_METAL",
    "SAND",
    "BROKEN_CONCRETE",
    "VEHICLE_BODY",
    "VEHICLE_PART_SOLID",
    "VEHICLE_PART_HOLLOW",
    "BARREL",
    "BOTTLE",
    "SODA_CAN",
    "PISTOL",
    "RIFLE",
    "SHOPPING_CART",
    "LUNCHBOX",
    "BABY_RATTLE",
    "RUBBER_BALL",
];

/// Absorption coefficients, low band (about 125–500 Hz) and high band (about 2–4 kHz),
/// by code mod 32 [design].
pub const ABSORPTION: [[f32; 2]; 32] = [
    [0.02, 0.04], // STONE
    [0.15, 0.60], // CLOTH
    [0.15, 0.40], // DIRT
    [0.25, 0.05], // GLASS: window panes take in the low band
    [0.15, 0.55], // GRASS
    [0.05, 0.05], // METAL
    [0.20, 0.50], // ORGANIC
    [0.20, 0.50], // SKIN
    [0.01, 0.02], // WATER
    [0.12, 0.08], // WOOD: panels take in the low band
    [0.02, 0.03], // HEAVY_STONE
    [0.02, 0.03], // HEAVY_METAL
    [0.08, 0.07], // HEAVY_WOOD
    [0.05, 0.05], // CHAIN
    [0.05, 0.05], // BOTTLECAP
    [0.05, 0.05], // ELEVATOR
    [0.10, 0.05], // HOLLOW_METAL
    [0.10, 0.05], // SHEET_METAL
    [0.25, 0.60], // SAND
    [0.04, 0.08], // BROKEN_CONCRETE
    [0.10, 0.05], // VEHICLE_BODY
    [0.05, 0.05], // VEHICLE_PART_SOLID
    [0.10, 0.05], // VEHICLE_PART_HOLLOW
    [0.10, 0.05], // BARREL
    [0.25, 0.05], // BOTTLE
    [0.10, 0.05], // SODA_CAN
    [0.05, 0.05], // PISTOL
    [0.05, 0.05], // RIFLE
    [0.10, 0.05], // SHOPPING_CART
    [0.10, 0.05], // LUNCHBOX
    [0.10, 0.10], // BABY_RATTLE
    [0.10, 0.10], // RUBBER_BALL
];

/// Of a surface without a material code (the landscape, a convex shape whose material was
/// not read): earth [design], as impacts take it (`fnv_combat::fx::impact_material`).
pub const NO_CODE: [f32; 2] = ABSORPTION[2];

/// The absorption of a hit's material code (low band, high band).
pub fn absorption(code: Option<u32>) -> [f32; 2] {
    match code {
        Some(c) => ABSORPTION[(c % 32) as usize],
        None => NO_CODE,
    }
}

/// The name of a material code; "none" without one.
pub fn name(code: Option<u32>) -> &'static str {
    match code {
        Some(c) => NAMES[(c % 32) as usize],
        None => "none",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_wrap_and_every_value_is_a_share() {
        assert_eq!(absorption(Some(0)), ABSORPTION[0]);
        // Stone stairs (64) are stone.
        assert_eq!(absorption(Some(64)), absorption(Some(0)));
        assert_eq!(name(Some(73)), "WOOD");
        assert_eq!(name(None), "none");
        assert_eq!(absorption(None), absorption(Some(2)));
        for a in ABSORPTION {
            assert!(a.iter().all(|v| (0.0..1.0).contains(v)));
        }
        // Hard surfaces take in less than soft ones in the high band.
        assert!(absorption(Some(0))[1] < absorption(Some(1))[1]);
    }
}
