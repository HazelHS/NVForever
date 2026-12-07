//! Sound round corners through the openings between an interior's regions
//! (docs/design/baked-room-reverb.md stage 6, with sound occlusion #6028;
//! docs/spec-notes/audio.md §14.14). NVForever's own design [design]: the original plays
//! no occlusion or reverb on PC as shipped, so nothing here is a parity claim.
//!
//! - **The route** ([`route`]): from the listener's region to the sound's, through at most
//!   [`MAX_OPENINGS`] openings, the shortest by the straight legs eye → each opening's
//!   middle → the sound. Within a region every opening is taken to be reachable from every
//!   other (a region is a room, parted from the next where the air narrows).
//! - **Its muffle** ([`route_muffle`]): each opening takes [`PER_OPENING`] off a sound going
//!   through it, more for one smaller than a doorway ([`DOORWAY_M2`]), up to
//!   [`SMALL_OPENING`] more for a slit; the way round, past the straight line, takes
//!   [`PER_EXTRA_METRE`] for each metre it adds. It is the muffle the sound plays with
//!   when it is less than the straight line's (the rays of `nvf_play::occlusion`), and the
//!   sound is heard from the route's first opening.

use crate::region::Opening;
use crate::UNITS_PER_METRE;

/// The most openings a route goes through [design: past four rooms away a sound is heard
/// through the walls or not at all].
pub const MAX_OPENINGS: usize = 4;
/// The muffle each opening adds [design: a doorway round a corner is about a third of the
/// way to a wall, by ear to be tuned].
pub const PER_OPENING: f32 = 0.3;
/// An opening at least this big is a doorway, m² [design: about 1 m × 2 m].
pub const DOORWAY_M2: f32 = 2.0;
/// What an opening of nothing would add over a doorway's [design].
pub const SMALL_OPENING: f32 = 0.3;
/// The muffle each metre of the way round adds over the straight line [design: 10 m more
/// is 0.1].
pub const PER_EXTRA_METRE: f32 = 0.01;

/// A way from the listener to a sound through openings.
#[derive(Debug, Clone, PartialEq)]
pub struct Route {
    /// The openings, by their place in the cell's list, from the listener's side.
    pub openings: Vec<usize>,
    /// Its length, game units.
    pub length: f32,
}

fn dist(a: [f32; 3], b: [f32; 3]) -> f32 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

/// The region on the other side of opening `o` from `r`, when `o` is one of `r`'s.
fn across(o: &Opening, r: u32) -> Option<u32> {
    if o.a == r {
        Some(o.b)
    } else if o.b == r {
        Some(o.a)
    } else {
        None
    }
}

/// The shortest way from `from` in region `from_region` to `to` in `to_region` through at
/// most [`MAX_OPENINGS`] of `openings`; `None` in the same region or with no way.
pub fn route(openings: &[Opening], from_region: u32, from: [f32; 3], to_region: u32, to: [f32; 3]) -> Option<Route> {
    if from_region == to_region || !from.iter().chain(to.iter()).all(|c| c.is_finite()) {
        return None;
    }
    // best[o]: (length to o's middle, the region past it, the openings so far), layer by
    // layer: a way through k openings is made from one through k - 1.
    let mut layer: Vec<Option<(f32, u32, Vec<usize>)>> = openings.iter().map(|o| across(o, from_region).map(|past| (dist(from, o.center), past, Vec::new()))).collect();
    for (i, l) in layer.iter_mut().enumerate() {
        if let Some(l) = l {
            l.2.push(i);
        }
    }
    let mut found: Option<Route> = None;
    for k in 1..=MAX_OPENINGS {
        for (o, l) in openings.iter().zip(&layer) {
            if let Some((len, past, via)) = l {
                if *past == to_region {
                    let length = len + dist(o.center, to);
                    if found.as_ref().is_none_or(|f| length < f.length) {
                        found = Some(Route { openings: via.clone(), length });
                    }
                }
            }
        }
        if k == MAX_OPENINGS {
            break;
        }
        let mut next: Vec<Option<(f32, u32, Vec<usize>)>> = vec![None; openings.len()];
        for (i, l) in layer.iter().enumerate() {
            let Some((len, here, via)) = l else { continue };
            if *here == to_region {
                continue;
            }
            for (j, o) in openings.iter().enumerate() {
                if j == i || via.contains(&j) {
                    continue;
                }
                let Some(past) = across(o, *here) else { continue };
                let length = len + dist(openings[i].center, o.center);
                if next[j].as_ref().is_none_or(|n| length < n.0) {
                    let mut v = via.clone();
                    v.push(j);
                    next[j] = Some((length, past, v));
                }
            }
        }
        if next.iter().all(Option::is_none) {
            break;
        }
        layer = next;
    }
    found
}

/// The muffle a sound going `r`'s way plays with, 0 to 1 (module notes); `straight` is the
/// straight line's length, game units.
pub fn route_muffle(r: &Route, openings: &[Opening], straight: f32) -> f32 {
    let through: f32 = r.openings.iter().map(|&i| PER_OPENING + SMALL_OPENING * (1.0 - (openings[i].area_m2 / DOORWAY_M2).clamp(0.0, 1.0))).sum();
    let extra = ((r.length - straight) / UNITS_PER_METRE).max(0.0);
    (through + PER_EXTRA_METRE * extra).clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn opening(a: u32, b: u32, center: [f32; 3], area_m2: f32) -> Opening {
        Opening { a, b, center, area_m2 }
    }

    /// Four rooms in a row along x, 0..400, 400..800, 800..1200, 1200..1600, a doorway
    /// between each at y = 0; and a narrow hatch from room 0 straight into room 3.
    fn row() -> Vec<Opening> {
        vec![opening(0, 1, [400.0, 0.0, 100.0], 2.4), opening(1, 2, [800.0, 0.0, 100.0], 2.4), opening(2, 3, [1200.0, 0.0, 100.0], 2.4)]
    }

    #[test]
    fn the_way_goes_through_each_doorway_in_turn() {
        let o = row();
        let r = route(&o, 0, [200.0, 300.0, 100.0], 2, [1000.0, 300.0, 100.0]).unwrap();
        assert_eq!(r.openings, vec![0, 1]);
        let legs = dist([200.0, 300.0, 100.0], o[0].center) + 400.0 + dist(o[1].center, [1000.0, 300.0, 100.0]);
        assert!((r.length - legs).abs() < 1e-3);
        // Either way round.
        assert_eq!(route(&o, 2, [1000.0, 0.0, 100.0], 0, [200.0, 0.0, 100.0]).unwrap().openings, vec![1, 0]);
        // The same room, a room with no way in, and broken places: none.
        assert_eq!(route(&o, 1, [500.0, 0.0, 0.0], 1, [700.0, 0.0, 0.0]), None);
        assert_eq!(route(&o, 0, [0.0; 3], 9, [0.0; 3]), None);
        assert_eq!(route(&o, 0, [f32::NAN, 0.0, 0.0], 1, [0.0; 3]), None);
    }

    #[test]
    fn the_shorter_way_wins_and_far_rooms_are_out_of_reach() {
        let mut o = row();
        o.push(opening(0, 3, [800.0, 600.0, 100.0], 0.5));
        let r = route(&o, 0, [200.0, 500.0, 100.0], 3, [1400.0, 500.0, 100.0]).unwrap();
        assert_eq!(r.openings, vec![3]);
        // A line of six rooms: the fifth is four doorways away, the sixth past reach.
        let line: Vec<Opening> = (0..5).map(|i| opening(i, i + 1, [400.0 * (i + 1) as f32, 0.0, 0.0], 2.0)).collect();
        assert_eq!(route(&line, 0, [200.0, 0.0, 0.0], 4, [1800.0, 0.0, 0.0]).map(|r| r.openings.len()), Some(4));
        assert_eq!(route(&line, 0, [200.0, 0.0, 0.0], 5, [2200.0, 0.0, 0.0]), None);
    }

    #[test]
    fn each_doorway_and_each_metre_round_muffles_more() {
        let o = row();
        let one = route(&o, 0, [300.0, 0.0, 100.0], 1, [500.0, 0.0, 100.0]).unwrap();
        // Straight through one doorway: just its share.
        assert!((route_muffle(&one, &o, 200.0) - PER_OPENING).abs() < 1e-4);
        let two = route(&o, 0, [300.0, 0.0, 100.0], 2, [900.0, 0.0, 100.0]).unwrap();
        assert!((route_muffle(&two, &o, 600.0) - 2.0 * PER_OPENING).abs() < 1e-4);
        // Round a corner: 7 m more than the straight line.
        let round = route_muffle(&one, &o, 200.0 - 7.0 * UNITS_PER_METRE);
        assert!((round - PER_OPENING - 0.07).abs() < 1e-4, "{round}");
        // A slit muffles more than a doorway, and never past 1.
        let slit = [opening(0, 1, [400.0, 0.0, 100.0], 0.0)];
        assert!((route_muffle(&one, &slit, 200.0) - (PER_OPENING + SMALL_OPENING)).abs() < 1e-4);
        let far = Route { openings: vec![0, 0, 0, 0], length: 1.0e6 };
        assert_eq!(route_muffle(&far, &slit, 0.0), 1.0);
    }
}
