// SPDX-License-Identifier: MIT OR Apache-2.0
//! Traversal: hurdles, vaults and mantles over what stands in the way.
//!
//! What is ahead is read from rays (the mod casts them; this module says
//! where and reads what they found), sorted by its height, its depth and the
//! ground beyond, and crossed by a clip authored for a 1 m obstacle: its root's
//! forward path warped so the obstacle's face comes where it is, its rise scaled
//! to the obstacle's top [design: owner 2026-12-10, vaults when sprinting or
//! jumping at chest-high obstacles with room beyond, mantles when jumping at a
//! ledge with room to stand on top].
//!
//! The clips' paths [observed: motion-bake report --frames on the GASPALS
//! traversal clips, 2026-12-10]: a hurdle rises from the ground and comes back
//! down to it past a thin obstacle; a vault rises onto its hands and then falls
//! on into a drop below the start; a mantle rises onto the top and walks on.
//! Every length here is in source metres (the clips' metres; the mod scales by
//! the rig), heights over the feet.

use crate::bank::Clip;
use crate::mm::place_at_time;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Over a thin obstacle to ground at the same height.
    Hurdle,
    /// Hands on the top, over a deeper one or into a drop.
    Vault,
    /// Up onto the top.
    Mantle,
}

impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Kind::Hurdle => "hurdle",
            Kind::Vault => "vault",
            Kind::Mantle => "mantle",
        }
    }
}

/// The lowest top worth crossing (lower is a step or a jump) [design].
pub const TOP_LEAST: f32 = 0.45;
/// The highest top hurdled or vaulted (chest high), and mantled (within reach
/// of a jump's hands) [design].
/// Hurdles raised from 1.35: garden fences were not hurdled every time; mantles
/// tried at 2.1, back to 1.8 as too high [observed: owner, 2026-12-10].
pub const OVER_MOST: f32 = 1.5;
pub const MANTLE_MOST: f32 = 1.8;
/// The heights the face rays run at, and the one over a head that must not meet
/// a wall just behind the face (above the highest mantle).
pub const FACE_AT: [f32; 6] = [0.25, 0.5, 0.75, 1.0, 1.25, 1.5];
pub const TALL_AT: f32 = 2.4;
/// Face and top rays run this far either side of the middle too (a body's
/// width), so a picket fence's gaps do not hide it.
pub const SIDE_AT: [f32; 3] = [0.0, -0.2, 0.2];
/// Down rays start this high, past the face by these: the top at the edge (a
/// thin fence's top is only a few centimetres deep), then how far it goes on.
pub const DOWN_FROM: f32 = 2.6;
pub const TOP_AT: [f32; 3] = [0.03, 0.08, 0.15];
pub const DEEP_AT: [f32; 2] = [0.5, 0.9];
/// Down rays reach this far below the feet (no ground within: a drop).
pub const DOWN_TO: f32 = 3.0;
/// The same surface within this; dropped away past this.
const SAME_TOP: f32 = 0.2;
/// Ground beyond within this of the start's counts as level (a hurdle).
const LEVEL: f32 = 0.2;
/// A wall this close behind the face is too tall.
const TALL_WITHIN: f32 = 0.4;
/// The room a body needs to stand (on top, at a landing).
pub const STAND_ROOM: f32 = 1.85;
/// The ray over the top runs this high above it.
pub const OVER_ROOM: f32 = 0.45;
/// How square on the face must be met: the cosine of the most angle (60°).
const SQUARE: f32 = 0.5;

/// What the face rays found: the nearest face and how square it is met, and
/// the head-high ray's hit (distances ahead, metres).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Sight {
    pub face: Option<f32>,
    /// The cosine between the way and the face's normal turned back.
    pub square: f32,
    pub tall: Option<f32>,
}

impl Sight {
    /// The face to cross, if any: met square on and not a wall.
    pub fn face(&self) -> Option<f32> {
        let d = self.face?;
        if self.square < SQUARE || self.tall.is_some_and(|t| t < d + TALL_WITHIN) {
            return None;
        }
        Some(d)
    }
}

/// What lies past a face, from the down rays: the heights found (none: no ground
/// within the ray) at the edge, at `DEEP_AT`, and where a hurdle would land.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Beyond {
    pub top: Option<f32>,
    pub deep: [Option<f32>; 2],
    pub land: Option<f32>,
}

/// The crossing an obstacle calls for and its top's height, or why none.
pub fn shape(b: &Beyond, mantles: bool) -> Result<(Kind, f32), &'static str> {
    let top = b.top.ok_or("no top found past the face")?;
    if top < TOP_LEAST {
        return Err("too low (a step)");
    }
    let same = |h: Option<f32>| h.is_some_and(|h| (h - top).abs() <= SAME_TOP);
    if same(b.deep[0]) && same(b.deep[1]) {
        // It goes on: a ledge.
        return match (mantles, top <= MANTLE_MOST) {
            (true, true) => Ok((Kind::Mantle, top)),
            (false, _) => Err("a ledge (mantled on a jump only)"),
            (true, false) => Err("a ledge too high to mantle"),
        };
    }
    if top > OVER_MOST {
        return Err("too high to go over");
    }
    match b.land {
        // Level ground beyond a thin obstacle: over it.
        Some(h) if h.abs() <= LEVEL && !same(b.deep[0]) => Ok((Kind::Hurdle, top)),
        // Higher ground beyond: neither.
        Some(h) if h > LEVEL => Err("higher ground beyond"),
        // A deeper top, or a drop past it: hands on top.
        _ => Ok((Kind::Vault, top)),
    }
}

/// A traversal clip's path, read from its root.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Timing {
    pub kind: Kind,
    /// The rise's top (metres; the clips are made for 1 m).
    pub peak: f32,
    /// Seconds: the rise starts; the latest a crossing starts from.
    pub rise_from: f32,
    pub latest: f32,
    /// The root's forward place (metres) at the obstacle's face.
    pub face: f32,
    /// Seconds: the crossing is over (passes through nothing after).
    pub done: f32,
    /// The root's forward place then, past the face.
    pub done_at: f32,
}

/// The rise's share of its top that starts and ends one.
const RISE_EDGE: f32 = 0.05;
/// A crossing starts at least this long before its rise.
const RUN_UP_LEAST: f32 = 0.15;
/// A mantle is over this far past the face (the capsule wholly on top).
const MANTLE_IN: f32 = 0.55;
/// A hurdle's or vault's face is this far ahead of its arc's middle (half an
/// obstacle).
const HALF_DEPTH: f32 = 0.15;
/// A mantle's face is this far behind where the root reaches the top.
const MANTLE_FACE: f32 = 0.35;

/// The root's height at `t` seconds, between frames (metres).
pub fn rise_at_time(clip: &Clip, t: f32) -> f32 {
    let f = (t * clip.rate).max(0.0);
    let i = f.floor() as usize;
    let u = f - i as f32;
    clip.rise_at(i) + (clip.rise_at(i + 1) - clip.rise_at(i)) * u
}

/// The root's forward place at `t` seconds (metres).
pub fn forward_at(clip: &Clip, t: f32) -> f32 {
    place_at_time(clip, t).y
}

/// Reads a traversal clip's path (none: it has no rise to cross by).
pub fn timing(clip: &Clip, kind: Kind) -> Option<Timing> {
    let n = clip.rise.len();
    if n < 2 || clip.root.len() < 2 {
        return None;
    }
    let peak = clip.rise.iter().copied().fold(f32::MIN, f32::max);
    if peak <= 0.1 {
        return None;
    }
    let at = |f: usize| f as f32 / clip.rate;
    let y = |f: usize| clip.root_at(f)[1];
    let from = clip.rise.iter().position(|&r| r > peak * RISE_EDGE)?;
    let top = clip.rise.iter().position(|&r| r >= peak * (1.0 - RISE_EDGE))?;
    let (face, done) = match kind {
        Kind::Mantle => {
            let face = y(top) - MANTLE_FACE;
            let done = (top..n).find(|&f| y(f) >= face + MANTLE_IN).unwrap_or(n - 1);
            (face, done)
        }
        Kind::Hurdle | Kind::Vault => {
            let down = (top..n).find(|&f| clip.rise[f] <= peak * RISE_EDGE)?;
            ((y(from) + y(down)) / 2.0 - HALF_DEPTH, down)
        }
    };
    let rise_from = at(from);
    Some(Timing {
        kind,
        peak,
        rise_from,
        latest: (rise_from - RUN_UP_LEAST).max(0.0),
        face,
        done: at(done),
        done_at: y(done),
    })
}

impl Timing {
    /// How far past the face the crossing ends (metres).
    pub fn beyond(&self) -> f32 {
        self.done_at - self.face
    }

    /// Where a crossing of a face `d` metres ahead starts: the second, and the
    /// warp of the run-up (the root's way to the face times it comes to `d`).
    /// It starts as late as it can, the run-up shrunk when the face is close,
    /// stretched when it is farther than the clip's whole run-up.
    pub fn start(&self, clip: &Clip, d: f32) -> (f32, f32) {
        let to_face = |t: f32| self.face - forward_at(clip, t);
        let late = to_face(self.latest);
        if d <= late {
            return (self.latest, d / late.max(1e-3));
        }
        // Earlier, to the frame whose run-up is d.
        let frames = (self.latest * clip.rate).floor() as usize;
        for f in (0..=frames).rev() {
            let t = f as f32 / clip.rate;
            let left = to_face(t);
            if left >= d {
                return (t, d / left.max(1e-3));
            }
        }
        (0.0, d / to_face(0.0).max(1e-3))
    }
}

/// One crossing under way.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Crossing {
    pub timing: Timing,
    pub time: f32,
    /// The run-up's warp; the top's height over the start's (metres), and where
    /// the root ends up (the top for a mantle, the landing's height else).
    pub warp: f32,
    pub top: f32,
    pub end: f32,
    /// How far it has risen so far (metres).
    pub risen: f32,
}

impl Crossing {
    pub fn new(timing: Timing, time: f32, warp: f32, top: f32, land: f32) -> Crossing {
        Crossing {
            timing,
            time,
            warp,
            top,
            end: if timing.kind == Kind::Mantle { top } else { land },
            risen: 0.0,
        }
    }

    /// The root's forward place, the run-up warped.
    fn warped(&self, y: f32) -> f32 {
        let face = self.timing.face;
        if y < face {
            face - (face - y) * self.warp
        } else {
            y
        }
    }

    /// The root's height over the start at `t`: the clip's rise scaled to the
    /// top, then to where it ends.
    fn height(&self, clip: &Clip, t: f32) -> f32 {
        let r = rise_at_time(clip, t) / self.timing.peak;
        r * self.top
    }

    /// Plays on `dt` seconds: the move (forward, up; metres) and whether the
    /// crossing is over. The last move brings the root to where it ends.
    pub fn step(&mut self, clip: &Clip, dt: f32) -> ([f32; 2], bool) {
        let before = self.warped(forward_at(clip, self.time));
        self.time = (self.time + dt).min(self.timing.done);
        let forward = self.warped(forward_at(clip, self.time)) - before;
        let done = self.time >= self.timing.done;
        let height = if done {
            self.end
        } else {
            self.height(clip, self.time)
        };
        let up = height - self.risen;
        self.risen = height;
        ([forward, up], done)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bank::{Gait, Stance};
    use crate::math::V3;

    /// A clip running at 5 m/s, 10 frames a second, its root rising as given.
    fn clip_with(rise: &[f32]) -> Clip {
        Clip {
            packed: Vec::new(),
            name: "Traversal".into(),
            stance: Stance::Stand,
            gait: Gait::Air,
            angle: 0.0,
            looping: false,
            rate: 10.0,
            frames: rise.len() as u32,
            velocity: V3::ZERO,
            cycles: Vec::new(),
            rot: Vec::new(),
            pelvis: Vec::new(),
            root: (0..rise.len()).map(|f| [0.0, f as f32 * 0.5, 0.0]).collect(),
            rise: rise.to_vec(),
            feet: Vec::new(),
        }
    }

    fn hurdle() -> Clip {
        // Up from 0.6 s, over at 0.8 s, down by 1.1 s.
        clip_with(&[0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.6, 1.0, 0.85, 0.25, 0.0, 0.0, 0.0])
    }

    fn mantle() -> Clip {
        clip_with(&[0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.4, 1.0, 1.0, 1.0, 1.0, 1.0])
    }

    #[test]
    fn a_hurdles_face_is_ahead_of_its_arcs_middle() {
        let t = timing(&hurdle(), Kind::Hurdle).unwrap();
        assert!((t.rise_from - 0.7).abs() < 1e-5, "{t:?}");
        // Up at 3.5 m, down at 5.5 m: the middle 4.5, the face 0.15 before it.
        assert!((t.face - 4.35).abs() < 1e-5, "{t:?}");
        assert!((t.done - 1.1).abs() < 1e-5 && (t.beyond() - 1.15).abs() < 1e-5, "{t:?}");
    }

    #[test]
    fn a_mantle_ends_with_the_capsule_on_top() {
        let t = timing(&mantle(), Kind::Mantle).unwrap();
        // On top at 0.7 s (3.5 m): the face 0.35 before; over 0.55 past it.
        assert!((t.face - 3.15).abs() < 1e-5, "{t:?}");
        assert!(t.done_at >= t.face + 0.55 && (t.done - 0.8).abs() < 1e-5, "{t:?}");
        assert_eq!(timing(&clip_with(&[0.0; 5]), Kind::Mantle), None);
    }

    #[test]
    fn a_crossing_starts_late_and_warps_its_run_up() {
        let c = hurdle();
        let t = timing(&c, Kind::Hurdle).unwrap();
        // The latest start, 0.55 s, is 1.6 m short of the face.
        assert!((t.latest - 0.55).abs() < 1e-5);
        let (from, warp) = t.start(&c, 0.8);
        assert!((from - 0.55).abs() < 1e-5 && (warp - 0.5).abs() < 1e-4, "{from} {warp}");
        // Farther: an earlier frame, nearly unwarped.
        let (from, warp) = t.start(&c, 3.0);
        assert!((from - 0.2).abs() < 1e-5 && (warp - 3.0 / 3.35).abs() < 1e-4, "{from} {warp}");
        // Farther than the whole run-up: stretched.
        let (from, warp) = t.start(&c, 6.0);
        assert!(from == 0.0 && warp > 1.0, "{from} {warp}");
    }

    #[test]
    fn a_crossing_meets_the_face_and_ends_where_it_lands() {
        let c = hurdle();
        let t = timing(&c, Kind::Hurdle).unwrap();
        let (from, warp) = t.start(&c, 0.8);
        let mut x = Crossing::new(t, from, warp, 1.2, 0.05);
        let (mut ahead, mut up, mut most) = (0.0, 0.0, 0.0_f32);
        let mut at_face = None;
        for _ in 0..100 {
            let ([f, u], done) = x.step(&c, 1.0 / 30.0);
            ahead += f;
            up += u;
            most = most.max(up);
            if at_face.is_none() && ahead >= 0.8 - 1e-4 {
                at_face = Some(x.time);
            }
            if done {
                break;
            }
        }
        // The face comes 0.8 m on, mid-arc; the top is 1.2 m; it ends at the
        // landing's height, 1.15 m past the face.
        assert!(at_face.is_some_and(|s| s > t.rise_from && s < t.done), "{at_face:?}");
        // (Sampled at 30 Hz, a frame either side of the top.)
        assert!((most - 1.2).abs() < 0.05, "{most}");
        assert!((up - 0.05).abs() < 1e-5, "{up}");
        assert!((ahead - (0.8 + 1.15)).abs() < 1e-3, "{ahead}");
    }

    #[test]
    fn shapes_sort_by_depth_and_what_lies_beyond() {
        let b = |top, deep: [Option<f32>; 2], land| Beyond { top: Some(top), deep, land };
        // A thin fence, level ground beyond.
        let shape = |b: &Beyond, m| super::shape(b, m).ok();
        assert_eq!(shape(&b(1.0, [Some(0.0), Some(0.0)], Some(0.05)), true), Some((Kind::Hurdle, 1.0)));
        // A table: hands on it.
        assert_eq!(shape(&b(0.9, [Some(0.9), Some(0.0)], Some(0.0)), true), Some((Kind::Vault, 0.9)));
        // A wall with a drop behind.
        assert_eq!(shape(&b(1.1, [Some(-2.0), None], None), true), Some((Kind::Vault, 1.1)));
        // A ledge: mantled only on a jump; too high or too low, nothing.
        let ledge = b(1.5, [Some(1.5), Some(1.45)], Some(1.5));
        assert_eq!(shape(&ledge, true), Some((Kind::Mantle, 1.5)));
        assert_eq!(shape(&ledge, false), None);
        assert_eq!(shape(&b(1.75, [Some(1.75), Some(1.75)], None), true), Some((Kind::Mantle, 1.75)));
        assert_eq!(shape(&b(2.0, [Some(2.0), Some(2.0)], None), true), None);
        assert_eq!(shape(&b(0.3, [Some(0.0), Some(0.0)], Some(0.0)), true), None);
        // Chest high is the most to go over; higher ground beyond, neither.
        assert_eq!(shape(&b(1.45, [Some(0.0), Some(0.0)], Some(0.0)), true), Some((Kind::Hurdle, 1.45)));
        assert_eq!(shape(&b(1.6, [Some(0.0), Some(0.0)], Some(0.0)), true), None);
        assert_eq!(super::shape(&b(1.6, [Some(0.0), Some(0.0)], Some(0.0)), true), Err("too high to go over"));
        assert_eq!(shape(&b(1.0, [Some(0.0), Some(0.0)], Some(0.6)), true), None);
    }

    #[test]
    fn a_wall_or_a_slanted_face_is_not_crossed() {
        let s = Sight { face: Some(1.0), square: 0.95, tall: None };
        assert_eq!(s.face(), Some(1.0));
        assert_eq!(Sight { tall: Some(1.2), ..s }.face(), None);
        assert_eq!(Sight { tall: Some(2.0), ..s }.face(), Some(1.0));
        assert_eq!(Sight { square: 0.6, ..s }.face(), Some(1.0));
        assert_eq!(Sight { square: 0.4, ..s }.face(), None);
    }
}
