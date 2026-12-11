// SPDX-License-Identifier: MIT OR Apache-2.0
//! Falling and getting up (milestone E; docs/codemods/anim-overhaul-mod.md
//! §9.6): a hit that cripples a leg lets the whole physical rig go limp, and
//! once the body lies still a get-up clip stands it back up, chosen by which
//! way the chest faces and turned to the way the body lies.

use crate::math::{V3, Q};

/// Seconds a fall lasts at least before the body may get up, and at most
/// (it gets up even if something keeps it moving) [design; by eye].
pub const FALL_LEAST: f32 = 1.2;
pub const FALL_MOST: f32 = 4.0;

/// The fastest a body may move (units/s) for the fall to count as settled
/// [design; by eye].
pub const SETTLED_SPEED: f32 = 40.0;

/// Seconds a fall is powered, the arms reaching to break it and the head
/// held, before the body goes limp [design; by eye].
pub const FALL_POWERED: f32 = 0.9;

/// The ways a falling body reaches, clockwise from forward (the bank's
/// `M_ragdoll_reach_*` clips).
pub const REACH_WAYS: [&str; 4] = ["forward", "right", "back", "left"];

/// The tip a fall reads as no tip (units): below it the push's way counts.
pub const TIP_LEAST: f32 = 5.0;

/// How strongly each body is held to the reaching pose while falling, by its
/// bone's name: the arms stiff enough to reach, the head held, the spine
/// loose and the legs looser, so the body still falls [design; by eye].
pub fn reach_stiffness(bone: &str) -> f32 {
    let b = bone.to_ascii_lowercase();
    if b.contains("arm") || b.contains("hand") || b.contains("clavicle") {
        1500.0
    } else if b.contains("head") || b.contains("neck") {
        800.0
    } else if b.contains("spine") || b.contains("pelvis") {
        300.0
    } else {
        60.0
    }
}

/// The two reach ways a tip lies between and their weights, from the tip
/// in the body's frame (right, forward); the way the push went (`push`, the
/// same frame) while the body has not tipped yet.
pub fn reach_weights(tip: [f32; 2], push: [f32; 2]) -> [(usize, f32); 2] {
    let way = if tip[0].hypot(tip[1]) >= TIP_LEAST { tip } else { push };
    if way[0].hypot(way[1]) < 1e-4 {
        return [(0, 1.0), (1, 0.0)];
    }
    // Clockwise from forward, in quarters.
    let quarters = way[0].atan2(way[1]).rem_euclid(std::f32::consts::TAU) / std::f32::consts::FRAC_PI_2;
    let first = (quarters.floor() as usize) % 4;
    let w = quarters - quarters.floor();
    [(first, 1.0 - w), ((first + 1) % 4, w)]
}

/// Whether a hit fells the actor: it cripples a leg.
pub fn fells(part: &str, crippled: bool) -> bool {
    crippled && part.to_ascii_lowercase().contains("leg")
}

/// Whether the fall is over: long enough down and every body slow, or
/// down the longest a fall lasts.
pub fn settled(age: f32, fastest: f32) -> bool {
    age >= FALL_MOST || (age >= FALL_LEAST && fastest < SETTLED_SPEED)
}

/// The chest's forward in its own frame, from its rotation while standing
/// and the way the actor then faced (game heading, clockwise from +Y).
pub fn chest_forward(standing: Q, heading: f32) -> V3 {
    let (s, c) = heading.sin_cos();
    standing.conj().rotate(V3 { x: s, y: c, z: 0.0 })
}

/// Whether a body lying with its chest turned `lying` faces up (its chest's
/// forward, `forward`, points above the horizontal).
pub fn face_up(lying: Q, forward: V3) -> bool {
    lying.rotate(forward).z > 0.0
}

/// The way a body lies, from its pelvis to its head: a game heading
/// (clockwise from +Y), for positions in the world or in a model whose +Y is
/// its forward.
pub fn lying_way(pelvis: V3, head: V3) -> f32 {
    (head.x - pelvis.x).atan2(head.y - pelvis.y)
}

/// The heading a get-up clip is played at so the body it starts lying in
/// lies the way the fallen one does: `world` the fallen body's way, `clip`
/// the clip's first pose's way in its model.
pub fn rise_heading(world: f32, clip: f32) -> f32 {
    crate::sim::wrap(world - clip)
}

/// A model-space offset (x right, y forward) turned to a game heading, in
/// the world.
pub fn to_world(offset: [f32; 2], heading: f32) -> [f32; 2] {
    let (s, c) = heading.sin_cos();
    [offset[0] * c + offset[1] * s, -offset[0] * s + offset[1] * c]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v3(x: f32, y: f32, z: f32) -> V3 {
        V3 { x, y, z }
    }

    #[test]
    fn a_fall_reaches_the_way_the_body_tips() {
        // Tipping straight back: the back reach alone.
        let w = reach_weights([0.0, -20.0], [0.0, 0.0]);
        assert_eq!(w[0].0, 2);
        assert!((w[0].1 - 1.0).abs() < 1e-4);
        // Forward and to the right alike: forward and right half each.
        let w = reach_weights([10.0, 10.0], [0.0, 0.0]);
        assert_eq!((w[0].0, w[1].0), (0, 1));
        assert!((w[0].1 - 0.5).abs() < 1e-4 && (w[1].1 - 0.5).abs() < 1e-4);
        // Not tipped yet: the push's way (to the left).
        let w = reach_weights([0.5, 0.5], [-1.0, 0.0]);
        assert_eq!(w[0].0, 3);
        assert!(reach_stiffness("Bip01 L Forearm") > reach_stiffness("Bip01 Spine1"));
        assert!(reach_stiffness("Bip01 Spine1") > reach_stiffness("Bip01 R Calf"));
    }

    #[test]
    fn only_a_crippled_leg_fells() {
        assert!(fells("Left Leg", true) && fells("RightLeg", true));
        assert!(!fells("Left Leg", false) && !fells("Torso", true));
    }

    #[test]
    fn a_fall_ends_when_the_body_lies_still_or_at_the_latest() {
        assert!(!settled(0.5, 0.0));
        assert!(!settled(2.0, 100.0));
        assert!(settled(2.0, 10.0));
        assert!(settled(FALL_MOST, 500.0));
    }

    #[test]
    fn the_chest_faces_up_on_its_back_and_down_on_its_front() {
        // Standing facing east (heading 90°) with the chest's frame turned
        // a quarter about z.
        let standing = Q::from_axis_angle(v3(0.0, 0.0, 1.0), 0.7);
        let fwd = chest_forward(standing, std::f32::consts::FRAC_PI_2);
        assert!((standing.rotate(fwd) - v3(1.0, 0.0, 0.0)).length() < 1e-4);
        // On its back: the body pitched a quarter back about its right
        // (south, -y, when facing east), the forward turned up.
        let back = Q::from_axis_angle(v3(0.0, 1.0, 0.0), -std::f32::consts::FRAC_PI_2) * standing;
        assert!(face_up(back, fwd));
        let front = Q::from_axis_angle(v3(0.0, 1.0, 0.0), std::f32::consts::FRAC_PI_2) * standing;
        assert!(!face_up(front, fwd));
    }

    #[test]
    fn the_rise_turns_the_clip_to_the_way_the_body_lies() {
        // Lying head to the east (90°); the clip lies head backwards (180°).
        let world = lying_way(v3(0.0, 0.0, 0.0), v3(10.0, 0.0, 2.0));
        assert!((world - std::f32::consts::FRAC_PI_2).abs() < 1e-5);
        let clip = lying_way(v3(0.0, 0.0, 0.0), v3(0.0, -1.0, 0.1));
        let h = rise_heading(world, clip);
        // The clip's backwards turned by h points east.
        let w = to_world([0.0, -1.0], h);
        assert!((w[0] - 1.0).abs() < 1e-4 && w[1].abs() < 1e-4, "{w:?} at {h}");
    }
}
