//! Outdoors: a grid of probes at head height over each exterior square, and the reverb
//! between them [design: docs/design/baked-room-reverb.md, "Exteriors"; stage 4].
//!
//! - **Probes**: [`GRID`] × [`GRID`] over a square, [`PROBE_SPACING`] apart at the middles
//!   of its subsquares. A probe stands [`HEAD`] above the ground under it: the topmost
//!   surface a ray straight down meets that is the land (the heightfield, or a reference
//!   on the Terrain or Ground layer), not a roof or a bridge deck (the grid is 2D, so the
//!   street's probe is what a listener on a roof reads, as the design accepts); with no
//!   land under it, the topmost surface.
//! - **Empty probes**: off the land (nothing under it), its head under water, its head
//!   inside a collider, or no ray escaping at all (a closed building shell around it).
//!   A listener never stands there; the blend fills them from their neighbours.
//! - **Measures** ([`directions`]): 32 rays up to [`OUT_REACH`]: a level ring of 16, 6 at
//!   30° up, 6 at 60° up and 4 near straight up. A ray *returns* sound when it meets a
//!   surface within 60° of head-on ([`RETURNS_COS`]); one that escapes or grazes a surface
//!   (a gentle slope of the land, a wall along the street) sends it on. Kept, a byte each
//!   ([`Probe`]): the share not returning (openness), the ring's mean distance to the walls
//!   that return, how many ring directions return, and the share of the 4 near-vertical
//!   rays returning (cover). Counting every hit, Goodsprings, an open desert town, came out
//!   walled on 0.8 of its ring and wet everywhere: the ring met the rising land [observed
//!   2026-12-06].
//! - **Reverb** ([`crate::params::Params::from_probe`]): open ground plays dry; walls add
//!   reflections at their distance, enclosure and cover the reverb.
//! - **Where the listener is** ([`blend_at`]): the 4 probes around it, bilinear; an empty
//!   one takes the mean of the others.
//!
//! A square is baked in the world of its 3 × 3 squares (rays reach one square at most), as
//! the engine's physics loads them around the player and `fnvtool phys cell --radius 1`
//! builds them, so tool and engine bake alike.

use crate::sound_filter;
use fnv_phys::layers;
use fnv_phys::{Owner, PhysWorld, Queries};
use rayon::prelude::*;
use serde::Serialize;

/// Probes along each side of a square [design].
pub const GRID: usize = 16;
/// Between probes, game units: a square (4096) over [`GRID`].
pub const PROBE_SPACING: f32 = 256.0;
/// An exterior square's side, game units [documented: fnv_world::cell_of].
pub const SQUARE: f32 = 4096.0;
/// Head height over the ground, game units [design].
pub const HEAD: f32 = 120.0;
/// How far a probe's ray looks [design: one square].
pub const OUT_REACH: f32 = 4096.0;
/// Rays in the level ring.
pub const RING: usize = 16;
/// Of [`directions`], the near-vertical rays (the last ones).
pub const TOP: usize = 4;
/// A wall distance byte is this many units [design: 255 × 16 = 4080, the reach].
pub const DISTANCE_STEP: f32 = 16.0;
/// A ray returns sound when the surface it meets is this near head-on (the cosine of the
/// angle between the ray and the surface's normal, either face) [design: 60°].
pub const RETURNS_COS: f32 = 0.5;
/// The walls byte of an empty probe.
const EMPTY: u8 = 255;

/// The 32 directions a probe casts: the ring, 6 at 30°, 6 at 60° (between the ring's),
/// then [`TOP`] at 80°.
pub fn directions() -> Vec<[f32; 3]> {
    let at = |elev: f32, az: f32| {
        let (e, a) = (elev.to_radians(), az.to_radians());
        [e.cos() * a.cos(), e.cos() * a.sin(), e.sin()]
    };
    let mut d: Vec<[f32; 3]> = (0..RING).map(|k| at(0.0, k as f32 * 360.0 / RING as f32)).collect();
    d.extend((0..6).map(|k| at(30.0, 30.0 + k as f32 * 60.0)));
    d.extend((0..6).map(|k| at(60.0, k as f32 * 60.0)));
    d.extend((0..TOP).map(|k| at(80.0, 45.0 + k as f32 * 90.0)));
    d
}

/// One probe's measures as kept: 4 bytes, or empty.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize)]
pub struct Bytes(pub [u8; 4]);

/// A probe's measures as numbers.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize)]
pub struct Probe {
    /// Share of the rays escaping, 0–1.
    pub openness: f32,
    /// The ring's mean distance to the walls it meets, game units (0 without walls).
    pub wall_distance: f32,
    /// Share of the ring meeting a wall, 0–1.
    pub walls: f32,
    /// Share of the near-vertical rays meeting something, 0–1.
    pub cover: f32,
}

impl Bytes {
    pub const EMPTY: Bytes = Bytes([0, 0, EMPTY, 0]);

    pub fn is_empty(self) -> bool {
        self.0[2] == EMPTY
    }

    pub fn probe(self) -> Option<Probe> {
        if self.is_empty() {
            return None;
        }
        let [o, d, w, c] = self.0;
        Some(Probe { openness: o as f32 / 254.0, wall_distance: d as f32 * DISTANCE_STEP, walls: w.min(RING as u8) as f32 / RING as f32, cover: c as f32 / 254.0 })
    }
}

/// An exterior square's probes, row by row from its south-west corner (`y` then `x`).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ProbeGrid {
    /// The worldspace (FormID) and the square.
    pub world: u32,
    pub grid: (i32, i32),
    pub probes: Vec<Bytes>,
}

impl ProbeGrid {
    /// Where probe (`i`, `j`) stands across the ground, game units.
    pub fn xy(&self, i: usize, j: usize) -> [f32; 2] {
        [self.grid.0 as f32 * SQUARE + (i as f32 + 0.5) * PROBE_SPACING, self.grid.1 as f32 * SQUARE + (j as f32 + 0.5) * PROBE_SPACING]
    }

    pub fn at(&self, i: usize, j: usize) -> Bytes {
        self.probes[j * GRID + i]
    }
}

/// One probe at (`x`, `y`): the ground under it between `top` and `bottom` (heights), then
/// its rays.
pub fn probe_at(q: &Queries, x: f32, y: f32, top: f32, bottom: f32, dirs: &[[f32; 3]]) -> Bytes {
    let filter = sound_filter();
    let hits = q.ray_all([x, y, top], [0.0, 0.0, -1.0], top - bottom, &filter);
    let Some(ground) = hits.iter().find(|h| is_land(h.owner)).or(hits.first()) else { return Bytes::EMPTY };
    let p = [x, y, ground.point[2] + HEAD];
    if q.water_surface_for(p).is_some_and(|w| w > p[2]) {
        return Bytes::EMPTY;
    }
    let hits: Vec<Option<(f32, bool)>> = dirs
        .iter()
        .map(|d| q.ray(p, *d, OUT_REACH, &filter).map(|h| (h.distance, (h.normal[0] * d[0] + h.normal[1] * d[1] + h.normal[2] * d[2]).abs() >= RETURNS_COS)))
        .collect();
    if hits.iter().any(|h| h.is_some_and(|(d, _)| d <= 0.0)) || hits.iter().all(Option::is_some) {
        return Bytes::EMPTY;
    }
    // Only what returns sound counts from here.
    let found: Vec<Option<f32>> = hits.iter().map(|h| h.filter(|(_, back)| *back).map(|(d, _)| d)).collect();
    let escaped = found.iter().filter(|h| h.is_none()).count();
    let ring: Vec<f32> = found[..RING].iter().flatten().copied().collect();
    let mean = if ring.is_empty() { 0.0 } else { ring.iter().sum::<f32>() / ring.len() as f32 };
    let covered = found[found.len() - TOP..].iter().filter(|h| h.is_some()).count();
    let share = |n: usize, of: usize| ((n as f32 / of as f32) * 254.0).round() as u8;
    Bytes([share(escaped, found.len()), (mean / DISTANCE_STEP).round().min(254.0) as u8, ring.len() as u8, share(covered, TOP)])
}

/// The land: the heightfield, or a reference on the Terrain or Ground layer.
fn is_land(o: Owner) -> bool {
    match o {
        Owner::Terrain { .. } => true,
        Owner::Ref { layer, .. } => layer == layers::TERRAIN || layer == layers::GROUND,
        _ => false,
    }
}

/// Bake the square `grid` of `world_id` from `world` (its 3 × 3 squares loaded).
pub fn bake_exterior(world: &mut PhysWorld, world_id: u32, grid: (i32, i32)) -> ProbeGrid {
    let filter = sound_filter();
    let (lo, hi) = world.bounds(&filter).unwrap_or(([0.0; 3], [0.0; 3]));
    let (top, bottom) = (hi[2] + 64.0, lo[2] - 64.0);
    let dirs = directions();
    let mut out = ProbeGrid { world: world_id, grid, probes: vec![Bytes::EMPTY; GRID * GRID] };
    if hi[2] <= lo[2] {
        return out;
    }
    let q = world.queries();
    let places: Vec<(usize, [f32; 2])> = (0..GRID * GRID).map(|k| (k, out.xy(k % GRID, k / GRID))).collect();
    let made: Vec<(usize, Bytes)> = places.par_iter().map(|&(k, [x, y])| (k, probe_at(&q, x, y, top, bottom, &dirs))).collect();
    for (k, b) in made {
        out.probes[k] = b;
    }
    out
}

/// The measures at `p` from the 4 probes around it (bilinear; past the outer probes, the
/// outer ones), an empty one taking the mean of the others; `None` when all 4 are empty.
/// Wall distances are blended by each probe's share of walls.
pub fn blend_at(g: &ProbeGrid, p: [f32; 3]) -> Option<Probe> {
    let local = |k: usize| ((p[k] - [g.grid.0, g.grid.1][k] as f32 * SQUARE) / PROBE_SPACING - 0.5).clamp(0.0, (GRID - 1) as f32);
    let (u, v) = (local(0), local(1));
    let (i0, j0) = ((u.floor() as usize).min(GRID - 2), (v.floor() as usize).min(GRID - 2));
    let (fu, fv) = (u - i0 as f32, v - j0 as f32);
    let corners = [(i0, j0, (1.0 - fu) * (1.0 - fv)), (i0 + 1, j0, fu * (1.0 - fv)), (i0, j0 + 1, (1.0 - fu) * fv), (i0 + 1, j0 + 1, fu * fv)];
    let probes: Vec<(Option<Probe>, f32)> = corners.iter().map(|&(i, j, w)| (g.at(i, j).probe(), w)).collect();
    let known: Vec<Probe> = probes.iter().filter_map(|(p, _)| *p).collect();
    if known.is_empty() {
        return None;
    }
    let n = known.len() as f32;
    let fill = Probe {
        openness: known.iter().map(|p| p.openness).sum::<f32>() / n,
        wall_distance: weighted_distance(known.iter().map(|p| (*p, 1.0))),
        walls: known.iter().map(|p| p.walls).sum::<f32>() / n,
        cover: known.iter().map(|p| p.cover).sum::<f32>() / n,
    };
    let full: Vec<(Probe, f32)> = probes.iter().map(|(p, w)| (p.unwrap_or(fill), *w)).collect();
    Some(Probe {
        openness: full.iter().map(|(p, w)| p.openness * w).sum(),
        wall_distance: weighted_distance(full.iter().copied()),
        walls: full.iter().map(|(p, w)| p.walls * w).sum(),
        cover: full.iter().map(|(p, w)| p.cover * w).sum(),
    })
}

fn weighted_distance(ps: impl Iterator<Item = (Probe, f32)>) -> f32 {
    let (mut sum, mut weight) = (0.0, 0.0);
    for (p, w) in ps {
        sum += p.wall_distance * p.walls * w;
        weight += p.walls * w;
    }
    if weight > 0.0 {
        sum / weight
    } else {
        0.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_world::world_on;
    use fnv_collide::Shape;

    fn slab(lo: [f32; 3], hi: [f32; 3]) -> Shape {
        crate::test_world::room(lo, hi, 0)
    }

    #[test]
    fn directions_are_a_ring_two_cones_and_a_top() {
        let d = directions();
        assert_eq!(d.len(), 32);
        assert!(d[..RING].iter().all(|v| v[2].abs() < 1e-6));
        assert!(d[RING..RING + 6].iter().all(|v| (v[2] - 0.5).abs() < 1e-4));
        assert!(d[d.len() - TOP..].iter().all(|v| v[2] > 0.98));
        for v in &d {
            assert!((v.iter().map(|x| x * x).sum::<f32>() - 1.0).abs() < 1e-5);
        }
    }

    #[test]
    fn bytes_read_back() {
        let b = Bytes([127, 50, 8, 254]);
        let p = b.probe().unwrap();
        assert!((p.openness - 0.5).abs() < 0.01 && p.wall_distance == 800.0 && p.walls == 0.5 && p.cover == 1.0);
        assert!(Bytes::EMPTY.is_empty() && Bytes::EMPTY.probe().is_none());
    }

    /// Open ground with a street of two long walls along y, 600 apart, and a roofed
    /// passage over part of it: the open ground is open, the street walled on two sides,
    /// the passage covered, and inside a closed box nothing.
    #[test]
    fn a_street_is_walled_open_ground_is_open_and_a_shell_is_empty() {
        let ground = slab([-6000.0, -6000.0, -100.0], [10000.0, 10000.0, 0.0]);
        let west = slab([1500.0, 0.0, 0.0], [1700.0, 4096.0, 800.0]);
        let east = slab([2300.0, 0.0, 0.0], [2500.0, 4096.0, 800.0]);
        let roof = slab([1700.0, 3000.0, 600.0], [2300.0, 3500.0, 700.0]);
        let shell = slab([3250.0, 200.0, 0.0], [3800.0, 800.0, 500.0]);
        let mut w = world_on(vec![(ground, layers::TERRAIN), (west, layers::STATIC), (east, layers::STATIC), (roof, layers::STATIC), (shell, layers::STATIC)]);
        let g = bake_exterior(&mut w, 0x3C, (0, 0));
        assert_eq!(g.probes.len(), GRID * GRID);
        // Probe (i, j) stands at (128 + 256 i, 128 + 256 j).
        let open = g.at(1, 1).probe().unwrap();
        assert!(open.openness > 0.6 && open.walls < 0.5 && open.cover == 0.0, "{open:?}");
        let street = g.at(7, 4).probe().unwrap(); // x 1920, y 1152: between the walls
        assert!(street.walls >= 0.25 && street.openness < open.openness, "{street:?}");
        assert!(street.wall_distance > 150.0 && street.wall_distance < 2500.0, "{street:?}");
        let passage = g.at(7, 12).probe().unwrap(); // y 3200: under the roof
        assert_eq!(passage.cover, 1.0, "{passage:?}");
        assert!(g.at(13, 1).is_empty(), "inside the shell: {:?}", g.at(13, 1));
        // Blending: halfway between two probes, between their values.
        let a = g.at(7, 4).probe().unwrap();
        let b = g.at(8, 4).probe().unwrap();
        let mid = blend_at(&g, [2048.0, 1152.0, 0.0]).unwrap();
        assert!((mid.openness - (a.openness + b.openness) / 2.0).abs() < 1e-4, "{mid:?} {a:?} {b:?}");
        // Next to the shell, the empty probe takes its neighbours' values.
        let near = blend_at(&g, [3328.0, 384.0, 0.0]).unwrap();
        assert!(near.openness > 0.0);
    }

    #[test]
    fn nothing_under_a_probe_leaves_it_empty() {
        let mut w = world_on(vec![(slab([0.0, 0.0, -100.0], [300.0, 300.0, 0.0]), layers::TERRAIN)]);
        let g = bake_exterior(&mut w, 1, (0, 0));
        assert!(!g.at(0, 0).is_empty());
        assert!(g.at(5, 5).is_empty());
        assert!(blend_at(&g, [3000.0, 3000.0, 0.0]).is_none());
    }
}
