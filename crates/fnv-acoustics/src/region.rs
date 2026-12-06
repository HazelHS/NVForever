//! Regions of an interior's air, each with its reverb [design:
//! docs/design/baked-room-reverb.md, "Interiors" steps 3 and 4]. Stage 2: from room markers
//! only. Each point of the air goes to the smallest room box that holds it (grown by half
//! a spacing, as a point next to a wall stands up to half a spacing inside the box's
//! face); a room is a region when it holds at least [`MIN_POINTS`]. Points in no room
//! keep the cell's authored environment at run time.
//!
//! A region's surface is its points' cube sides with no open step to another point of the
//! same region: its walls, and the openings into other rooms (sound leaving through them
//! is lost to the room, as through an open window).

use crate::estimate::{estimate_of, Estimate};
use crate::grid::{Air, Place};
use crate::params::Params;
use crate::rooms::RoomBox;
use serde::Serialize;
use std::collections::HashMap;

/// The fewest points a room needs to be a region [design: 8 points are a 128-unit cube,
/// about 6 m³].
pub const MIN_POINTS: usize = 8;

/// One room of the cell with its reverb.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Region {
    pub room: RoomBox,
    pub estimate: Estimate,
    pub params: Params,
}

/// How the air went into regions.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize)]
pub struct Split {
    /// Points in some room, in a room too small to be a region, and in none.
    pub in_rooms: usize,
    pub in_small_rooms: usize,
    pub outside_rooms: usize,
    /// Rooms with no point of the air.
    pub empty_rooms: usize,
}

/// The rooms holding enough of `air`, each with its estimate and parameters, in the order
/// of `rooms`.
pub fn regions(air: &Air, rooms: &[RoomBox]) -> (Vec<Region>, Split) {
    let grow = air.spacing / 2.0;
    let mut owner: HashMap<Place, usize> = HashMap::new();
    for &p in air.points.keys() {
        let at = air.at(p);
        let best = rooms.iter().enumerate().filter(|(_, r)| r.contains(at, grow)).min_by(|a, b| a.1.volume().total_cmp(&b.1.volume()).then(a.0.cmp(&b.0)));
        if let Some((i, _)) = best {
            owner.insert(p, i);
        }
    }
    let mut points: Vec<Vec<Place>> = vec![Vec::new(); rooms.len()];
    for (&p, &i) in &owner {
        points[i].push(p);
    }
    let mut inner_links = vec![0usize; rooms.len()];
    for [a, b] in &air.links {
        if let (Some(i), Some(j)) = (owner.get(a), owner.get(b)) {
            if i == j {
                inner_links[*i] += 1;
            }
        }
    }
    let mut split = Split { outside_rooms: air.points.len() - owner.len(), ..Split::default() };
    let mut out = Vec::new();
    for (i, room) in rooms.iter().enumerate() {
        let n = points[i].len();
        if n == 0 {
            split.empty_rooms += 1;
            continue;
        }
        if n < MIN_POINTS {
            split.in_small_rooms += n;
            continue;
        }
        split.in_rooms += n;
        let faces = 6 * n - 2 * inner_links[i];
        let Some(estimate) = estimate_of(points[i].iter().map(|p| &air.points[p]), n, faces, air.spacing) else { continue };
        let params = Params::from_estimate(&estimate);
        out.push(Region { room: *room, estimate, params });
    }
    (out, split)
}

/// The region `p` is in: the smallest whose box holds it (grown by `grow`).
pub fn region_at<R>(regions: &[R], room: impl Fn(&R) -> &RoomBox, p: [f32; 3], grow: f32) -> Option<&R> {
    regions.iter().filter(|r| room(r).contains(p, grow)).min_by(|a, b| room(a).volume().total_cmp(&room(b).volume()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::grid::{flood, FloodConfig};
    use crate::sound_filter;
    use crate::test_world::{room, world};
    use fnv_world::transform::IDENTITY;

    fn box_of(id: u32, lo: [f32; 3], hi: [f32; 3]) -> RoomBox {
        RoomBox { id, center: std::array::from_fn(|k| (lo[k] + hi[k]) / 2.0), rot: IDENTITY, half: std::array::from_fn(|k| (hi[k] - lo[k]) / 2.0) }
    }

    /// A stone hall split by two markers into halves open to each other, a cloth closet
    /// apart, and a marker over no air.
    #[test]
    fn each_room_marker_gets_its_own_reverb() {
        let hall = room([0.0; 3], [2048.0, 1024.0, 512.0], 0);
        let closet = room([3000.0, 0.0, 0.0], [3256.0, 256.0, 256.0], 1);
        let mut w = world(vec![hall, closet]);
        let q = w.queries();
        let seeds = [[1000.0, 500.0, 200.0], [3128.0, 128.0, 128.0]];
        let air = flood(&q, &sound_filter(), &seeds, ([-500.0; 3], [4000.0; 3]), &FloodConfig { rays: 32, ..FloodConfig::default() });
        let rooms = [
            box_of(10, [0.0; 3], [1024.0, 1024.0, 512.0]),
            box_of(11, [1024.0, 0.0, 0.0], [2048.0, 1024.0, 512.0]),
            box_of(12, [3000.0, 0.0, 0.0], [3256.0, 256.0, 256.0]),
            box_of(13, [5000.0, 0.0, 0.0], [5100.0, 100.0, 100.0]),
        ];
        let (regions, split) = regions(&air, &rooms);
        assert_eq!(regions.iter().map(|r| r.room.id).collect::<Vec<_>>(), vec![10, 11, 12]);
        assert_eq!((split.outside_rooms, split.empty_rooms, split.in_small_rooms), (0, 1, 0));
        assert_eq!(split.in_rooms, air.points.len());
        let (half_hall, closet) = (&regions[0], &regions[2]);
        // A half's surface counts the open side to the other half.
        let side = 7.0 * 15.0 * (64.0f32 / 70.0).powi(2);
        assert!(regions[0].estimate.surface_m2 > regions[1].estimate.surface_m2 - 1.0 && half_hall.estimate.surface_m2 > side);
        // The stone hall rings longer and louder than the cloth closet; the closet is dull.
        assert!(half_hall.params.decay_time > closet.params.decay_time);
        assert!(closet.params.room_hf < half_hall.params.room_hf);
        assert!(closet.params.reflections > half_hall.params.reflections, "walls closer: {:?} {:?}", closet.params, half_hall.params);
        // Where things are.
        let at = |p| region_at(&regions, |r| &r.room, p, 0.0).map(|r| r.room.id);
        assert_eq!(at([500.0, 500.0, 200.0]), Some(10));
        assert_eq!(at([1500.0, 500.0, 200.0]), Some(11));
        assert_eq!(at([3100.0, 100.0, 100.0]), Some(12));
        assert_eq!(at([2500.0, 500.0, 200.0]), None);
    }

    #[test]
    fn the_smaller_box_wins_where_two_overlap() {
        let mut w = world(vec![room([0.0; 3], [1024.0, 1024.0, 512.0], 0)]);
        let q = w.queries();
        let air = flood(&q, &sound_filter(), &[[500.0, 500.0, 200.0]], ([-500.0; 3], [2000.0; 3]), &FloodConfig { rays: 16, ..FloodConfig::default() });
        let rooms = [box_of(1, [0.0; 3], [1024.0, 1024.0, 512.0]), box_of(2, [0.0; 3], [256.0, 256.0, 512.0])];
        let (regions, split) = regions(&air, &rooms);
        assert_eq!(regions.len(), 2);
        // 4 × 4 columns of 7 points in the small box (64..256: grown by 32 it reaches 288).
        assert_eq!(regions[1].estimate.points, 4 * 4 * 7);
        assert_eq!(split.in_rooms, air.points.len());
    }
}
