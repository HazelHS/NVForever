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

fn world(parents: &[i32], order: &[usize], local: &[(Q, V3)]) -> Vec<(Q, V3)> {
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

    /// The local rotation for `split` that grafts another pose's body from
    /// `split` up onto this one (`local`: this pose; `other`: the engine's, both
    /// local to their parents, by bone). The bones above `split` keep the other
    /// pose's locals, so in the model they sit as the other pose has them; `split`
    /// itself takes the other pose's model rotation, `keep` of the way towards
    /// this pose's own (some of this pose's sway). The roots are taken from this
    /// pose in both, so the engine's root motion does not turn the graft.
    /// `None` when the poses do not fit the skeleton.
    pub fn graft(&self, local: &[Pose], other: &[Pose], split: usize, keep: f32) -> Option<Q> {
        let n = self.parents.len();
        if local.len() != n || other.len() != n || split >= n {
            return None;
        }
        let parent = usize::try_from(self.parents[split]).ok().filter(|&p| p < n)?;
        let mut theirs = other.to_vec();
        for b in 0..n {
            if self.parents[b] < 0 {
                theirs[b] = local[b];
            }
        }
        let ours = world(&self.parents, &self.order, local);
        let theirs = world(&self.parents, &self.order, &theirs);
        let target = theirs[split].0.nlerp(ours[split].0, keep.clamp(0.0, 1.0));
        Some((ours[parent].0.conj() * target).normalized())
    }
}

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
    let axis0 = ac.cross(ab).normalized().unwrap_or(bend);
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

    #[test]
    fn a_graft_keeps_the_engines_upper_body_in_the_model_over_our_hips() {
        let (skeleton, bank) = biped();
        let rig = Rig::new(&skeleton, &bank).unwrap();
        assert_eq!(rig.subtree(7), vec![7, 8, 9]);
        // Ours: the body turned a quarter (the yaw lag) and leant forward.
        let adjust = Adjust {
            yaw: 0.6,
            lean: Q::from_axis_angle(v3(1.0, 0.0, 0.0), -0.3),
        };
        let (mut local, _) = rig.pose_adjusted(&[Q::IDENTITY; 5], V3::ZERO, &adjust);
        // The engine's: the chest bent back and the root turned (its own
        // movement), which the graft leaves out.
        let mut other = skeleton.rest.clone();
        other[0].0 = Q::from_axis_angle(v3(0.0, 0.0, 1.0), 1.0);
        other[8].0 = Q::from_axis_angle(v3(1.0, 0.0, 0.0), 0.4);
        let mut engine = other.clone();
        engine[0] = local[0];
        let engine_world = world(&skeleton.parents, &rig.order, &engine);
        local[7].0 = rig.graft(&local, &other, 7, 0.0).unwrap();
        // Above the split, the engine's locals.
        local[8] = other[8];
        local[9] = other[9];
        let grafted = world(&skeleton.parents, &rig.order, &local);
        for b in [7, 8, 9] {
            let turn = (grafted[b].0.conj() * engine_world[b].0).angle();
            assert!(turn < 1e-3, "bone {b} turned {turn} from the engine's");
        }
        // Half kept: half way between the two at the split.
        let (ours, _) = rig.pose_adjusted(&[Q::IDENTITY; 5], V3::ZERO, &adjust);
        let half = rig.graft(&ours, &other, 7, 0.5).unwrap();
        let full = rig.graft(&ours, &other, 7, 0.0).unwrap();
        let mine = ours[7].0;
        let (a, b) = ((full.conj() * half).angle(), (half.conj() * mine).angle());
        assert!((a - b).abs() < 0.02, "{a} {b}");
        assert!(rig.graft(&ours, &other[..3], 7, 0.0).is_none());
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
