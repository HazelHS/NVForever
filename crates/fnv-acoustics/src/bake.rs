//! One interior's bake: its air, then its regions (room markers, then grown) and openings.
//! The tool (`fnvtool acoustics`) and the engine call this same function, so they bake
//! alike.

use crate::cache::{BakedCell, BakedRegion};
use crate::grid::{flood, Air, FloodConfig};
use crate::region::{regions, Opening, Region, Regions, Split};
use crate::rooms::RoomBox;
use crate::sound_filter;
use fnv_phys::PhysWorld;

/// What a bake made.
#[derive(Debug, Clone, Default)]
pub struct Bake {
    pub air: Air,
    pub regions: Vec<Region>,
    pub openings: Vec<Opening>,
    pub split: Split,
}

impl Bake {
    /// What the cache keeps of it.
    pub fn baked(&self, cell: u32) -> BakedCell {
        BakedCell { cell, regions: self.regions.iter().map(BakedRegion::from).collect(), openings: self.openings.clone() }
    }
}

/// Flood `world`'s air from `seeds`, within the box about its colliders (one spacing more
/// each side), and split it into regions by `rooms` and by its shape. Nothing without
/// seeds or colliders.
pub fn bake_interior(world: &mut PhysWorld, seeds: &[[f32; 3]], rooms: &[RoomBox], cfg: &FloodConfig) -> Bake {
    let filter = sound_filter();
    let empty = || Bake { air: Air { spacing: cfg.spacing, ..Air::default() }, ..Bake::default() };
    let Some((lo, hi)) = world.bounds(&filter) else { return empty() };
    if seeds.is_empty() {
        return empty();
    }
    let bounds = (lo.map(|x| x - cfg.spacing), hi.map(|x| x + cfg.spacing));
    let air = flood(&world.queries(), &filter, seeds, bounds, cfg);
    let Regions { regions, openings, split } = regions(&air, rooms);
    Bake { air, regions, openings, split }
}
