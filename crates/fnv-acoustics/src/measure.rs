//! What the rays from one point of the air meet [design: docs/design/baked-room-reverb.md,
//! "Interiors" step 2].

use crate::material;
use fnv_phys::{Filter, Queries};
use serde::Serialize;

/// The nearest hits whose mean is a point's [`Measure::early`] [design: about one per
/// side of a box room and its floor and ceiling, the first reflections].
pub const EARLY: usize = 6;

/// What a point's rays met. Distances are game units.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Measure {
    pub rays: u16,
    /// Rays that met a surface within the reach; the rest escaped.
    pub hits: u16,
    /// A ray started inside a collider (hit at distance 0).
    pub started_inside: bool,
    /// Mean and standard deviation of the hit distances (0 without hits).
    pub mean: f32,
    pub spread: f32,
    /// The nearest hit, and the mean of the [`EARLY`] nearest (0 without hits).
    pub nearest: f32,
    pub early: f32,
    /// Mean absorption of the surfaces met, low and high band ([`material::absorption`]).
    pub absorption: [f32; 2],
    /// Hits by material code mod 32; the last place counts hits without a code.
    #[serde(skip)]
    pub materials: [u8; 33],
}

impl Measure {
    /// The share of the rays that escaped.
    pub fn escape(&self) -> f32 {
        if self.rays == 0 {
            return 0.0;
        }
        1.0 - self.hits as f32 / self.rays as f32
    }

    /// The point is inside geometry, not in the air: a ray started in a collider.
    ///
    /// Not the bounce-light grid's rule (more than a quarter of the surfaces met from
    /// behind, `nvf_rtgi::gather::Probe::inside`): the collision meshes' triangles do not
    /// all face the rooms, so points in a room's air meet many backs [observed
    /// 2026-12-06: GSProspectorSaloonInterior, 597 of its 747 measured points met more
    /// than a quarter of backs, most 30–50 %]. A point inside a closed mesh is kept out
    /// by the flood instead: no clear step crosses a surface (`crate::grid`).
    pub fn inside(&self) -> bool {
        self.started_inside
    }
}

/// Cast a ray along each of `directions` from `p`, each up to `reach`.
pub fn measure(q: &Queries, filter: &Filter, p: [f32; 3], directions: &[[f32; 3]], reach: f32) -> Measure {
    let mut m = Measure {
        rays: directions.len() as u16,
        hits: 0,
        started_inside: false,
        mean: 0.0,
        spread: 0.0,
        nearest: 0.0,
        early: 0.0,
        absorption: [0.0; 2],
        materials: [0; 33],
    };
    let mut distances = Vec::with_capacity(directions.len());
    let mut absorbed = [0.0f32; 2];
    for &d in directions {
        let Some(hit) = q.ray(p, d, reach, filter) else { continue };
        if hit.distance <= 0.0 {
            m.started_inside = true;
        }
        distances.push(hit.distance);
        let a = material::absorption(hit.material);
        absorbed[0] += a[0];
        absorbed[1] += a[1];
        let k = hit.material.map_or(32, |c| (c % 32) as usize);
        m.materials[k] = m.materials[k].saturating_add(1);
    }
    m.hits = distances.len() as u16;
    if distances.is_empty() {
        return m;
    }
    let n = distances.len() as f32;
    m.mean = distances.iter().sum::<f32>() / n;
    m.spread = (distances.iter().map(|x| (x - m.mean) * (x - m.mean)).sum::<f32>() / n).sqrt();
    distances.sort_by(f32::total_cmp);
    m.nearest = distances[0];
    let early = &distances[..EARLY.min(distances.len())];
    m.early = early.iter().sum::<f32>() / early.len() as f32;
    m.absorption = [absorbed[0] / n, absorbed[1] / n];
    m
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_world::{room, world};
    use crate::{directions, sound_filter, RAYS, REACH};

    #[test]
    fn a_point_in_a_stone_room_meets_every_wall() {
        // 640 × 640 × 320 units, of STONE.
        let mut w = world(vec![room([0.0; 3], [640.0, 640.0, 320.0], 0)]);
        let q = w.queries();
        let m = measure(&q, &sound_filter(), [320.0, 320.0, 160.0], &directions(RAYS), REACH);
        assert_eq!((m.rays, m.hits), (64, 64));
        assert!(!m.inside() && m.escape() == 0.0);
        // The nearest are the floor and ceiling, 160 away (no ray points straight at them).
        assert!(m.nearest >= 160.0 && m.nearest < 165.0, "{m:?}");
        assert!(m.early > 160.0 && m.early < 260.0, "{m:?}");
        assert!(m.mean > 160.0 && m.mean < 453.0, "{m:?}");
        assert!((0..2).all(|k| (m.absorption[k] - material::ABSORPTION[0][k]).abs() < 1e-6), "{m:?}");
        assert_eq!(m.materials[0], 64);
    }

    #[test]
    fn outside_a_room_some_rays_escape_and_inside_a_solid_is_not_air() {
        let mut w = world(vec![room([0.0; 3], [640.0, 640.0, 320.0], 1)]);
        let q = w.queries();
        let f = sound_filter();
        // Beside the room: it meets the room's outside; the rest escape.
        let out = measure(&q, &f, [-200.0, 320.0, 160.0], &directions(RAYS), REACH);
        assert!(out.escape() > 0.5 && out.hits > 0 && !out.inside(), "{out:?}");
        // In a convex solid: inside.
        let mut solid = crate::test_world::world(vec![fnv_collide::Shape::Box { half_extents: [100.0; 3] }]);
        let q2 = solid.queries();
        let m = measure(&q2, &f, [10.0, 0.0, 0.0], &directions(RAYS), REACH);
        assert!(m.inside() && m.nearest == 0.0, "{m:?}");
        // Nothing at all: every ray escapes; not inside.
        let far = measure(&q, &f, [20_000.0, 0.0, 0.0], &directions(RAYS), REACH);
        assert_eq!((far.hits, far.escape(), far.inside()), (0, 1.0, false));
    }

    #[test]
    fn clutter_is_passed() {
        use crate::test_world::world_on;
        use fnv_phys::layers;
        // A box of clutter round the point, a stone room round that.
        let mut w = world_on(vec![
            (room([200.0, 200.0, 100.0], [440.0, 440.0, 220.0], 1), layers::CLUTTER),
            (room([0.0; 3], [640.0, 640.0, 320.0], 0), layers::STATIC),
        ]);
        let q = w.queries();
        let m = measure(&q, &sound_filter(), [320.0, 320.0, 160.0], &directions(RAYS), REACH);
        assert!(m.nearest >= 160.0 && m.nearest < 165.0 && m.materials[0] == 64, "{m:?}");
    }
}
