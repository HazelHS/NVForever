// SPDX-License-Identifier: MIT OR Apache-2.0
//! Head look: the neck and head turn toward a point, as Unreal's Game Animation
//! Sample and the Advanced Locomotion System turn the head toward where the
//! camera looks [design: owner 2026-12-11, "as close as possible to Unreal's
//! GASP/GASPALS"; the references described only by what a player sees].
//!
//! The turn is laid on top of the pose (an additive): a yaw and a pitch in the
//! chest's frame, shared out up the chain from the neck to the head. Where the
//! point lies beyond what a neck turns (behind the body) the look eases back to
//! straight ahead instead of swinging across.

use crate::math::{Q, V3};
use crate::retarget::{world, Pose};

/// The bones a look turns and the frame it is measured in.
#[derive(Clone, Debug, PartialEq)]
pub struct LookSet {
    /// The bone whose frame the look is measured in (the chest).
    pub chest: usize,
    /// The neck bones and the head, lowest first, each the parent of the
    /// next, with the share of the turn each takes (summing to 1).
    pub chain: Vec<(usize, f32)>,
    /// The model's forward and up in the rest pose.
    pub forward: V3,
    pub up: V3,
}

impl LookSet {
    /// The chain from `names` that are found (by `find`), kept only while each
    /// is the parent of the next; their shares, `weights`, made to sum to 1.
    /// `None` without a chest or a bone of the chain.
    pub fn new(
        parents: &[i32],
        chest: Option<usize>,
        bones: &[(Option<usize>, f32)],
        forward: V3,
        up: V3,
    ) -> Option<LookSet> {
        let chest = chest?;
        let mut chain: Vec<(usize, f32)> = Vec::new();
        for &(bone, weight) in bones {
            let Some(b) = bone else { continue };
            let parent = usize::try_from(*parents.get(b)?).ok();
            if let Some(&(last, _)) = chain.last() {
                if parent != Some(last) {
                    // Not a straight chain: keep the bones from here up only.
                    chain.clear();
                }
            }
            chain.push((b, weight.max(0.0)));
        }
        let total: f32 = chain.iter().map(|c| c.1).sum();
        if chain.is_empty() || total <= 1e-6 {
            return None;
        }
        for c in &mut chain {
            c.1 /= total;
        }
        Some(LookSet {
            chest,
            chain,
            forward,
            up,
        })
    }

    /// The chest's forward, up and right in the model for pose `world`.
    fn axes(&self, world: &[Pose], rest_world: &[(Q, V3)]) -> Option<(V3, V3, V3)> {
        let turn = world.get(self.chest)?.0 * rest_world.get(self.chest)?.0.conj();
        let f = turn.rotate(self.forward);
        let u = turn.rotate(self.up);
        Some((f, u, f.cross(u)))
    }
}

/// Where `target` (model space) lies from the head, in the chest's frame:
/// the yaw (radians, counter-clockwise seen from above: to the left) and the
/// pitch (up) that would face it.
pub fn look_angles(
    parents: &[i32],
    order: &[usize],
    local: &[Pose],
    rest_world: &[(Q, V3)],
    set: &LookSet,
    target: V3,
) -> Option<(f32, f32)> {
    let w = world(parents, order, local);
    let (f, u, r) = set.axes(&w, rest_world)?;
    let head = w.get(set.chain.last()?.0)?.1;
    let d = target - head;
    let (x, y, z) = (d.dot(r), d.dot(f), d.dot(u));
    if x.hypot(y) < 1e-3 && z.abs() < 1e-3 {
        return None;
    }
    Some(((-x).atan2(y), z.atan2(x.hypot(y))))
}

/// Turns the chain of `set` by `yaw` and `pitch` (radians, in the chest's
/// frame), each bone its share on top of those below it. False when the set
/// does not fit the pose.
pub fn look(
    parents: &[i32],
    order: &[usize],
    local: &mut [Pose],
    rest_world: &[(Q, V3)],
    set: &LookSet,
    yaw: f32,
    pitch: f32,
) -> bool {
    let w = world(parents, order, local);
    let n = w.len();
    if set.chain.iter().any(|&(b, _)| b >= n) {
        return false;
    }
    let Some((_, u, r)) = set.axes(&w, rest_world) else {
        return false;
    };
    let mut done = 0.0;
    let mut last: Option<(usize, Q)> = None;
    for &(b, share) in &set.chain {
        done += share;
        let turn = Q::from_axis_angle(u, yaw * done) * Q::from_axis_angle(r, pitch * done);
        let new = (turn * w[b].0).normalized();
        let parent = usize::try_from(parents[b]).ok().filter(|&p| p < n);
        let pr = match (last, parent) {
            (Some((l, q)), Some(p)) if l == p => q,
            (_, Some(p)) => w[p].0,
            (_, None) => Q::IDENTITY,
        };
        local[b].0 = (pr.conj() * new).normalized();
        last = Some((b, new));
    }
    true
}

/// How far a look turns and how quickly it follows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LookLimits {
    /// The most yaw either way, radians.
    pub yaw: f32,
    /// The most pitch up and down, radians.
    pub up: f32,
    pub down: f32,
    /// Past this yaw (behind the body) the look lets go and eases back ahead.
    pub behind: f32,
    /// Seconds to cover most of a change (a critically damped ease).
    pub ease: f32,
}

impl Default for LookLimits {
    fn default() -> Self {
        LookLimits {
            yaw: 70f32.to_radians(),
            up: 35f32.to_radians(),
            down: 40f32.to_radians(),
            behind: 115f32.to_radians(),
            ease: 0.15,
        }
    }
}

/// A look as it eases: the yaw and pitch shown and how much of them.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Look {
    pub yaw: f32,
    pub pitch: f32,
    pub weight: f32,
}

impl Look {
    /// Steps toward `want` (the angles to the point, or none) by `dt`: the
    /// angles held within the limits, the weight going to 0 with no point or
    /// one behind the body. Gives the angles to turn by (each times the weight).
    pub fn step(&mut self, want: Option<(f32, f32)>, limits: &LookLimits, dt: f32) -> (f32, f32) {
        let k = if limits.ease > 1e-4 {
            1.0 - (-dt.max(0.0) * 3.0 / limits.ease).exp()
        } else {
            1.0
        };
        let (weight, yaw, pitch) = match want {
            Some((y, p)) if y.abs() <= limits.behind => {
                (1.0, y.clamp(-limits.yaw, limits.yaw), p.clamp(-limits.down, limits.up))
            }
            _ => (0.0, self.yaw, self.pitch),
        };
        self.yaw += (yaw - self.yaw) * k;
        self.pitch += (pitch - self.pitch) * k;
        self.weight += (weight - self.weight) * k;
        (self.yaw * self.weight, self.pitch * self.weight)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::math::v3;
    use crate::retarget::topological;

    /// Pelvis, chest, neck, head going up the model's +Z, facing +Y.
    fn body() -> (Vec<i32>, Vec<usize>, Vec<Pose>) {
        let parents = vec![-1, 0, 1, 2];
        let local = vec![
            (Q::IDENTITY, v3(0.0, 0.0, 100.0)),
            (Q::IDENTITY, v3(0.0, 0.0, 30.0)),
            (Q::IDENTITY, v3(0.0, 0.0, 20.0)),
            (Q::IDENTITY, v3(0.0, 0.0, 8.0)),
        ];
        let order = topological(&parents);
        (parents, order, local)
    }

    fn set(parents: &[i32]) -> LookSet {
        LookSet::new(
            parents,
            Some(1),
            &[(Some(2), 1.0), (Some(3), 3.0)],
            v3(0.0, 1.0, 0.0),
            v3(0.0, 0.0, 1.0),
        )
        .unwrap()
    }

    #[test]
    fn the_shares_sum_to_one_and_a_broken_chain_keeps_its_top() {
        let (parents, _, _) = body();
        let s = set(&parents);
        assert_eq!(s.chain, vec![(2, 0.25), (3, 0.75)]);
        // The head's parent is the neck, not the pelvis: a chain from the
        // pelvis to the head breaks and keeps the head.
        let broken = LookSet::new(&parents, Some(1), &[(Some(0), 1.0), (Some(3), 1.0)], v3(0.0, 1.0, 0.0), v3(0.0, 0.0, 1.0)).unwrap();
        assert_eq!(broken.chain, vec![(3, 1.0)]);
        assert!(LookSet::new(&parents, None, &[(Some(3), 1.0)], v3(0.0, 1.0, 0.0), v3(0.0, 0.0, 1.0)).is_none());
    }

    #[test]
    fn the_angles_point_at_the_target_from_the_head() {
        let (parents, order, local) = body();
        let s = set(&parents);
        let rest = world(&parents, &order, &local);
        let head = rest[3].1;
        // Ahead and to the right, level: a turn clockwise (negative yaw).
        let (yaw, pitch) = look_angles(&parents, &order, &local, &rest, &s, head + v3(100.0, 100.0, 0.0)).unwrap();
        assert!((yaw + std::f32::consts::FRAC_PI_4).abs() < 1e-4, "{yaw}");
        assert!(pitch.abs() < 1e-4, "{pitch}");
        // Straight ahead and up.
        let (yaw, pitch) = look_angles(&parents, &order, &local, &rest, &s, head + v3(0.0, 100.0, 100.0)).unwrap();
        assert!(yaw.abs() < 1e-4 && (pitch - std::f32::consts::FRAC_PI_4).abs() < 1e-4, "{yaw} {pitch}");
    }

    #[test]
    fn the_head_ends_facing_the_turn_and_the_neck_takes_its_share() {
        let (parents, order, mut local) = body();
        let s = set(&parents);
        let rest = world(&parents, &order, &local);
        let target = rest[3].1 + v3(-50.0, 100.0, 30.0);
        let (yaw, pitch) = look_angles(&parents, &order, &local, &rest, &s, target).unwrap();
        assert!(look(&parents, &order, &mut local, &rest, &s, yaw, pitch));
        let w = world(&parents, &order, &local);
        let facing = w[3].0.rotate(v3(0.0, 1.0, 0.0));
        let to = (target - w[3].1).normalized().unwrap();
        assert!(facing.dot(to) > 0.999, "the head faces the point: {facing:?} {to:?}");
        // The neck turned a quarter of the yaw.
        let neck = w[2].0.rotate(v3(0.0, 1.0, 0.0));
        let neck_yaw = (-neck.x).atan2(neck.y);
        assert!((neck_yaw - yaw * 0.25).abs() < 0.02, "{neck_yaw} {yaw}");
        // The chest did not move.
        assert_eq!(w[1], rest[1]);
    }

    #[test]
    fn the_look_holds_within_its_limits_and_lets_go_behind() {
        let limits = LookLimits::default();
        let mut l = Look::default();
        for _ in 0..120 {
            l.step(Some((2.5, 1.2)), &limits, 1.0 / 60.0);
        }
        // 2.5 rad is behind: it eased back with no weight.
        assert!(l.weight < 0.01, "{l:?}");
        let mut l = Look::default();
        let mut shown = (0.0, 0.0);
        for _ in 0..120 {
            shown = l.step(Some((1.5, -1.0)), &limits, 1.0 / 60.0);
        }
        assert!((shown.0 - limits.yaw).abs() < 0.01 && (shown.1 + limits.down).abs() < 0.01, "{shown:?}");
        // No point: it eases back ahead.
        for _ in 0..120 {
            shown = l.step(None, &limits, 1.0 / 60.0);
        }
        assert!(shown.0.abs() < 0.01 && shown.1.abs() < 0.01, "{shown:?}");
    }

    #[test]
    fn the_ease_takes_the_same_time_at_any_frame_rate() {
        let limits = LookLimits::default();
        let run = |fps: f32| {
            let mut l = Look::default();
            let mut t = 0.0;
            let mut shown = (0.0, 0.0);
            while t < 0.1 {
                shown = l.step(Some((0.5, 0.0)), &limits, 1.0 / fps);
                t += 1.0 / fps;
            }
            shown.0
        };
        assert!((run(30.0) - run(144.0)).abs() < 0.05, "{} {}", run(30.0), run(144.0));
    }
}

/// The head's facing in the model, as a yaw from the model's forward about
/// its up (the same sense on every pose: for comparing two turns).
pub fn head_yaw(parents: &[i32], order: &[usize], local: &[Pose], rest_world: &[(Q, V3)], set: &LookSet) -> Option<f32> {
    let w = world(parents, order, local);
    let head = set.chain.last()?.0;
    let facing = (w.get(head)?.0 * rest_world.get(head)?.0.conj()).rotate(set.forward);
    let side = set.forward.cross(set.up);
    Some(facing.dot(side).atan2(facing.dot(set.forward)))
}

/// The head's facing above the model's horizontal (radians, up positive).
pub fn head_pitch(parents: &[i32], order: &[usize], local: &[Pose], rest_world: &[(Q, V3)], set: &LookSet) -> Option<f32> {
    let w = world(parents, order, local);
    let head = set.chain.last()?.0;
    let facing = (w.get(head)?.0 * rest_world.get(head)?.0.conj()).rotate(set.forward);
    Some(facing.dot(set.up).clamp(-1.0, 1.0).asin())
}

/// The look offsets' grid (GASP's aim offset poses, `M_Neutral_AO_*`): yaws
/// in degrees, positive to the right, and pitches, positive up
/// [documented: the clips' names, `X+135_Y+90`; the signs checked in game].
pub const OFFSET_YAWS: [f32; 7] = [-135.0, -90.0, -45.0, 0.0, 45.0, 90.0, 135.0];
pub const OFFSET_PITCHES: [f32; 3] = [-90.0, 0.0, 90.0];

/// Authored look offsets for one skeleton: the bones they turn (the spine's
/// first, `spine` of them, then the neck and head) and, standing and
/// crouched, each grid cell's turn of each bone in its own frame against the
/// straight-ahead pose (cell `pitch × 7 + yaw`).
#[derive(Clone, Debug, PartialEq)]
pub struct Offsets {
    pub bones: Vec<usize>,
    pub spine: usize,
    pub grid: [Vec<Vec<Q>>; 2],
}

/// Where a value lies on a grid's axis: the cell below it and the share of
/// the way to the next (clamped to the axis).
fn on_axis(axis: &[f32], v: f32) -> (usize, f32) {
    let last = axis.len() - 1;
    let v = v.clamp(axis[0], axis[last]);
    let i = axis.iter().rposition(|&a| a <= v).unwrap_or(0).min(last - 1);
    (i, (v - axis[i]) / (axis[i + 1] - axis[i]))
}

/// Each offset bone's turn for a look `yaw` (radians, positive to the left,
/// as [`LookState::step`] gives it) and `pitch` (positive up): the four
/// grid cells around it mixed.
pub fn offset_turns(grid: &[Vec<Q>], yaw: f32, pitch: f32) -> Vec<Q> {
    let (x, wx) = on_axis(&OFFSET_YAWS, -yaw.to_degrees());
    let (y, wy) = on_axis(&OFFSET_PITCHES, pitch.to_degrees());
    let cell = |yi: usize, xi: usize| &grid[yi * OFFSET_YAWS.len() + xi];
    let row = |yi: usize| -> Vec<Q> {
        cell(yi, x).iter().zip(cell(yi, x + 1)).map(|(a, b)| a.nlerp(*b, wx)).collect()
    };
    row(y).iter().zip(row(y + 1).iter()).map(|(a, b)| a.nlerp(*b, wy)).collect()
}

/// Lays the look offsets on a pose: each bone turned in its own frame by its
/// share of the look; with `spine` false (a weapon drawn: the hands hold the
/// grip) the spine's bones are left as they are. Whether the grid fits.
pub fn apply_offsets(local: &mut [Pose], offsets: &Offsets, crouched: bool, yaw: f32, pitch: f32, spine: bool) -> bool {
    let grid = &offsets.grid[usize::from(crouched)];
    if grid.len() != OFFSET_YAWS.len() * OFFSET_PITCHES.len() || grid.iter().any(|c| c.len() != offsets.bones.len()) {
        return false;
    }
    for (k, (&b, turn)) in offsets.bones.iter().zip(offset_turns(grid, yaw, pitch)).enumerate() {
        if k < offsets.spine && !spine {
            continue;
        }
        if let Some(p) = local.get_mut(b) {
            p.0 = (p.0 * turn).normalized();
        }
    }
    true
}

#[cfg(test)]
mod offset_tests {
    use super::*;

    fn grid() -> Vec<Vec<Q>> {
        // One bone turned about z by the cell's yaw (to the right is
        // negative about z), about x by its pitch.
        let mut g = Vec::new();
        for p in OFFSET_PITCHES {
            for y in OFFSET_YAWS {
                let q = Q::from_axis_angle(V3 { x: 0.0, y: 0.0, z: 1.0 }, -y.to_radians())
                    * Q::from_axis_angle(V3 { x: 1.0, y: 0.0, z: 0.0 }, p.to_radians());
                g.push(vec![q]);
            }
        }
        g
    }

    #[test]
    fn a_look_mixes_the_cells_around_it() {
        let g = grid();
        // Straight ahead: no turn.
        assert!(offset_turns(&g, 0.0, 0.0)[0].angle() < 1e-4);
        // 45 degrees to the left (yaw positive), level: the X-45 cell.
        let t = offset_turns(&g, 45f32.to_radians(), 0.0)[0];
        assert!((t.angle() - 45f32.to_radians()).abs() < 1e-3);
        assert!(t.rotate(V3 { x: 0.0, y: 1.0, z: 0.0 }).x < 0.0, "a turn to the left");
        // Half way between cells: about half way round.
        let t = offset_turns(&g, -22.5f32.to_radians(), 0.0)[0];
        assert!((t.angle() - 22.5f32.to_radians()).abs() < 0.02);
        // Past the grid: clamped to its edge.
        let t = offset_turns(&g, 0.0, 2.0)[0];
        assert!((t.angle() - std::f32::consts::FRAC_PI_2).abs() < 1e-3);
    }

    #[test]
    fn the_spine_is_left_while_a_weapon_is_drawn() {
        let g = grid();
        let offsets = Offsets { bones: vec![0, 1], spine: 1, grid: [g.iter().map(|c| vec![c[0], c[0]]).collect(), Vec::new()] };
        let mut pose = vec![(Q::IDENTITY, V3 { x: 0.0, y: 0.0, z: 0.0 }); 2];
        assert!(apply_offsets(&mut pose, &offsets, false, 0.5, 0.0, false));
        assert!(pose[0].0.angle() < 1e-5 && pose[1].0.angle() > 0.4);
        // A grid that does not fit (the crouched one is empty) is refused.
        assert!(!apply_offsets(&mut pose, &offsets, true, 0.5, 0.0, true));
    }
}
