// SPDX-License-Identifier: MIT OR Apache-2.0
//! Physical hit reactions, the first state of anim-overhaul-mod.md §9.1
//! ("Reacting"): a hit powers the bodies around where it struck, pushes them
//! the way it travelled, and their motors pull them back toward the animated
//! pose, loose at first and stiffer as they recover, until they follow the
//! pose again (kinematic) [design].
//!
//! The root body (the pelvis) is never powered: the actor stays on its feet
//! (code-mods-0.4-animation.md §16, "powering only an arm leaves the actor on
//! its feet").

use crate::math::{Q, V3};

/// Seconds the region stays loose after a hit, then seconds over which its
/// motors stiffen until it follows the pose again [design; values chosen by
/// eye].
pub const LOOSE: f32 = 0.15;
pub const RECOVER: f32 = 0.35;

/// The motors' stiffness while loose and when recovered: the engine's motors
/// are rapier's acceleration-based ones, so the natural frequency is the
/// square root (about 17 and 50 radians a second) whatever the body's mass
/// [documented: rapier3d 0.36.1 `MotorModel::AccelerationBased`, the default].
/// Gravity is game units' (685 a second squared): the engine's own test holds
/// an arm level at 2000 (crates/fnv-phys/tests/ragdoll.rs), and 30 to 400 let
/// the arms fall across the body [observed: 2026-12-11, motion-flinch smoke].
pub const STIFF_LOOSE: f32 = 120.0;
pub const STIFF_FULL: f32 = 2500.0;

/// Damping for `stiffness`: a ratio of 0.35 on an acceleration-based spring
/// (`2·ζ·√k`), so the struck region rocks and springs back; near critical
/// (1.4·√k) took the push's speed away within a few hundredths of a second
/// [design; observed 2026-12-11, motion-flinch smoke].
pub fn damping(stiffness: f32) -> f32 {
    0.7 * stiffness.max(0.0).sqrt()
}

/// The body nearest `point` (`pos` each body's place, in the same frame).
pub fn nearest(pos: &[V3], point: V3) -> Option<usize> {
    (0..pos.len()).min_by(|&a, &b| (pos[a] - point).length().total_cmp(&(pos[b] - point).length()))
}

/// The bones that stand for a hit's body part (the game's body part names,
/// `Torso`, `Head1`, `LeftArm2`, `RightLeg3` ...), best first: the part's
/// number picks along the limb (1 the upper arm or thigh, 2 the forearm or
/// calf, 3 the foot) [hypothesis: from the names; the game's body part data
/// is not read here].
pub fn part_bones(part: &str) -> &'static [&'static str] {
    let p = part.to_ascii_lowercase();
    let n = p.chars().last().and_then(|c| c.to_digit(10)).unwrap_or(0);
    let left = p.contains("left");
    match () {
        _ if p.contains("head") || p.contains("brain") => &["Bip01 Head", "Bip01 Neck1", "Bip01 Neck"],
        _ if p.contains("arm") => match (left, n) {
            (true, 1) => &["Bip01 L UpperArm"],
            (true, _) => &["Bip01 L Forearm", "Bip01 L UpperArm"],
            (false, 1) => &["Bip01 R UpperArm"],
            (false, _) => &["Bip01 R Forearm", "Bip01 R UpperArm"],
        },
        _ if p.contains("leg") => match (left, n) {
            (true, 1) => &["Bip01 L Thigh"],
            (true, 3) => &["Bip01 L Foot", "Bip01 L Calf"],
            (true, _) => &["Bip01 L Calf", "Bip01 L Thigh"],
            (false, 1) => &["Bip01 R Thigh"],
            (false, 3) => &["Bip01 R Foot", "Bip01 R Calf"],
            (false, _) => &["Bip01 R Calf", "Bip01 R Thigh"],
        },
        _ if p.contains("torso") => &["Bip01 Spine2", "Bip01 Spine1", "Bip01 Spine"],
        _ => &[],
    }
}

/// The body a hit struck: the first of its part's bones the rig has (by
/// body name), else the body nearest where it struck; a hit with neither (the
/// engine sends zeros for a point it does not know) strikes the torso.
pub fn struck(names: &[String], pos: &[V3], part: &str, point: V3) -> Option<usize> {
    let by_part = |part: &str| part_bones(part).iter().find_map(|bone| names.iter().position(|n| n == bone));
    let known = point.x != 0.0 || point.y != 0.0 || point.z != 0.0;
    by_part(part).or_else(|| if known { nearest(pos, point) } else { by_part("Torso") })
}

/// The bodies a hit on body `near` powers: it and every body under it, and
/// its joint parent's too when it is that parent's only child (a forearm
/// looses the whole arm, the head the neck; an upper arm not the chest),
/// never a root (`parents[b] < 0`); a hit on a root powers its child with the
/// most bodies under it (the spine, not a leg). The whole limb goes loose, out to its end: a body left
/// kinematic under a powered one is held where the animation puts it and
/// pins the powered chain between two places it cannot both reach (the joints
/// were 30 to 170 degrees off their targets with the head, forearms and hands
/// left kinematic) [observed: 2026-12-11, motion-flinch smoke].
pub fn region(parents: &[i32], near: usize) -> Vec<u16> {
    let n = parents.len();
    if near >= n {
        return Vec::new();
    }
    let parent = |b: usize| usize::try_from(parents[b]).ok().filter(|&p| p < n);
    let under = |top: usize| -> Vec<usize> {
        let mut inside = vec![false; n];
        inside[top] = true;
        // Parents may come after their children: repeat until nothing joins.
        let mut grew = true;
        while grew {
            grew = false;
            for b in 0..n {
                if !inside[b] && parent(b).is_some_and(|p| inside[p]) {
                    inside[b] = true;
                    grew = true;
                }
            }
        }
        (0..n).filter(|&b| inside[b]).collect()
    };
    let top = match parent(near) {
        None => match (0..n).filter(|&b| parent(b) == Some(near)).max_by_key(|&b| under(b).len()) {
            Some(child) => child,
            None => return Vec::new(),
        },
        Some(p) if parent(p).is_some() && (0..n).filter(|&b| parent(b) == Some(p)).count() == 1 => p,
        Some(_) => near,
    };
    under(top).into_iter().filter_map(|b| u16::try_from(b).ok()).collect()
}

/// How hard a hit on `part` shoves the step, game units a second of ground
/// velocity: a leg most (the body loses its footing), the torso less, the head
/// and arms a little; a crippled leg more [design; values by eye, a step of
/// about 20 to 40 units back to the wish's pace].
pub fn stumble(part: &str, crippled: bool) -> f32 {
    let p = part.to_ascii_lowercase();
    let leg = p.contains("leg");
    let base = if leg {
        150.0
    } else if p.contains("torso") || p.is_empty() {
        70.0
    } else if p.contains("head") || p.contains("brain") {
        50.0
    } else {
        30.0
    };
    base + if crippled && leg { 100.0 } else { 0.0 }
}

/// One actor's reaction: the powered bodies and the seconds since the hit.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Reaction {
    pub bodies: Vec<u16>,
    pub age: f32,
    /// The pushed body, the root body and where the pushed one sat from the
    /// root when struck: how far the push moved it is measured from there.
    pub watch: Option<(u16, u16, V3)>,
    /// The farthest the pushed body moved from that place (units).
    pub most: f32,
    /// The loose joint farthest off the pose it is sent in the latest frame
    /// and by how much (radians): what is left when the pose takes the bodies
    /// back.
    pub off: (u16, f32),
}

impl Reaction {
    /// A new hit: these bodies join (a second hit while reacting starts the
    /// clock again and keeps the bodies already loose).
    pub fn hit(&mut self, bodies: &[u16]) {
        for &b in bodies {
            if !self.bodies.contains(&b) {
                self.bodies.push(b);
            }
        }
        self.age = 0.0;
    }

    pub fn step(&mut self, dt: f32) {
        self.age += dt.max(0.0);
    }

    /// The motors' stiffness now, or `None` once recovered (the bodies go
    /// back to following the pose).
    pub fn stiffness(&self) -> Option<f32> {
        if self.bodies.is_empty() || self.age >= LOOSE + RECOVER {
            return None;
        }
        let t = ((self.age - LOOSE) / RECOVER).clamp(0.0, 1.0);
        let t = t * t * (3.0 - 2.0 * t);
        Some(STIFF_LOOSE + (STIFF_FULL - STIFF_LOOSE) * t)
    }
}

/// A body's motor target: its bone's rotation relative to its joint parent's
/// bone, from both bones' rotations in one frame (the model's).
pub fn relative(parent: Q, child: Q) -> Q {
    (parent.conj() * child).normalized()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(x: f32, y: f32, z: f32) -> V3 {
        V3 { x, y, z }
    }

    /// Pelvis (root), spine, chest, head, an arm: upper arm, forearm, hand.
    fn body() -> (Vec<i32>, Vec<V3>) {
        (
            vec![-1, 0, 1, 2, 2, 4, 5],
            vec![
                v(0.0, 0.0, 90.0),
                v(0.0, 0.0, 105.0),
                v(0.0, 0.0, 125.0),
                v(0.0, 0.0, 150.0),
                v(15.0, 0.0, 135.0),
                v(25.0, 0.0, 110.0),
                v(30.0, 0.0, 88.0),
            ],
        )
    }

    #[test]
    fn a_hit_on_the_forearm_looses_the_arm() {
        let (parents, pos) = body();
        let near = nearest(&pos, v(26.0, 3.0, 112.0)).unwrap();
        assert_eq!(region(&parents, near), [4, 5, 6]);
    }

    #[test]
    fn a_hit_looses_out_to_the_limbs_ends_never_the_root() {
        let (parents, _) = body();
        // On the pelvis: the spine and all above it.
        assert_eq!(region(&parents, 0), [1, 2, 3, 4, 5, 6]);
        // On the spine: the same, never the pelvis.
        assert_eq!(region(&parents, 1), [1, 2, 3, 4, 5, 6]);
        // On the head: the head alone (the chest holds the arm too).
        assert_eq!(region(&parents, 3), [3]);
        // On the upper arm: the arm, not the chest.
        assert_eq!(region(&parents, 4), [4, 5, 6]);
        // On the chest: the chest and all on it (the spine holds it alone).
        assert_eq!(region(&parents, 2), [1, 2, 3, 4, 5, 6]);
    }

    #[test]
    fn the_body_part_names_the_body_before_the_point() {
        let names: Vec<String> = ["Bip01 Pelvis", "Bip01 Spine", "Bip01 Spine2", "Bip01 Head", "Bip01 R UpperArm", "Bip01 R Forearm", "Bip01 R Hand"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        let (_, pos) = body();
        let feet = v(0.0, 0.0, 0.0);
        assert_eq!(struck(&names, &pos, "Torso", feet), Some(2));
        assert_eq!(struck(&names, &pos, "Head1", feet), Some(3));
        assert_eq!(struck(&names, &pos, "RightArm1", feet), Some(4));
        assert_eq!(struck(&names, &pos, "RightArm2", feet), Some(5));
        // No such body: the nearest to where it struck.
        assert_eq!(struck(&names, &pos, "LeftLeg2", v(30.0, 0.0, 90.0)), Some(6));
        assert_eq!(struck(&names, &pos, "", v(0.0, 0.0, 150.0)), Some(3));
        // Neither a part nor a point: the torso.
        assert_eq!(struck(&names, &pos, "", feet), Some(2));
    }

    #[test]
    fn a_leg_hit_shoves_the_step_most() {
        assert!(stumble("Left Leg 1", false) > stumble("Torso", false));
        assert!(stumble("Torso", false) > stumble("Right Arm 1", false));
        assert!(stumble("Right Leg 2", true) > stumble("Right Leg 2", false));
        assert_eq!(stumble("Right Arm 1", true), stumble("Right Arm 1", false), "a crippled arm: no worse footing");
    }

    #[test]
    fn a_reaction_loosens_then_stiffens_and_ends() {
        let mut r = Reaction::default();
        assert_eq!(r.stiffness(), None, "no bodies, nothing powered");
        r.hit(&[4, 5]);
        assert_eq!(r.stiffness(), Some(STIFF_LOOSE));
        r.step(LOOSE + RECOVER * 0.5);
        let mid = r.stiffness().unwrap();
        assert!(mid > STIFF_LOOSE && mid < STIFF_FULL, "{mid}");
        // A second hit starts again and keeps the first bodies.
        r.hit(&[5, 6]);
        assert_eq!((r.bodies.as_slice(), r.stiffness()), ([4, 5, 6].as_slice(), Some(STIFF_LOOSE)));
        r.step(LOOSE + RECOVER);
        assert_eq!(r.stiffness(), None);
    }

    #[test]
    fn a_target_is_the_turn_from_the_parent() {
        let up = v(0.0, 0.0, 1.0);
        let parent = Q::from_axis_angle(up, 0.5);
        let child = Q::from_axis_angle(up, 0.8);
        let rel = relative(parent, child);
        assert!((rel.dot(Q::from_axis_angle(up, 0.3)).abs() - 1.0).abs() < 1e-5);
        assert!(damping(100.0) > 6.9 && damping(100.0) < 7.1);
    }
}
