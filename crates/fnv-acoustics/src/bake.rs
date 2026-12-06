//! One interior's bake: its air, then its regions (stage 2: from room markers). The tool
//! (`fnvtool acoustics`) and the engine call this same function, so they bake alike.

use crate::cache::{BakedCell, BakedRegion};
use crate::grid::{flood, Air, FloodConfig};
use crate::region::{regions, Region, Split};
use crate::rooms::RoomBox;
use crate::sound_filter;
use fnv_phys::PhysWorld;

/// What a bake made.
#[derive(Debug, Clone, Default)]
pub struct Bake {
    pub air: Air,
    pub regions: Vec<Region>,
    pub split: Split,
}

impl Bake {
    /// What the cache keeps of it.
    pub fn baked(&self, cell: u32) -> BakedCell {
        BakedCell { cell, regions: self.regions.iter().map(BakedRegion::from).collect() }
    }
}

/// Flood `world`'s air from `seeds`, within the box about its colliders (one spacing more
/// each side), and split it by `rooms`. Nothing without seeds or colliders.
pub fn bake_interior(world: &mut PhysWorld, seeds: &[[f32; 3]], rooms: &[RoomBox], cfg: &FloodConfig) -> Bake {
    let filter = sound_filter();
    let Some((lo, hi)) = world.bounds(&filter) else {
        return Bake { air: Air { spacing: cfg.spacing, ..Air::default() }, ..Bake::default() };
    };
    let bounds = (lo.map(|x| x - cfg.spacing), hi.map(|x| x + cfg.spacing));
    let air = if seeds.is_empty() { Air { spacing: cfg.spacing, ..Air::default() } } else { flood(&world.queries(), &filter, seeds, bounds, cfg) };
    let (regions, split) = regions(&air, rooms);
    Bake { air, regions, split }
}
