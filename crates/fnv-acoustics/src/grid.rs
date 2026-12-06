//! The points of the air that can be reached [design: docs/design/baked-room-reverb.md,
//! "Interiors" step 1].
//!
//! The grid's points are the multiples of its spacing in the cell's own coordinates, as the
//! bounce-light grid's are (`nvf_rtgi::grid`; that one floods the drawn triangles, this
//! one the physics world, so the rule is the same and the code is not shared). Each seed
//! (a place a player stands) starts the points of the grid cube about it that are air
//! ([`Measure::inside`] is false: no ray starts in a collider) and that it sees.
//!
//! A point most of whose rays escape is not the cell's air but the void about it
//! ([`FloodConfig::most_escape`]): an interior's collision has gaps (windows, door frames,
//! the outside of its walls left open), and without this the flood went out through them
//! and filled the bounds [observed 2026-12-06: GSProspectorSaloonInterior, every level of
//! the bounds full and the median point's escape 0.8]. From there the flood takes every
//! neighbour along an axis that is air, inside the bounds, with nothing between the two
//! ([`crate::sound_filter`]). Each point is measured once; the measure decides it is air.

use crate::measure::{measure, Measure};
use fnv_phys::{Filter, Queries};
use rayon::prelude::*;
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// A point of the grid, as multiples of the spacing.
pub type Place = [i32; 3];

/// How the flood is made.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct FloodConfig {
    /// Between the points, game units.
    pub spacing: f32,
    /// Rays per point.
    pub rays: usize,
    /// How far each ray looks, game units.
    pub reach: f32,
    /// Points reached at most; the flood stops there.
    pub most_points: usize,
    /// The largest share of a point's rays that may escape for it to be air [design].
    pub most_escape: f32,
}

impl Default for FloodConfig {
    fn default() -> FloodConfig {
        FloodConfig { spacing: crate::SPACING, rays: crate::RAYS, reach: crate::REACH, most_points: 250_000, most_escape: 0.4 }
    }
}

/// How a flood went.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize)]
pub struct Coverage {
    pub seeds: usize,
    /// Seeds that started no point (none of the cube about them is air they see).
    pub seeds_unplaced: usize,
    /// Points measured, of them those inside geometry, and those in the void (more than
    /// [`FloodConfig::most_escape`] of their rays escaped).
    pub measured: usize,
    pub inside: usize,
    pub void: usize,
    /// Points reached.
    pub reached: usize,
    /// Open steps between two reached neighbours.
    pub links: usize,
    /// The flood stopped at [`FloodConfig::most_points`].
    pub full: bool,
}

/// The air reached, each point with its measure.
#[derive(Debug, Clone, Default)]
pub struct Air {
    pub spacing: f32,
    pub points: BTreeMap<Place, Measure>,
    /// The open steps between reached neighbours, as (lower, higher) place.
    pub links: BTreeSet<[Place; 2]>,
    pub coverage: Coverage,
}

impl Air {
    /// The sides of the points' cubes that face no open step to a reached neighbour: a
    /// wall, a floor or a closed way between two points [design: a box room's walls,
    /// counted in squares of the spacing].
    pub fn boundary_faces(&self) -> usize {
        6 * self.points.len() - 2 * self.links.len()
    }

    /// Where a place is, game units.
    pub fn at(&self, p: Place) -> [f32; 3] {
        point(p, self.spacing)
    }
}

pub fn point(at: Place, spacing: f32) -> [f32; 3] {
    at.map(|c| c as f32 * spacing)
}

fn neighbours(at: Place) -> [Place; 6] {
    std::array::from_fn(|i| {
        let mut to = at;
        to[i / 2] += if i % 2 == 0 { -1 } else { 1 };
        to
    })
}

/// The eight places at the corners of the grid cube about `p`.
fn corners(p: [f32; 3], spacing: f32) -> [Place; 8] {
    let low: Place = std::array::from_fn(|k| (p[k] / spacing).floor() as i32);
    std::array::from_fn(|i| [low[0] + (i & 1) as i32, low[1] + ((i >> 1) & 1) as i32, low[2] + ((i >> 2) & 1) as i32])
}

/// Nothing the filter takes lies between `a` and `b`.
fn clear(q: &Queries, filter: &Filter, a: [f32; 3], b: [f32; 3]) -> bool {
    let d = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
    let len = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
    len == 0.0 || q.ray(a, d, len, filter).is_none()
}

/// Flood the air from `seeds` within `bounds` (lowest corner, highest; game units).
pub fn flood(q: &Queries, filter: &Filter, seeds: &[[f32; 3]], bounds: ([f32; 3], [f32; 3]), cfg: &FloodConfig) -> Air {
    let s = cfg.spacing;
    let dirs = crate::directions(cfg.rays);
    let lo: Place = std::array::from_fn(|k| (bounds.0[k] / s).floor() as i32);
    let hi: Place = std::array::from_fn(|k| (bounds.1[k] / s).ceil() as i32);
    let in_bounds = |p: &Place| (0..3).all(|k| p[k] >= lo[k] && p[k] <= hi[k]);
    let mut measured: HashMap<Place, Measure> = HashMap::new();
    let measure_new = |places: &mut Vec<Place>, measured: &mut HashMap<Place, Measure>| {
        places.sort_unstable();
        places.dedup();
        places.retain(|p| !measured.contains_key(p));
        let made: Vec<(Place, Measure)> = places.par_iter().map(|&p| (p, measure(q, filter, point(p, s), &dirs, cfg.reach))).collect();
        measured.extend(made);
    };
    let air = |measured: &HashMap<Place, Measure>, p: &Place| measured.get(p).is_some_and(|m| !m.inside() && m.escape() <= cfg.most_escape);

    let mut cov = Coverage { seeds: seeds.len(), ..Coverage::default() };
    // Seeds: the corners of their cubes that are air and that they see.
    let mut wanted: Vec<Place> = seeds.iter().flat_map(|&p| corners(p, s)).filter(|p| in_bounds(p)).collect();
    measure_new(&mut wanted, &mut measured);
    let seen: Vec<Vec<Place>> = seeds
        .par_iter()
        .map(|&p| corners(p, s).into_iter().filter(|c| in_bounds(c) && air(&measured, c) && clear(q, filter, p, point(*c, s))).collect())
        .collect();
    let mut reached: BTreeSet<Place> = BTreeSet::new();
    let mut edge: Vec<Place> = Vec::new();
    for found in &seen {
        if found.is_empty() {
            cov.seeds_unplaced += 1;
        }
        for &c in found {
            if reached.insert(c) {
                edge.push(c);
            }
        }
    }
    // Steps already found open, as (lower, higher) place.
    let mut links: BTreeSet<[Place; 2]> = BTreeSet::new();
    let key = |a: Place, b: Place| if a < b { [a, b] } else { [b, a] };
    while !edge.is_empty() && !cov.full {
        let steps: Vec<(Place, Place)> = edge.iter().flat_map(|&a| neighbours(a).into_iter().map(move |b| (a, b))).filter(|(_, b)| in_bounds(b) && !reached.contains(b)).collect();
        let mut wanted: Vec<Place> = steps.iter().map(|s| s.1).collect();
        measure_new(&mut wanted, &mut measured);
        let open: Vec<(Place, Place)> = steps.into_par_iter().filter(|(a, b)| air(&measured, b) && clear(q, filter, point(*a, s), point(*b, s))).collect();
        let mut next = Vec::new();
        for (a, b) in open {
            links.insert(key(a, b));
            if reached.len() >= cfg.most_points {
                cov.full = true;
                break;
            }
            if reached.insert(b) {
                next.push(b);
            }
        }
        edge = next;
    }
    // Every open step between two reached neighbours, not only those the flood went by.
    let more: Vec<[Place; 2]> = reached
        .iter()
        .flat_map(|&a| (0..3).map(move |k| {
            let mut b = a;
            b[k] += 1;
            [a, b]
        }))
        .filter(|l| reached.contains(&l[1]) && !links.contains(l))
        .collect();
    let more: Vec<[Place; 2]> = more.into_par_iter().filter(|[a, b]| clear(q, filter, point(*a, s), point(*b, s))).collect();
    links.extend(more);
    links.retain(|[a, b]| reached.contains(a) && reached.contains(b));

    cov.measured = measured.len();
    cov.inside = measured.values().filter(|m| m.inside()).count();
    cov.void = measured.values().filter(|m| !m.inside() && m.escape() > cfg.most_escape).count();
    cov.reached = reached.len();
    cov.links = links.len();
    let points = reached.into_iter().map(|p| (p, measured[&p])).collect();
    Air { spacing: s, points, links, coverage: cov }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sound_filter;
    use crate::test_world::{room, world};

    fn cfg() -> FloodConfig {
        FloodConfig { rays: 32, ..FloodConfig::default() }
    }

    #[test]
    fn a_closed_room_fills_with_air_and_nothing_else() {
        // 640 × 384 × 256 inside: grid points at x 64..576 (9), y 64..320 (5), z 64..192 (3).
        let mut w = world(vec![room([0.0; 3], [640.0, 384.0, 256.0], 0)]);
        let q = w.queries();
        let bounds = ([-1000.0; 3], [2000.0; 3]);
        let air = flood(&q, &sound_filter(), &[[300.0, 200.0, 100.0]], bounds, &cfg());
        assert_eq!(air.coverage.reached, 9 * 5 * 3, "{:?}", air.coverage);
        assert_eq!(air.coverage.seeds_unplaced, 0);
        assert!(!air.coverage.full);
        // A box of n points has 3n − (the faces' counts) links; its boundary is its outside.
        assert_eq!(air.boundary_faces(), 2 * (9 * 5 + 9 * 3 + 5 * 3));
        assert!(air.points.values().all(|m| m.escape() == 0.0));
    }

    #[test]
    fn a_wall_with_a_door_joins_two_rooms_and_a_closed_wall_does_not() {
        // Two rooms side by side, sharing the wall at x = 640.
        let left = room([0.0; 3], [640.0, 384.0, 256.0], 0);
        let right = room([640.0, 0.0, 0.0], [1280.0, 384.0, 256.0], 0);
        let mut w = world(vec![left, right]);
        let q = w.queries();
        let bounds = ([-1000.0; 3], [3000.0; 3]);
        let air = flood(&q, &sound_filter(), &[[300.0, 200.0, 100.0]], bounds, &cfg());
        assert_eq!(air.coverage.reached, 9 * 5 * 3, "the right room is not reached: {:?}", air.coverage);
        let both = flood(&q, &sound_filter(), &[[300.0, 200.0, 100.0], [1000.0, 200.0, 100.0]], bounds, &cfg());
        assert_eq!(both.coverage.reached, 2 * 9 * 5 * 3);
        // The wall between them is closed: no link across it.
        assert_eq!(both.boundary_faces(), 2 * air.boundary_faces());
    }

    #[test]
    fn a_seed_inside_a_solid_places_nothing_and_the_limit_stops_a_flood() {
        let mut w = world(vec![room([0.0; 3], [640.0, 384.0, 256.0], 0)]);
        let q = w.queries();
        let bounds = ([-1000.0; 3], [2000.0; 3]);
        // Outside the room is the void: most rays escape. With the escape let through, the
        // flood fills the bounds round the room and never enters it.
        let out = flood(&q, &sound_filter(), &[[-100.0, 200.0, 100.0]], bounds, &cfg());
        assert_eq!((out.coverage.reached, out.coverage.seeds_unplaced), (0, 1));
        let open = flood(&q, &sound_filter(), &[[-100.0, 200.0, 100.0]], bounds, &FloodConfig { most_escape: 1.0, ..cfg() });
        assert!(open.coverage.reached > 1000, "{:?}", open.coverage);
        assert!(!open.points.contains_key(&[5, 3, 2]), "the room's middle");
        // In a solid box: the seed places nothing.
        let mut solid = world(vec![fnv_collide::Shape::Box { half_extents: [200.0; 3] }]);
        let q2 = solid.queries();
        let none = flood(&q2, &sound_filter(), &[[10.0, 10.0, 10.0]], bounds, &cfg());
        assert_eq!((none.coverage.reached, none.coverage.seeds_unplaced), (0, 1));
        let small = flood(&q, &sound_filter(), &[[300.0, 200.0, 100.0]], bounds, &FloodConfig { most_points: 20, ..cfg() });
        assert!(small.coverage.full && small.coverage.reached <= 20 + 8, "{:?}", small.coverage);
    }

    #[test]
    fn the_bounds_hold_the_flood() {
        let mut w = world(vec![room([0.0; 3], [640.0, 384.0, 256.0], 0)]);
        let q = w.queries();
        let air = flood(&q, &sound_filter(), &[[300.0, 200.0, 100.0]], ([0.0; 3], [320.0, 384.0, 256.0]), &cfg());
        assert_eq!(air.coverage.reached, 5 * 5 * 3);
    }
}
