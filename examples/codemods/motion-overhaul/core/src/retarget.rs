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
//! Unmapped bones keep their rest pose relative to their parent. The pelvis
//! bone also takes the bank's pelvis offset, scaled by the leg-length ratio.

use crate::bank::Bank;
use crate::math::{v3, Q, V3};

/// A bone's rotation and position.
pub type Pose = (Q, V3);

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
    pelvis_bone: Option<usize>,
    /// Canonical frame to model frame.
    pub frame: Q,
    /// Target units per source metre.
    pub scale: f32,
    /// Tracks the skeleton has a bone for.
    pub tracks_found: usize,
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
        Ok(Rig {
            order,
            parents: skeleton.parents.clone(),
            rest: skeleton.rest.clone(),
            rest_world,
            pelvis_bone: track_bones
                .get(bank.pelvis_track as usize)
                .copied()
                .flatten(),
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
        let n = self.rest.len();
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
                    let g = (to_model * d * from_model) * self.shape[k] * self.rest_world[b].0;
                    local[b].0 = (pr.conj() * g).normalized();
                    g
                }
                None => pr * lr,
            };
            let pos = if Some(b) == self.pelvis_bone {
                let p = self.rest_world[b].1 + to_model.rotate(pelvis * self.scale);
                local[b].1 = pr.conj().rotate(p - pp);
                p
            } else {
                pp + pr.rotate(lp)
            };
            out[b] = (rot, pos);
        }
        (local, out)
    }

    /// Rest world poses (for reports and tests).
    pub fn rest_world(&self) -> &[(Q, V3)] {
        &self.rest_world
    }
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
    fn parents_come_first_whatever_the_order() {
        let order = topological(&[2, -1, 1, 0]);
        let pos = |b| order.iter().position(|&x| x == b).unwrap();
        assert!(pos(1) < pos(2) && pos(2) < pos(0) && pos(0) < pos(3));
        assert_eq!(topological(&[1, 0]).len(), 2);
    }
}
