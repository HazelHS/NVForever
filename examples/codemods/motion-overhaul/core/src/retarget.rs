// SPDX-License-Identifier: MIT OR Apache-2.0
//! The run-time half of the retarget: a bank's skeleton-neutral motion onto one
//! target skeleton, from that skeleton's names, parents and rest pose (what the
//! engine sends in `skeleton-info`).
//!
//! For a mapped bone with rest world rotation `R0`, the posed world rotation is
//! `A · D(t) · A⁻¹ · S · R0`:
//! - `D(t)` is the bank's world delta from the source rest pose (canonical frame);
//! - `A` turns the canonical frame into the target's model frame (found from the
//!   target's rest pose: up is +Z, forward is where the toes point);
//! - `S` is the rest-shape correction, the smallest turn that lays the target
//!   bone's rest direction onto the source bone's (an A-pose arm onto a T-pose
//!   arm, say); a bone without an aim inherits its nearest mapped ancestor's.
//!
//! Unmapped bones keep their rest pose relative to their parent. The bank's
//! pelvis offset, scaled by the leg-length ratio, moves the hips carrier: the
//! nearest bone every mapped bone hangs from (not a root), else the pelvis. On a
//! Biped the spine is the pelvis's sibling, not its child, so moving the pelvis
//! alone would leave the torso behind and stretch the skin between them.

use crate::bank::Bank;
use crate::math::{v3, Q, V3};

/// A bone's rotation and position.
pub type Pose = (Q, V3);

/// What the character simulation adds to a clip pose (`crate::sim`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Adjust {
    /// Turn of the whole body about the vertical through the hips carrier,
    /// radians, counter-clockwise seen from above (the visible yaw's lag).
    pub yaw: f32,
    /// Lean, a turn in the canonical frame, spread up the spine: the pelvis
    /// takes a quarter of it, the bones above more, the chest and all above it
    /// the whole; the legs none.
    pub lean: Q,
}

impl Default for Adjust {
    fn default() -> Self {
        Adjust {
            yaw: 0.0,
            lean: Q::IDENTITY,
        }
    }
}

/// The lean's share by mapped spine bones below (0, 1, 2 or more), and the pelvis's.
const LEAN_UP_THE_SPINE: [f32; 3] = [0.45, 0.75, 1.0];
const LEAN_PELVIS: f32 = 0.25;

#[derive(Clone, Debug, PartialEq)]
pub struct Skeleton {
    pub names: Vec<String>,
    /// Parent index, or -1 for a root.
    pub parents: Vec<i32>,
    /// Rest pose, local to the parent.
    pub rest: Vec<(Q, V3)>,
}

#[derive(Clone, Debug)]
pub struct Rig {
    order: Vec<usize>,
    parents: Vec<i32>,
    rest: Vec<(Q, V3)>,
    rest_world: Vec<(Q, V3)>,
    /// Per bone: the track that drives it.
    mapped: Vec<Option<usize>>,
    /// Per track: the rest-shape correction.
    shape: Vec<Q>,
    /// Per track: the share of the lean it takes.
    lean_share: Vec<f32>,
    /// The bone that carries the pelvis offset (see the module notes).
    hips: Option<usize>,
    /// Thigh, calf and foot of each leg (left, right).
    legs: [Option<[usize; 3]>; 2],
    /// Canonical frame to model frame.
    pub frame: Q,
    /// Target units per source metre.
    pub scale: f32,
    /// Tracks the skeleton has a bone for.
    pub tracks_found: usize,
}

/// The deepest bone that is `bones` or an ancestor of each of them.
fn common_ancestor(parents: &[i32], bones: impl IntoIterator<Item = usize>) -> Option<usize> {
    let n = parents.len();
    let chain = |b: usize| {
        let mut out = vec![b];
        while let Some(p) = usize::try_from(parents[*out.last()?])
            .ok()
            .filter(|&p| p < n)
        {
            if out.contains(&p) {
                break;
            }
            out.push(p);
        }
        Some(out)
    };
    let mut common: Option<Vec<usize>> = None;
    for b in bones {
        let path = chain(b)?;
        common = Some(match common {
            None => path,
            Some(c) => c.into_iter().filter(|x| path.contains(x)).collect(),
        });
    }
    common?.first().copied()
}

/// Parents before children; bones in a parent loop or with a bad parent last.
pub fn topological(parents: &[i32]) -> Vec<usize> {
    let n = parents.len();
    let mut children = vec![Vec::new(); n];
    let mut roots = Vec::new();
    for (i, &p) in parents.iter().enumerate() {
        match usize::try_from(p) {
            Ok(p) if p < n && p != i => children[p].push(i),
            _ => roots.push(i),
        }
    }
    let mut order = Vec::with_capacity(n);
    let mut seen = vec![false; n];
    let mut stack: Vec<usize> = roots.into_iter().rev().collect();
    while let Some(b) = stack.pop() {
        if std::mem::replace(&mut seen[b], true) {
            continue;
        }
        order.push(b);
        stack.extend(children[b].iter().rev());
    }
    order.extend((0..n).filter(|&b| !seen[b]));
    order
}

/// World (model) poses from local ones, parents first in `order`.
pub fn world(parents: &[i32], order: &[usize], local: &[(Q, V3)]) -> Vec<(Q, V3)> {
    let mut out = vec![(Q::IDENTITY, V3::ZERO); local.len()];
    for &b in order {
        let (r, p) = local[b];
        out[b] = match usize::try_from(parents[b])
            .ok()
            .filter(|&p| p < local.len())
        {
            Some(parent) => {
                let (pr, pp) = out[parent];
                (pr * r, pp + pr.rotate(p))
            }
            None => (r, p),
        };
    }
    out
}

impl Rig {
    pub fn new(skeleton: &Skeleton, bank: &Bank) -> Result<Rig, String> {
        let n = skeleton.names.len();
        if skeleton.parents.len() != n || skeleton.rest.len() != n {
            return Err("skeleton lists differ in length".into());
        }
        let find = |name: &str| skeleton.names.iter().position(|b| b == name);
        let order = topological(&skeleton.parents);
        let rest_world = world(&skeleton.parents, &order, &skeleton.rest);
        let at = |name: &str| find(name).map(|b| rest_world[b].1);

        // Forward: where the toes point from the ankles; up is +Z.
        let mut forward = V3::ZERO;
        let mut leg = None;
        for chain in &bank.target_legs {
            if let (Some(foot), Some(toe)) = (at(&chain[2]), at(&chain[3])) {
                forward = forward
                    + V3 {
                        z: 0.0,
                        ..toe - foot
                    };
            }
            if let (Some(thigh), Some(calf), Some(foot)) =
                (at(&chain[0]), at(&chain[1]), at(&chain[2]))
            {
                leg.get_or_insert((calf - thigh).length() + (foot - calf).length());
            }
        }
        let forward = forward.normalized().unwrap_or(v3(0.0, 1.0, 0.0));
        let up = v3(0.0, 0.0, 1.0);
        let frame = Q::from_basis(forward.cross(up), forward, up);
        let leg = leg.ok_or("the skeleton has none of the bank's leg bones")?;
        if bank.source_leg.is_nan() || bank.source_leg <= 0.0 {
            return Err("the bank has no source leg length".into());
        }

        let track_bones: Vec<Option<usize>> = bank.tracks.iter().map(|t| find(&t.target)).collect();
        let mut mapped = vec![None; n];
        for (k, b) in track_bones.iter().enumerate() {
            if let Some(b) = *b {
                mapped[b] = Some(k);
            }
        }
        let mut shape = vec![Q::IDENTITY; bank.tracks.len()];
        let mut shape_of_bone: Vec<Option<Q>> = vec![None; n];
        for &b in &order {
            let inherited = usize::try_from(skeleton.parents[b])
                .ok()
                .and_then(|p| shape_of_bone.get(p).copied().flatten());
            let Some(k) = mapped[b] else {
                shape_of_bone[b] = inherited;
                continue;
            };
            let track = &bank.tracks[k];
            let own = match (track.source_dir, find(&track.target_aim)) {
                (Some(source), Some(aim)) => (rest_world[aim].1 - rest_world[b].1)
                    .normalized()
                    .map(|target| Q::between(target, frame.rotate(source))),
                _ => None,
            };
            let s = own.or(inherited).unwrap_or(Q::IDENTITY);
            shape[k] = s;
            shape_of_bone[b] = Some(s);
        }
        let legs = bank
            .target_legs
            .clone()
            .map(|chain| Some([find(&chain[0])?, find(&chain[1])?, find(&chain[2])?]));
        let pelvis_bone = track_bones
            .get(bank.pelvis_track as usize)
            .copied()
            .flatten();
        // The lean: none in the legs, a quarter in the pelvis, more up the spine.
        let mut in_leg = vec![false; n];
        let mut spine_below = vec![0usize; n];
        for &b in &order {
            let parent = usize::try_from(skeleton.parents[b]).ok().filter(|&p| p < n);
            let thigh = legs.iter().flatten().any(|chain| chain[0] == b);
            in_leg[b] = thigh || parent.is_some_and(|p| in_leg[p]);
            spine_below[b] = parent.map_or(0, |p| {
                spine_below[p] + usize::from(mapped[p].is_some() && Some(p) != pelvis_bone)
            });
        }
        let lean_share = track_bones
            .iter()
            .map(|b| match *b {
                None => 0.0,
                Some(b) if in_leg[b] => 0.0,
                Some(b) if Some(b) == pelvis_bone => LEAN_PELVIS,
                Some(b) => LEAN_UP_THE_SPINE[spine_below[b].min(2)],
            })
            .collect();
        Ok(Rig {
            legs,
            order,
            parents: skeleton.parents.clone(),
            rest: skeleton.rest.clone(),
            rest_world,
            hips: common_ancestor(&skeleton.parents, track_bones.iter().flatten().copied())
                .filter(|&b| skeleton.parents[b] >= 0)
                .or(pelvis_bone),
            lean_share,
            tracks_found: track_bones.iter().flatten().count(),
            mapped,
            shape,
            frame,
            scale: leg / bank.source_leg,
        })
    }

    pub fn bones(&self) -> usize {
        self.rest.len()
    }

    /// The bones a pose should write: the bones of the tracks `take` accepts and
    /// the bones between them and the root, never a root itself (the engine
    /// places the skeleton's root in the world; its rest pose is only the file's).
    pub fn written(&self, take: impl Fn(usize) -> bool) -> Vec<u32> {
        let n = self.rest.len();
        let mut keep = vec![false; n];
        for b in 0..n {
            if !self.mapped[b].is_some_and(&take) {
                continue;
            }
            let mut at = Some(b);
            while let Some(i) = at {
                let parent = usize::try_from(self.parents[i]).ok().filter(|&p| p < n);
                if parent.is_none() || keep[i] {
                    break;
                }
                keep[i] = true;
                at = parent;
            }
        }
        (0..n as u32).filter(|&b| keep[b as usize]).collect()
    }

    /// Local poses for every bone, from per-track canonical deltas and the
    /// pelvis offset (source metres). Also returns the world poses.
    pub fn pose(&self, deltas: &[Q], pelvis: V3) -> (Vec<Pose>, Vec<Pose>) {
        self.pose_adjusted(deltas, pelvis, &Adjust::default())
    }

    /// [`Rig::pose`] with the simulation's yaw and lean.
    pub fn pose_adjusted(
        &self,
        deltas: &[Q],
        pelvis: V3,
        adjust: &Adjust,
    ) -> (Vec<Pose>, Vec<Pose>) {
        let n = self.rest.len();
        let turn = Q::from_axis_angle(v3(0.0, 0.0, 1.0), adjust.yaw);
        let lean_on = adjust.lean.angle() > 1e-5;
        let mut local = self.rest.clone();
        let mut out = vec![(Q::IDENTITY, V3::ZERO); n];
        let to_model = self.frame;
        let from_model = self.frame.conj();
        for &b in &self.order {
            let parent = usize::try_from(self.parents[b]).ok().filter(|&p| p < n);
            let (pr, pp) = parent.map_or((Q::IDENTITY, V3::ZERO), |p| out[p]);
            let (lr, lp) = self.rest[b];
            let rot = match self.mapped[b].and_then(|k| deltas.get(k).map(|d| (k, *d))) {
                Some((k, d)) => {
                    let share = self.lean_share.get(k).copied().unwrap_or(0.0);
                    let d = if lean_on && share > 0.0 {
                        Q::IDENTITY.nlerp(adjust.lean, share) * d
                    } else {
                        d
                    };
                    let g =
                        turn * (to_model * d * from_model) * self.shape[k] * self.rest_world[b].0;
                    local[b].0 = (pr.conj() * g).normalized();
                    g
                }
                None if Some(b) == self.hips => {
                    let g = turn * pr * lr;
                    local[b].0 = (pr.conj() * g).normalized();
                    g
                }
                None => pr * lr,
            };
            let pos = if Some(b) == self.hips {
                let p = self.rest_world[b].1 + turn.rotate(to_model.rotate(pelvis * self.scale));
                local[b].1 = pr.conj().rotate(p - pp);
                p
            } else {
                pp + pr.rotate(lp)
            };
            out[b] = (rot, pos);
        }
        (local, out)
    }

    /// The ankles' places in a world pose (left, right).
    pub fn ankles(&self, world: &[Pose]) -> [Option<V3>; 2] {
        self.legs
            .map(|leg| leg.and_then(|[_, _, foot]| world.get(foot).map(|p| p.1)))
    }

    /// Like [`Rig::pose`], with each ankle moved up or down by `ground` (model
    /// units: the ground under that foot against the ground under the body). The
    /// pelvis comes down by the lower one when it is below zero, so the leg can
    /// reach; each leg then bends to put its ankle there (two-bone IK), the foot
    /// keeping its turn in the world.
    pub fn pose_grounded(
        &self,
        deltas: &[Q],
        pelvis: V3,
        ground: [f32; 2],
        adjust: &Adjust,
    ) -> (Vec<Pose>, Vec<Pose>) {
        let drop = ground[0].min(ground[1]).min(0.0);
        let pelvis = pelvis + v3(0.0, 0.0, drop / self.scale.max(1e-6));
        let (mut local, world_pose) = self.pose_adjusted(deltas, pelvis, adjust);
        let n = self.rest.len();
        let right = Q::from_axis_angle(v3(0.0, 0.0, 1.0), adjust.yaw)
            .rotate(self.frame.rotate(v3(1.0, 0.0, 0.0)));
        let mut changed = false;
        for (leg, lift) in self.legs.iter().zip(ground) {
            let Some([a, b, c]) = *leg else { continue };
            let lift = lift - drop;
            if lift.abs() < 0.01 {
                continue;
            }
            let target = world_pose[c].1 + v3(0.0, 0.0, lift);
            let (ga, gb) = two_bone(
                [world_pose[a].1, world_pose[b].1, world_pose[c].1],
                target,
                (world_pose[a].0, world_pose[b].0),
                right,
            );
            let parent = usize::try_from(self.parents[a]).ok().filter(|&p| p < n);
            let pr = parent.map_or(Q::IDENTITY, |p| world_pose[p].0);
            local[a].0 = (pr.conj() * ga).normalized();
            local[b].0 = (ga.conj() * gb).normalized();
            local[c].0 = (gb.conj() * world_pose[c].0).normalized();
            changed = true;
        }
        if !changed {
            return (local, world_pose);
        }
        let world_pose = world(&self.parents, &self.order, &local);
        (local, world_pose)
    }

    /// Rest world poses (for reports and tests).
    /// Model poses of `local` (each bone's rotation and place in the model).
    pub fn world_pose(&self, local: &[Pose]) -> Vec<Pose> {
        world(&self.parents, &self.order, local)
    }

    /// Turns each of `bones` in `local` back toward its world rotation in
    /// `before` (a world pose of the same skeleton), by `keep` (0 to 1): a
    /// share of a turn of its parents undone (the arms not swung out by a
    /// look that turns the chest). The bones must not lie under one another.
    pub fn keep_world(&self, local: &mut [Pose], before: &[Pose], bones: &[usize], keep: f32) {
        let keep = keep.clamp(0.0, 1.0);
        if keep <= 0.0 {
            return;
        }
        let after = self.world_pose(local);
        for &b in bones {
            let Some(parent) = self.parents.get(b).and_then(|&p| usize::try_from(p).ok()) else {
                continue;
            };
            let (Some(now), Some(was), Some(up)) = (after.get(b), before.get(b), after.get(parent)) else {
                continue;
            };
            let want = now.0.nlerp(was.0, keep);
            local[b].0 = (up.0.conj() * want).normalized();
        }
    }

    /// Bends each leg of `local` so its ankle reaches its target (model
    /// space; `None` leaves the leg), the foot keeping its turn in the world
    /// (two-bone IK about the model's right, as [`Rig::pose_grounded`]).
    /// Whether any leg moved.
    pub fn place_ankles(&self, local: &mut [Pose], targets: [Option<V3>; 2], right: V3) -> bool {
        let world_pose = self.world_pose(local);
        let n = self.rest.len();
        let mut changed = false;
        for (leg, target) in self.legs.iter().zip(targets) {
            let (Some([a, b, c]), Some(target)) = (*leg, target) else { continue };
            if (world_pose[c].1 - target).length() < 0.01 {
                continue;
            }
            let (ga, gb) = two_bone(
                [world_pose[a].1, world_pose[b].1, world_pose[c].1],
                target,
                (world_pose[a].0, world_pose[b].0),
                right,
            );
            let parent = usize::try_from(self.parents[a]).ok().filter(|&p| p < n);
            let pr = parent.map_or(Q::IDENTITY, |p| world_pose[p].0);
            local[a].0 = (pr.conj() * ga).normalized();
            local[b].0 = (ga.conj() * gb).normalized();
            local[c].0 = (gb.conj() * world_pose[c].0).normalized();
            changed = true;
        }
        changed
    }

    /// The model's right for a pose turned by `yaw` (the simulation's lag,
    /// [`Adjust::yaw`]): the knees' bend hint.
    pub fn right(&self, yaw: f32) -> V3 {
        Q::from_axis_angle(v3(0.0, 0.0, 1.0), yaw).rotate(self.frame.rotate(v3(1.0, 0.0, 0.0)))
    }

    /// Turns each of `bones` in `local` with `anchor` instead of its parent:
    /// its world rotation in `before` (a world pose of the same skeleton)
    /// turned by the anchor's turn from `before` to `local`. The clavicles of
    /// a biped skeleton hang from the neck; a look turns the neck, and the
    /// shoulders must go round with the chest, not rock with the neck. The
    /// bones must not lie under one another.
    pub fn turn_with(&self, local: &mut [Pose], before: &[Pose], bones: &[usize], anchor: usize) {
        let after = self.world_pose(local);
        let (Some(now), Some(was)) = (after.get(anchor), before.get(anchor)) else {
            return;
        };
        let turn = (now.0 * was.0.conj()).normalized();
        for &b in bones {
            let Some(parent) = self.parent(b) else { continue };
            let (Some(was), Some(up)) = (before.get(b), after.get(parent)) else {
                continue;
            };
            local[b].0 = (up.0.conj() * (turn * was.0)).normalized();
        }
    }

    /// The parent of bone `b`, if it has one.
    pub fn parent(&self, b: usize) -> Option<usize> {
        self.parents.get(b).and_then(|&p| usize::try_from(p).ok())
    }

    pub fn rest_world(&self) -> &[(Q, V3)] {
        &self.rest_world
    }

    /// `b` and every bone under it.
    pub fn subtree(&self, b: usize) -> Vec<usize> {
        let n = self.parents.len();
        let mut inside = vec![false; n];
        let mut out = Vec::new();
        // Parents come before children in `order`.
        for &i in &self.order {
            let parent = usize::try_from(self.parents[i]).ok().filter(|&p| p < n);
            if i == b || parent.is_some_and(|p| inside[p]) {
                inside[i] = true;
                out.push(i);
            }
        }
        out
    }

    /// Lays the engine's weapon pose onto this one ([`aim`]), in this rig's
    /// skeleton.
    pub fn aim(
        &self,
        local: &mut [Pose],
        game: &[Pose],
        set: &AimSet,
        spine: f32,
        ahead: V3,
        follow: Q,
    ) -> Option<Aimed> {
        aim(&self.parents, &self.order, local, game, set, spine, ahead, follow)
    }

    /// Where `target` (model space) lies from the head of `local`, in the
    /// chest's frame ([`crate::look::look_angles`]).
    pub fn look_angles(&self, local: &[Pose], set: &crate::look::LookSet, target: V3) -> Option<(f32, f32)> {
        crate::look::look_angles(&self.parents, &self.order, local, &self.rest_world, set, target)
    }

    /// Turns the neck and head of `local` ([`crate::look::look`]).
    pub fn look(&self, local: &mut [Pose], set: &crate::look::LookSet, yaw: f32, pitch: f32) -> bool {
        crate::look::look(&self.parents, &self.order, local, &self.rest_world, set, yaw, pitch)
    }

    /// [`crate::look::head_pitch`] on this rig.
    pub fn head_pitch(&self, local: &[Pose], set: &crate::look::LookSet) -> Option<f32> {
        crate::look::head_pitch(&self.parents, &self.order, local, &self.rest_world, set)
    }

    /// [`crate::look::head_yaw`] on this rig.
    pub fn head_yaw(&self, local: &[Pose], set: &crate::look::LookSet) -> Option<f32> {
        crate::look::head_yaw(&self.parents, &self.order, local, &self.rest_world, set)
    }

}

/// The bones the weapon aim works on: the spine bones that share the aim's
/// bend (lowest first), the chest the hands hang from, and each arm's upper
/// arm, forearm and hand.
#[derive(Clone, Debug, PartialEq)]
pub struct AimSet {
    pub spine: Vec<usize>,
    pub chest: usize,
    pub arms: Vec<[usize; 3]>,
}

/// Lays the engine's weapon pose (`game`, locals by bone) onto this pose
/// (`local`), keeping this pose's spine and shoulders:
/// - `spine` of the turn between the two chests (in the model) is spread over
///   the spine bones, so the body bends a share of the way into the aim;
/// - each hand is put where the game holds it, turned as the game turns it
///   (the weapon's aim), carried along with this pose's chest, turned about it
///   by `follow` (model space: the body's own turn, so the weapon stays in
///   front of a body that trails or leads the game's facing), and moved by
///   `ahead` (model space: out from a body leaning into a run);
/// - each upper arm and forearm reach that hand by two-bone IK, the elbow
///   bent towards where the game has it.
///
/// - a hand the arm cannot reach even with its shoulder swung moves the whole
///   grip (every hand, so the weapon with them, its aim kept) toward that
///   shoulder until it can, so both hands stay on the weapon: the game's grip
///   was made for its own arms, and the foregrip hand fell up to 12% of the
///   arm short on ours [observed 2026-12-12: smoke logs, reach 1.01 to 1.12].
///
/// Both model spaces take this pose's roots, so the engine's root motion does
/// not turn the aim. `None` when the poses do not fit the bones.
#[allow(clippy::too_many_arguments)]
pub fn aim(
    parents: &[i32],
    order: &[usize],
    local: &mut [Pose],
    game: &[Pose],
    set: &AimSet,
    spine: f32,
    ahead: V3,
    follow: Q,
) -> Option<Aimed> {
    let n = parents.len();
    let fits = |b: usize| b < n;
    if local.len() != n
        || game.len() != n
        || !fits(set.chest)
        || !set.spine.iter().all(|&b| fits(b))
        || !set.arms.iter().flatten().all(|&b| fits(b))
    {
        return None;
    }
    let parent = |b: usize| usize::try_from(parents[b]).ok().filter(|&p| p < n);
    let mut theirs = game.to_vec();
    for b in 0..n {
        if parent(b).is_none() {
            theirs[b] = local[b];
        }
    }
    let theirs = world(parents, order, &theirs);
    // The spine bends a share of the way into the game's chest.
    let mut ours = world(parents, order, local);
    if !set.spine.is_empty() && spine > 0.0 {
        let turn = (theirs[set.chest].0 * ours[set.chest].0.conj()).normalized();
        let each = Q::IDENTITY.nlerp(turn, spine.clamp(0.0, 1.0) / set.spine.len() as f32);
        for &b in &set.spine {
            let up = parent(b).map_or(Q::IDENTITY, |p| ours[p].0);
            local[b].0 = (up.conj() * each * ours[b].0).normalized();
            ours = world(parents, order, local);
        }
    }
    // The hands where the game holds them, moved with our chest.
    // The game's hands about its chest, turned by `follow` and set about ours.
    let (from, to) = (theirs[set.chest].1, ours[set.chest].1 + ahead);
    let place = |p: V3| to + follow.rotate(p - from);
    let mut reach = Vec::with_capacity(set.arms.len());
    let length = |o: &[Pose], [upper, fore, hand]: [usize; 3]| {
        ((o[fore].1 - o[upper].1).length() + (o[hand].1 - o[fore].1).length()).max(1e-6)
    };
    for &arm_bones in &set.arms {
        let [upper, _, hand] = arm_bones;
        let target = place(theirs[hand].1);
        let arm = length(&ours, arm_bones);
        reach.push((target - ours[upper].1).length() / arm);
        // A hand near or past the arm's reach: the shoulder (the upper arm's
        // parent, a clavicle) swings toward it, at most SHOULDER_MOST.
        if let Some(shoulder) = parent(upper) {
            let pivot = ours[shoulder].1;
            let short = (target - ours[upper].1).length() - SHOULDER_FROM * arm;
            let (from, to) = (ours[upper].1 - pivot, target - pivot);
            if let (true, Some(f), Some(t)) = (short > 0.0, from.normalized(), to.normalized()) {
                let full = Q::between(f, t);
                let most = (short / from.length().max(1e-6)).min(SHOULDER_MOST);
                let share = (most / full.angle().max(1e-6)).min(1.0);
                let swing = Q::IDENTITY.nlerp(full, share);
                let up = parent(shoulder).map_or(Q::IDENTITY, |p| ours[p].0);
                local[shoulder].0 = (up.conj() * swing * ours[shoulder].0).normalized();
                ours = world(parents, order, local);
            }
        }
    }
    // The grip moves as one toward a shoulder whose hand it is out of reach
    // of; a few rounds, as a move toward one shoulder may take the grip from
    // the other.
    let mut shift = V3::default();
    for _ in 0..GRIP_ROUNDS {
        let mut worst: Option<(f32, V3)> = None;
        for &arm_bones in &set.arms {
            let [upper, _, hand] = arm_bones;
            let to = place(theirs[hand].1) + shift - ours[upper].1;
            let over = to.length() - GRIP_REACH * length(&ours, arm_bones);
            if let (true, Some(way)) = (over > 1e-4, to.normalized()) {
                if worst.is_none_or(|(w, _)| over > w) {
                    worst = Some((over, way));
                }
            }
        }
        let Some((over, way)) = worst else { break };
        shift = shift - way * over;
    }
    for &[upper, fore, hand] in &set.arms {
        let target = place(theirs[hand].1) + shift;
        let elbow = place(theirs[fore].1) + shift;
        let (a, b, c) = (ours[upper].1, ours[fore].1, ours[hand].1);
        let bend = (b - a).cross(c - b).normalized().unwrap_or(v3(0.0, 0.0, 1.0));
        let (mut gu, mut gf) = two_bone([a, b, c], target, (ours[upper].0, ours[fore].0), bend);
        // Swing the arm about the shoulder-to-hand line so the elbow points
        // where the game's does.
        if let Some(axis) = (target - a).normalized() {
            let flat = |v: V3| v - axis * v.dot(axis);
            let now = gu.rotate(ours[upper].0.conj().rotate(b - a));
            if let (Some(from), Some(to)) =
                (flat(now).normalized(), flat(elbow - a).normalized())
            {
                // About the shoulder-to-hand line itself, so a half turn
                // (the elbow on the far side) keeps the hand where it is.
                let swing = Q::from_axis_angle(axis, axis.dot(from.cross(to)).atan2(from.dot(to)));
                gu = (swing * gu).normalized();
                gf = (swing * gf).normalized();
            }
        }
        for (bone, rot) in [(upper, gu), (fore, gf), (hand, follow * theirs[hand].0)] {
            let up = parent(bone).map_or(Q::IDENTITY, |p| ours[p].0);
            local[bone].0 = (up.conj() * rot).normalized();
            ours = world(parents, order, local);
        }
    }
    Some(Aimed { reach, moved: shift.length() })
}

/// What [`aim`] did: each hand's reach for the game's grip (the
/// shoulder-to-target distance over the arm's length, before the shoulder
/// swings; above [`GRIP_REACH`] the grip was moved), and how far it moved
/// the grip so the hands could hold it (model units).
#[derive(Clone, Debug, PartialEq)]
pub struct Aimed {
    pub reach: Vec<f32>,
    pub moved: f32,
}

/// The share of an arm's length a hand may be from its shoulder before the
/// grip moves (just short of straight, so the elbow keeps a bend), and the
/// rounds of moving [design; values by eye].
pub const GRIP_REACH: f32 = 0.98;
const GRIP_ROUNDS: usize = 3;

/// A hand farther than this share of the arm's reach swings the shoulder
/// toward it, by at most `SHOULDER_MOST` radians [design: owner 2026-12-10,
/// the shoulders follow while the arms make up the rest].
const SHOULDER_FROM: f32 = 0.92;
const SHOULDER_MOST: f32 = 0.35;

/// Two-bone IK: new world rotations for the upper and lower bone of a chain
/// `[root, joint, end]` so that the end reaches `target` (clamped to the chain's
/// reach). `bend` is the axis to bend about when the chain is straight.
pub fn two_bone(chain: [V3; 3], target: V3, rots: (Q, Q), bend: V3) -> (Q, Q) {
    let [a, b, c] = chain;
    let (ga, gb) = rots;
    let acos = |x: f32| x.clamp(-1.0, 1.0).acos();
    let lab = (b - a).length();
    let lcb = (b - c).length();
    if lab < 1e-4 || lcb < 1e-4 {
        return rots;
    }
    let eps = 0.01;
    let lat = (target - a).length().clamp(eps, lab + lcb - eps);
    let (Some(ac), Some(ab), Some(ba), Some(bc)) = (
        (c - a).normalized(),
        (b - a).normalized(),
        (a - b).normalized(),
        (c - b).normalized(),
    ) else {
        return rots;
    };
    let ac_ab_0 = acos(ac.dot(ab));
    let ba_bc_0 = acos(ba.dot(bc));
    let ac_ab_1 = acos((lcb * lcb - lab * lab - lat * lat) / (-2.0 * lab * lat));
    let ba_bc_1 = acos((lat * lat - lab * lab - lcb * lcb) / (-2.0 * lab * lcb));
    // A straight chain bends about the hint, made square to the chain (a
    // turn about a slanted axis does not open the joint by the angle asked).
    let square = || {
        (bend - ac * bend.dot(ac))
            .normalized()
            .or_else(|| ac.cross(v3(0.0, 0.0, 1.0)).normalized())
            .or_else(|| ac.cross(v3(1.0, 0.0, 0.0)).normalized())
            .unwrap_or(bend)
    };
    let axis0 = ac.cross(ab).normalized().unwrap_or_else(square);
    let r0 = Q::from_axis_angle(axis0, ac_ab_1 - ac_ab_0);
    let r1 = Q::from_axis_angle(axis0, ba_bc_1 - ba_bc_0);
    let r2 = match ((target - a).normalized(), ac.cross(target - a).normalized()) {
        (Some(at), Some(axis1)) => Q::from_axis_angle(axis1, acos(ac.dot(at))),
        _ => Q::IDENTITY,
    };
    (
        (r2 * r0 * ga).normalized(),
        (r2 * r0 * r1 * gb).normalized(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bank::{Bank, Region, Track};

    /// A two-bone leg standing along -Z, toe pointing +Y.
    fn leg_skeleton() -> Skeleton {
        Skeleton {
            names: ["Root", "Thigh", "Calf", "Foot", "Toe"]
                .map(String::from)
                .to_vec(),
            parents: vec![-1, 0, 1, 2, 3],
            rest: vec![
                (Q::IDENTITY, v3(0.0, 0.0, 90.0)),
                (Q::IDENTITY, V3::ZERO),
                (Q::IDENTITY, v3(0.0, 0.0, -40.0)),
                (Q::IDENTITY, v3(0.0, 0.0, -40.0)),
                (Q::IDENTITY, v3(0.0, 10.0, -10.0)),
            ],
        }
    }

    fn leg_bank(source_dir: V3) -> Bank {
        Bank {
            tracks: vec![
                Track {
                    target: "Root".into(),
                    source: "pelvis".into(),
                    target_aim: String::new(),
                    source_dir: None,
                    region: Region::Body,
                },
                Track {
                    target: "Thigh".into(),
                    source: "thigh".into(),
                    target_aim: "Calf".into(),
                    source_dir: Some(source_dir),
                    region: Region::Body,
                },
            ],
            pelvis_track: 0,
            source_leg: 0.8,
            target_legs: [
                ["Thigh", "Calf", "Foot", "Toe"].map(String::from),
                ["", "", "", ""].map(String::from),
            ],
            clips: Vec::new(),
            matching: Vec::new(),
        }
    }

    fn close(a: V3, b: V3) -> bool {
        (a - b).length() < 1e-3
    }

    #[test]
    fn the_rest_pose_with_no_motion_is_the_target_rest_pose() {
        let rig = Rig::new(&leg_skeleton(), &leg_bank(v3(0.0, 0.0, -1.0))).unwrap();
        assert_eq!(rig.scale, 80.0 / 0.8);
        let (local, world) = rig.pose(&[Q::IDENTITY; 2], V3::ZERO);
        for (b, (r, p)) in local.iter().enumerate() {
            assert!(r.dot(leg_skeleton().rest[b].0).abs() > 0.9999);
            assert!(close(*p, leg_skeleton().rest[b].1));
        }
        assert!(close(world[3].1, v3(0.0, 0.0, 10.0)));
    }

    /// Where the chain's end lands after `two_bone` (bones as `[a, b, c]` points).
    fn solved_end(chain: [V3; 3], target: V3, bend: V3) -> V3 {
        let [a, b, c] = chain;
        let (ga, gb) = two_bone(chain, target, (Q::IDENTITY, Q::IDENTITY), bend);
        let knee = a + ga.rotate(b - a);
        knee + gb.rotate(c - b)
    }

    #[test]
    fn two_bone_ik_reaches_a_target_within_reach() {
        let chain = [v3(0.0, 0.0, 80.0), v3(0.0, 2.0, 40.0), v3(0.0, 0.0, 0.0)];
        for target in [v3(0.0, 0.0, 10.0), v3(5.0, 10.0, 5.0), v3(0.0, -8.0, 5.0)] {
            let end = solved_end(chain, target, v3(1.0, 0.0, 0.0));
            assert!(close(end, target), "{end:?} vs {target:?}");
        }
    }

    #[test]
    fn two_bone_ik_bends_a_straight_leg_about_the_hint() {
        let chain = [v3(0.0, 0.0, 80.0), v3(0.0, 0.0, 40.0), v3(0.0, 0.0, 0.0)];
        let target = v3(0.0, 0.0, 20.0);
        let (ga, _) = two_bone(chain, target, (Q::IDENTITY, Q::IDENTITY), v3(1.0, 0.0, 0.0));
        let knee = chain[0] + ga.rotate(chain[1] - chain[0]);
        assert!(knee.x.abs() < 1e-3 && knee.y.abs() > 1.0, "{knee:?}");
        assert!(close(solved_end(chain, target, v3(1.0, 0.0, 0.0)), target));
    }

    #[test]
    fn grounded_feet_follow_the_ground_and_the_pelvis_drops_for_a_low_one() {
        let mut skeleton = leg_skeleton();
        skeleton.rest[2].1 = v3(0.0, 1.0, -40.0); // a slightly bent knee
        let mut bank = leg_bank(v3(0.0, 0.0, -1.0));
        bank.tracks[0].target = "Root".into();
        bank.target_legs[1] = bank.target_legs[0].clone();
        let rig = Rig::new(&skeleton, &bank).unwrap();
        let (_, flat) = rig.pose(&[Q::IDENTITY; 2], V3::ZERO);
        let (_, up) =
            rig.pose_grounded(&[Q::IDENTITY; 2], V3::ZERO, [6.0, 6.0], &Adjust::default());
        assert!((up[3].1.z - flat[3].1.z - 6.0).abs() < 0.01);
        let (_, down) = rig.pose_grounded(
            &[Q::IDENTITY; 2],
            V3::ZERO,
            [-5.0, -5.0],
            &Adjust::default(),
        );
        assert!(
            (down[0].1.z - flat[0].1.z + 5.0).abs() < 0.01,
            "pelvis drops"
        );
        assert!(
            (down[3].1.z - flat[3].1.z + 5.0).abs() < 0.01,
            "ankle follows"
        );
    }

    #[test]
    fn a_kept_bone_does_not_swing_with_its_parent() {
        // The thigh (the "arm") hangs under the root (the "chest"); a turn of
        // the root swings it, keeping its world rotation undoes that.
        let rig = Rig::new(&leg_skeleton(), &leg_bank(v3(0.0, 0.0, -1.0))).unwrap();
        let (mut local, before) = rig.pose(&[Q::IDENTITY; 2], V3::ZERO);
        let turn = Q::from_axis_angle(v3(0.0, 1.0, 0.0), 0.6);
        local[0].0 = turn * local[0].0;
        let foot = |l: &[Pose]| rig.world_pose(l)[3].1;
        let swung = foot(&local);
        let mut kept = local.clone();
        rig.keep_world(&mut kept, &before, &[1], 1.0);
        // The hip turns with the root (it is the root's), the leg hangs as before.
        assert!(close(rig.world_pose(&kept)[1].1, rig.world_pose(&local)[1].1));
        assert!(close(foot(&kept) - rig.world_pose(&kept)[1].1, before[3].1 - before[1].1));
        assert!(!close(swung, foot(&kept)));
        // Half kept: half way round.
        let mut half = local.clone();
        rig.keep_world(&mut half, &before, &[1], 0.5);
        let angle = |l: &[Pose]| rig.world_pose(l)[1].0.dot(before[1].0).abs();
        assert!(angle(&half) > angle(&local) && angle(&half) < angle(&kept));
    }

    #[test]
    fn a_placed_ankle_reaches_its_target_and_the_foot_keeps_its_turn() {
        let rig = Rig::new(&leg_skeleton(), &leg_bank(v3(0.0, 0.0, -1.0))).unwrap();
        let (mut local, before) = rig.pose(&[Q::IDENTITY; 2], V3::ZERO);
        let ankle = rig.ankles(&before)[0].expect("an ankle");
        let target = ankle + v3(0.0, 3.0, 2.0);
        assert!(rig.place_ankles(&mut local, [Some(target), None], rig.right(0.0)));
        let after = rig.world_pose(&local);
        assert!(close(rig.ankles(&after)[0].unwrap(), target));
        let foot = 3;
        assert!(after[foot].0.dot(before[foot].0).abs() > 0.9999);
        // Already there: nothing to do.
        assert!(!rig.place_ankles(&mut local, [Some(target), None], rig.right(0.0)));
    }

    #[test]
    fn a_bone_turned_with_another_ignores_its_parent() {
        // Root ("chest"), thigh ("neck") under it, calf ("clavicle") under
        // the thigh: the calf goes round with the root, not the thigh.
        let rig = Rig::new(&leg_skeleton(), &leg_bank(v3(0.0, 0.0, -1.0))).unwrap();
        let (mut local, before) = rig.pose(&[Q::IDENTITY; 2], V3::ZERO);
        let chest = Q::from_axis_angle(v3(0.0, 0.0, 1.0), 0.3);
        local[0].0 = chest * local[0].0;
        local[1].0 = (local[1].0 * Q::from_axis_angle(v3(1.0, 0.0, 0.0), 0.5)).normalized();
        let mut turned = local.clone();
        rig.turn_with(&mut turned, &before, &[2], 0);
        let after = rig.world_pose(&turned);
        assert!(after[2].0.dot((chest * before[2].0).normalized()).abs() > 0.9999);
        // The thigh keeps its own turn.
        assert!(after[1].0.dot(rig.world_pose(&local)[1].0).abs() > 0.9999);
    }

    #[test]
    fn the_root_is_never_written() {
        let rig = Rig::new(&leg_skeleton(), &leg_bank(v3(0.0, 0.0, -1.0))).unwrap();
        // Root (mapped as the pelvis here) is the skeleton's root; Thigh is mapped.
        assert_eq!(rig.written(|_| true), vec![1]);
        assert!(rig.written(|k| k == 0).is_empty());
    }

    #[test]
    fn a_differing_rest_shape_is_laid_onto_the_source_s() {
        // The source thigh points forward-down at rest; the target's straight down.
        let dir = v3(0.0, 1.0, -1.0).normalized().unwrap();
        let rig = Rig::new(&leg_skeleton(), &leg_bank(dir)).unwrap();
        let (_, world) = rig.pose(&[Q::IDENTITY; 2], V3::ZERO);
        let thigh = (world[2].1 - world[1].1).normalized().unwrap();
        assert!(close(thigh, dir));
    }

    #[test]
    fn a_delta_turns_the_bone_in_the_world_and_the_pelvis_moves_scaled() {
        let rig = Rig::new(&leg_skeleton(), &leg_bank(v3(0.0, 0.0, -1.0))).unwrap();
        // Swing the thigh forward by 90 degrees about +X (canonical = model here).
        let swing = Q::from_axis_angle(v3(1.0, 0.0, 0.0), std::f32::consts::FRAC_PI_2);
        let (_, world) = rig.pose(&[Q::IDENTITY, swing], v3(0.0, 0.0, -0.1));
        assert!(close(world[0].1, v3(0.0, 0.0, 80.0)));
        assert!(close(world[2].1 - world[1].1, v3(0.0, 40.0, 0.0)));
    }

    #[test]
    fn a_target_facing_another_way_gets_the_motion_turned_with_it() {
        // Toes point +X: canonical forward (+Y) is model +X.
        let mut skeleton = leg_skeleton();
        skeleton.rest[4].1 = v3(10.0, 0.0, -10.0);
        let rig = Rig::new(&skeleton, &leg_bank(v3(0.0, 0.0, -1.0))).unwrap();
        let swing = Q::from_axis_angle(v3(1.0, 0.0, 0.0), std::f32::consts::FRAC_PI_2);
        let (_, world) = rig.pose(&[Q::IDENTITY, swing], V3::ZERO);
        assert!(close(world[2].1 - world[1].1, v3(40.0, 0.0, 0.0)));
    }

    #[test]
    fn the_offset_moves_a_spine_that_is_the_pelvis_sibling() {
        // Root > Hub > (Pelvis > Thigh > Calf > Foot > Toe, Spine): a Biped's shape.
        let skeleton = Skeleton {
            names: [
                "Root", "Hub", "Pelvis", "Thigh", "Calf", "Foot", "Toe", "Spine",
            ]
            .map(String::from)
            .to_vec(),
            parents: vec![-1, 0, 1, 2, 3, 4, 5, 1],
            rest: vec![
                (Q::IDENTITY, V3::ZERO),
                (Q::IDENTITY, v3(0.0, 0.0, 90.0)),
                (Q::IDENTITY, V3::ZERO),
                (Q::IDENTITY, V3::ZERO),
                (Q::IDENTITY, v3(0.0, 0.0, -40.0)),
                (Q::IDENTITY, v3(0.0, 0.0, -40.0)),
                (Q::IDENTITY, v3(0.0, 10.0, -10.0)),
                (Q::IDENTITY, v3(0.0, 0.0, 10.0)),
            ],
        };
        let mut bank = leg_bank(v3(0.0, 0.0, -1.0));
        bank.tracks[0].target = "Pelvis".into();
        bank.tracks.push(Track {
            target: "Spine".into(),
            source: "spine".into(),
            target_aim: String::new(),
            source_dir: None,
            region: Region::Body,
        });
        let rig = Rig::new(&skeleton, &bank).unwrap();
        let (local, world) = rig.pose(&[Q::IDENTITY; 3], v3(0.0, 0.0, -0.1));
        assert!(close(world[2].1, v3(0.0, 0.0, 80.0)));
        assert!(close(world[7].1, v3(0.0, 0.0, 90.0)));
        assert!(close(local[2].1, V3::ZERO));
        assert_eq!(rig.written(|_| true), vec![1, 2, 3, 7]);
    }

    /// Root > Hub > (Pelvis > Thigh > Calf > Foot > Toe, Spine > Chest > Neck).
    fn biped() -> (Skeleton, Bank) {
        let skeleton = Skeleton {
            names: [
                "Root", "Hub", "Pelvis", "Thigh", "Calf", "Foot", "Toe", "Spine", "Chest", "Neck",
            ]
            .map(String::from)
            .to_vec(),
            parents: vec![-1, 0, 1, 2, 3, 4, 5, 1, 7, 8],
            rest: vec![
                (Q::IDENTITY, V3::ZERO),
                (Q::IDENTITY, v3(0.0, 0.0, 90.0)),
                (Q::IDENTITY, V3::ZERO),
                (Q::IDENTITY, v3(10.0, 0.0, 0.0)),
                (Q::IDENTITY, v3(0.0, 0.0, -40.0)),
                (Q::IDENTITY, v3(0.0, 0.0, -40.0)),
                (Q::IDENTITY, v3(0.0, 10.0, -10.0)),
                (Q::IDENTITY, v3(0.0, 0.0, 10.0)),
                (Q::IDENTITY, v3(0.0, 0.0, 15.0)),
                (Q::IDENTITY, v3(0.0, 0.0, 20.0)),
            ],
        };
        let mut bank = leg_bank(v3(0.0, 0.0, -1.0));
        bank.tracks[0].target = "Pelvis".into();
        for name in ["Spine", "Chest", "Neck"] {
            bank.tracks.push(Track {
                target: name.into(),
                source: name.to_lowercase(),
                target_aim: String::new(),
                source_dir: None,
                region: Region::Body,
            });
        }
        (skeleton, bank)
    }

    /// Hips, a spine of two, a chest and one arm along +x; the arm's
    /// lengths are 3 and 3.
    fn torso() -> (Vec<i32>, Vec<Pose>) {
        let parents = vec![-1, 0, 1, 2, 3, 4, 5];
        let at = |x, y, z| (Q::IDENTITY, v3(x, y, z));
        let rest = vec![
            at(0.0, 0.0, 10.0), // 0 hips (root)
            at(0.0, 0.0, 2.0),  // 1 spine
            at(0.0, 0.0, 2.0),  // 2 chest
            at(1.0, 0.0, 1.0),  // 3 clavicle
            at(1.0, 0.0, 0.0),  // 4 upper arm
            at(3.0, 0.0, 0.0),  // 5 forearm
            at(3.0, 0.0, 0.0),  // 6 hand
        ];
        (parents, rest)
    }

    #[test]
    fn the_hands_go_where_the_game_holds_them_and_the_elbow_bends_its_way() {
        let (parents, rest) = torso();
        let order = topological(&parents);
        let set = AimSet {
            spine: vec![1, 2],
            chest: 2,
            arms: vec![[4, 5, 6]],
        };
        // The game: the arm bent, the hand forward and in, the elbow down,
        // and the hips turned (its own root motion, left out).
        let mut game = rest.clone();
        game[0].0 = Q::from_axis_angle(v3(0.0, 0.0, 1.0), 1.2);
        game[4].0 = Q::from_axis_angle(v3(0.0, 0.0, 1.0), 0.9)
            * Q::from_axis_angle(v3(1.0, 0.0, 0.0), 0.5);
        game[5].0 = Q::from_axis_angle(v3(0.0, 0.0, 1.0), 1.2);
        game[6].0 = Q::from_axis_angle(v3(0.0, 1.0, 0.0), 0.7);
        // Ours: the chest bowed forward and shifted.
        let mut ours = rest.clone();
        ours[0].1 = v3(0.5, 0.0, 9.0);
        ours[2].0 = Q::from_axis_angle(v3(1.0, 0.0, 0.0), 0.3);
        let mut engine = game.clone();
        engine[0] = ours[0];
        let theirs = world(&parents, &order, &engine);
        let mut posed = ours.clone();
        assert!(aim(&parents, &order, &mut posed, &game, &set, 0.0, V3::ZERO, Q::IDENTITY).is_some());
        let w = world(&parents, &order, &posed);
        let before = world(&parents, &order, &ours);
        // No spine share: the spine and shoulder are ours.
        for b in [1, 2, 3] {
            assert!((w[b].0.conj() * before[b].0).angle() < 1e-4, "bone {b}");
        }
        // The hand: the game's place moved with our chest, the game's turn.
        let carry = before[2].1 - theirs[2].1;
        let want = theirs[6].1 + carry;
        assert!((w[6].1 - want).length() < 1e-2, "{:?} {:?}", w[6].1, want);
        assert!((w[6].0.conj() * theirs[6].0).angle() < 1e-3);
        // The elbow on the game's side of the shoulder-to-hand line.
        let axis = (want - w[4].1).normalized().unwrap();
        let flat = |v: V3| v - axis * v.dot(axis);
        let side = flat(w[5].1 - w[4].1).normalized().unwrap();
        let game_side = flat(theirs[5].1 + carry - w[4].1).normalized().unwrap();
        assert!(side.dot(game_side) > 0.99, "{side:?} {game_side:?}");
        // The arm's bones keep their lengths.
        assert!(((w[5].1 - w[4].1).length() - 3.0).abs() < 1e-3);
        assert!(((w[6].1 - w[5].1).length() - 3.0).abs() < 1e-3);

        // A full spine share turns our chest onto the game's.
        let mut bent = ours.clone();
        assert!(aim(&parents, &order, &mut bent, &game, &set, 1.0, V3::ZERO, Q::IDENTITY).is_some());
        let w = world(&parents, &order, &bent);
        assert!((w[2].0.conj() * theirs[2].0).angle() < 1e-3);
        // Half: about half way.
        let mut half = ours.clone();
        assert!(aim(&parents, &order, &mut half, &game, &set, 0.5, V3::ZERO, Q::IDENTITY).is_some());
        let h = world(&parents, &order, &half);
        let (to_game, to_ours) = (
            (h[2].0.conj() * theirs[2].0).angle(),
            (h[2].0.conj() * before[2].0).angle(),
        );
        assert!((to_game - to_ours).abs() < 0.02, "{to_game} {to_ours}");
        assert!(aim(&parents, &order, &mut half, &game[..3], &set, 0.5, V3::ZERO, Q::IDENTITY).is_none());
    }

    #[test]
    fn a_grip_out_of_reach_moves_to_the_hand_and_the_shoulder_swings() {
        let (parents, rest) = torso();
        let order = topological(&parents);
        let set = AimSet {
            spine: vec![],
            chest: 2,
            arms: vec![[4, 5, 6]],
        };
        // The game's hand 10 out along +x from the shoulder, and up: beyond 6
        // of reach.
        let mut game = rest.clone();
        game[6].1 = v3(7.0, 0.0, 0.0);
        game[4].0 = Q::from_axis_angle(v3(0.0, 1.0, 0.0), -0.4);
        let mut posed = rest.clone();
        posed[4].0 = Q::from_axis_angle(v3(0.0, 1.0, 0.0), 1.0);
        let before = world(&parents, &order, &posed);
        let done = aim(&parents, &order, &mut posed, &game, &set, 0.0, V3::ZERO, Q::IDENTITY).unwrap();
        assert!(done.reach[0] > 1.0, "{:?}", done.reach);
        assert!(done.moved > 0.1, "{}", done.moved);
        let w = world(&parents, &order, &posed);
        // The hand reached, just short of a straight arm.
        let reach = (w[6].1 - w[4].1).length();
        assert!((reach - GRIP_REACH * 6.0).abs() < 1e-2, "{reach}");
        // The shoulder swung toward the hand, by at most its limit.
        let swung = (w[3].0.conj() * before[3].0).angle();
        assert!(swung > 0.05 && swung <= SHOULDER_MOST + 1e-3, "{swung}");
        let target = world(&parents, &order, &{
            let mut g = game.clone();
            g[0] = rest[0];
            g
        })[6]
            .1;
        let (gap_before, gap) = ((target - before[4].1).length(), (target - w[4].1).length());
        assert!(gap < gap_before, "{gap} {gap_before}");
        // The hand is where the grip moved to: the game's place, moved by
        // `moved` toward the shoulder.
        assert!(((target - w[6].1).length() - done.moved).abs() < 1e-2);
    }

    /// The torso with a second arm, along -x (bones 7 to 10).
    fn two_armed() -> (Vec<i32>, Vec<Pose>) {
        let (mut parents, mut rest) = torso();
        let at = |x, y, z| (Q::IDENTITY, v3(x, y, z));
        parents.extend([2, 7, 8, 9]);
        rest.extend([at(-1.0, 0.0, 1.0), at(-1.0, 0.0, 0.0), at(-3.0, 0.0, 0.0), at(-3.0, 0.0, 0.0)]);
        (parents, rest)
    }

    #[test]
    fn both_hands_stay_on_the_weapon_when_one_cannot_reach_the_game_grip() {
        let (parents, rest) = two_armed();
        let order = topological(&parents);
        let set = AimSet {
            spine: vec![],
            chest: 2,
            arms: vec![[4, 5, 6], [8, 9, 10]],
        };
        // The game's grip: the right hand near its shoulder (bent), the left
        // hand reaching across to a foregrip far out in front.
        let mut game = rest.clone();
        game[4].0 = Q::from_axis_angle(v3(0.0, 0.0, 1.0), 1.2);
        game[5].0 = Q::from_axis_angle(v3(0.0, 0.0, 1.0), 1.6);
        game[8].0 = Q::from_axis_angle(v3(0.0, 0.0, 1.0), -1.2);
        game[10].1 = v3(-4.0, 0.0, 0.0);
        let mut g = game.clone();
        g[0] = rest[0];
        let theirs = world(&parents, &order, &g);
        let mut posed = rest.clone();
        let done = aim(&parents, &order, &mut posed, &game, &set, 0.0, V3::ZERO, Q::IDENTITY).unwrap();
        assert!(done.reach[1] > 1.0 && done.reach[0] < 1.0, "{:?}", done.reach);
        assert!(done.moved > 0.1);
        let w = world(&parents, &order, &posed);
        // The hands hold each other as the game holds them: the weapon is
        // in both, its aim kept.
        let (game_gap, gap) = (theirs[10].1 - theirs[6].1, w[10].1 - w[6].1);
        assert!((gap - game_gap).length() < 1e-2, "{gap:?} {game_gap:?}");
        assert!((w[6].0.conj() * theirs[6].0).angle() < 1e-3);
        assert!((w[10].0.conj() * theirs[10].0).angle() < 1e-3);
        // Each within its arm's reach.
        for (upper, hand) in [(4, 6), (8, 10)] {
            assert!((w[hand].1 - w[upper].1).length() <= 6.0 * GRIP_REACH + 1e-2);
        }
    }

    #[test]
    fn a_grip_within_reach_is_not_moved() {
        let (parents, rest) = two_armed();
        let order = topological(&parents);
        let set = AimSet {
            spine: vec![],
            chest: 2,
            arms: vec![[4, 5, 6], [8, 9, 10]],
        };
        let mut game = rest.clone();
        game[5].0 = Q::from_axis_angle(v3(0.0, 0.0, 1.0), 1.5);
        game[9].0 = Q::from_axis_angle(v3(0.0, 0.0, 1.0), -1.5);
        let mut posed = rest.clone();
        let done = aim(&parents, &order, &mut posed, &game, &set, 0.0, V3::ZERO, Q::IDENTITY).unwrap();
        assert_eq!(done.moved, 0.0);
    }

    #[test]
    fn ahead_moves_the_hands_out_and_leaves_their_aim() {
        let (parents, rest) = torso();
        let order = topological(&parents);
        let set = AimSet {
            spine: vec![],
            chest: 2,
            arms: vec![[4, 5, 6]],
        };
        let mut game = rest.clone();
        game[5].0 = Q::from_axis_angle(v3(0.0, 0.0, 1.0), 1.5);
        game[6].0 = Q::from_axis_angle(v3(0.0, 1.0, 0.0), 0.4);
        let (mut still, mut pushed) = (rest.clone(), rest.clone());
        aim(&parents, &order, &mut still, &game, &set, 0.0, V3::ZERO, Q::IDENTITY).unwrap();
        aim(&parents, &order, &mut pushed, &game, &set, 0.0, v3(0.0, 1.0, 0.0), Q::IDENTITY).unwrap();
        let (a, b) = (world(&parents, &order, &still), world(&parents, &order, &pushed));
        assert!((b[6].1 - a[6].1 - v3(0.0, 1.0, 0.0)).length() < 1e-2);
        assert!((b[6].0.conj() * a[6].0).angle() < 1e-3);
    }

    #[test]
    fn follow_turns_the_hands_about_the_chest_with_their_aim() {
        let (parents, rest) = torso();
        let order = topological(&parents);
        let set = AimSet {
            spine: vec![],
            chest: 2,
            arms: vec![[4, 5, 6]],
        };
        let mut game = rest.clone();
        game[4].0 = Q::from_axis_angle(v3(0.0, 0.0, 1.0), 1.0);
        // Well bent, so the turned hand stays within reach.
        game[5].0 = Q::from_axis_angle(v3(0.0, 0.0, 1.0), 2.0);
        let turn = Q::from_axis_angle(v3(0.0, 0.0, 1.0), 0.3);
        let (mut still, mut turned) = (rest.clone(), rest.clone());
        aim(&parents, &order, &mut still, &game, &set, 0.0, V3::ZERO, Q::IDENTITY).unwrap();
        aim(&parents, &order, &mut turned, &game, &set, 0.0, V3::ZERO, turn).unwrap();
        let (a, b) = (world(&parents, &order, &still), world(&parents, &order, &turned));
        let chest = a[2].1;
        let want = chest + turn.rotate(a[6].1 - chest);
        assert!((b[6].1 - want).length() < 1e-2, "{:?} {:?}", b[6].1, want);
        assert!(((turn * a[6].0).conj() * b[6].0).angle() < 1e-3);
    }

    #[test]
    fn the_lean_bends_the_spine_more_going_up_and_leaves_the_legs() {
        let (skeleton, bank) = biped();
        let rig = Rig::new(&skeleton, &bank).unwrap();
        assert_eq!(rig.lean_share, vec![LEAN_PELVIS, 0.0, 0.45, 0.75, 1.0]);
        let forward = Q::from_axis_angle(v3(1.0, 0.0, 0.0), -0.3);
        let adjust = Adjust {
            yaw: 0.0,
            lean: forward,
        };
        let (_, flat) = rig.pose(&[Q::IDENTITY; 5], V3::ZERO);
        let (_, leant) = rig.pose_adjusted(&[Q::IDENTITY; 5], V3::ZERO, &adjust);
        // The neck goes forward (+Y) and the feet stay.
        assert!(leant[9].1.y > flat[9].1.y + 5.0, "{:?}", leant[9].1);
        assert!(close(leant[5].1, flat[5].1));
        // The chest bone turned by the whole lean, the spine by less.
        let turned = |b: usize| (flat[b].0.conj() * leant[b].0).angle();
        assert!((turned(8) - 0.3 * 0.75).abs() < 0.02, "{}", turned(8));
        assert!((turned(9) - 0.3).abs() < 0.02, "{}", turned(9));
    }

    #[test]
    fn the_yaw_turns_the_whole_body_about_the_hips_and_not_the_root() {
        let (skeleton, bank) = biped();
        let rig = Rig::new(&skeleton, &bank).unwrap();
        let quarter = std::f32::consts::FRAC_PI_2;
        let adjust = Adjust {
            yaw: quarter,
            lean: Q::IDENTITY,
        };
        let (local, world) = rig.pose_adjusted(&[Q::IDENTITY; 5], V3::ZERO, &adjust);
        // The toe pointed +Y (forward); turned a quarter counter-clockwise: -X.
        let toe = world[6].1 - world[5].1;
        assert!(close(toe, v3(-10.0, 0.0, -10.0)), "{toe:?}");
        // The thigh sat at +X of the hub, now at +Y; the hub stays put.
        assert!(close(world[3].1, v3(0.0, 10.0, 90.0)), "{:?}", world[3].1);
        assert!(close(world[1].1, v3(0.0, 0.0, 90.0)));
        assert_eq!(local[0], skeleton.rest[0]);
        // Grounded feet with the turn still reach the ground offsets.
        let (_, up) = rig.pose_grounded(&[Q::IDENTITY; 5], V3::ZERO, [6.0, 6.0], &adjust);
        assert!((up[5].1.z - world[5].1.z - 6.0).abs() < 0.05);
    }

    #[test]
    fn parents_come_first_whatever_the_order() {
        let order = topological(&[2, -1, 1, 0]);
        let pos = |b| order.iter().position(|&x| x == b).unwrap();
        assert!(pos(1) < pos(2) && pos(2) < pos(0) && pos(0) < pos(3));
        assert_eq!(topological(&[1, 0]).len(), 2);
    }
}
