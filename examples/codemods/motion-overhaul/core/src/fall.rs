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
/// Down, a body's motors hold it softly to GASPALS' lying pose
/// (`M_ragdoll_poses_OnGround`): a quarter of the reach's, enough to keep the
/// limbs from folding as a corpse's do, not enough to lift them
/// [design: by eye].
pub const REST_SHARE: f32 = 0.25;

/// The motor stiffness for `bone` while lying down.
pub fn rest_stiffness(bone: &str) -> f32 {
    reach_stiffness(bone) * REST_SHARE
}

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

/// Bodies held up from below (a contact whose normal points up more than
/// [`HELD_UP`]) a body lying down has at least [design; a person lying
/// rests on more than its pelvis and one arm].
pub const LYING_ON: usize = 3;
pub const HELD_UP: f32 = 0.5;

/// Whether the fall is over by the rig's centre of mass and contacts (the
/// engine's `center-of-mass`, `contacts`): long enough down, the centre of
/// mass slow and the body lying on the ground, or down the longest a fall
/// lasts. A limb still swinging no longer keeps it from getting up, and a
/// body caught still on a ledge's edge, held up by too few bodies, waits.
pub fn settled_on_ground(age: f32, center_speed: f32, held_up: usize) -> bool {
    age >= FALL_MOST || (age >= FALL_LEAST && center_speed < SETTLED_SPEED && held_up >= LYING_ON)
}

/// Where the feet stand: the middle of the points where they are held up
/// (world x, y), if any are.
pub fn support(points: &[[f32; 2]]) -> Option<[f32; 2]> {
    (!points.is_empty()).then(|| {
        let n = points.len() as f32;
        [points.iter().map(|p| p[0]).sum::<f32>() / n, points.iter().map(|p| p[1]).sum::<f32>() / n]
    })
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

/// How a get-up ends: standing still, walking, running or crouched (GASPALS'
/// `M_ragdoll_getup_{stand,walk,run,crouch}_*`; its rolls and GASP's
/// `M_Neutral_GetUp_*` end standing).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RiseEnd {
    Stand,
    Walk,
    Run,
    Crouch,
}

impl RiseEnd {
    /// The end a get-up clip's name says, or none for a clip that is no
    /// get-up.
    pub fn of_name(name: &str) -> Option<RiseEnd> {
        let n = name.to_ascii_lowercase();
        if !n.contains("getup") {
            return None;
        }
        Some(if n.contains("getup_walk") {
            RiseEnd::Walk
        } else if n.contains("getup_run") {
            RiseEnd::Run
        } else if n.contains("getup_crouch") {
            RiseEnd::Crouch
        } else {
            RiseEnd::Stand
        })
    }

    pub fn word(self) -> &'static str {
        match self {
            RiseEnd::Stand => "standing",
            RiseEnd::Walk => "walking",
            RiseEnd::Run => "running",
            RiseEnd::Crouch => "crouched",
        }
    }
}

/// The wanted speeds (units/s) from which a get-up ends walking and running
/// [design; the game's walk is about 80 units/s and its run about 300].
pub const RISE_WALK_FROM: f32 = 40.0;
pub const RISE_RUN_FROM: f32 = 180.0;

/// The end a get-up should have for what the actor wants as it lies:
/// crouched when sneaking, else by the speed it wants to move at.
pub fn rise_end(sneaking: bool, wanted_speed: f32) -> RiseEnd {
    if sneaking {
        RiseEnd::Crouch
    } else if wanted_speed >= RISE_RUN_FROM {
        RiseEnd::Run
    } else if wanted_speed >= RISE_WALK_FROM {
        RiseEnd::Walk
    } else {
        RiseEnd::Stand
    }
}

/// How a body lies about its own length: the angle (radians) its chest's
/// forward (`chest_forward`, where it points) is turned from straight up,
/// about the line from the pelvis to the head: 0 face up, ±π face down,
/// ±π/2 on a side. The same for a body in the world and a clip's pose in its
/// model.
pub fn chest_roll(chest_forward: V3, pelvis: V3, head: V3) -> f32 {
    let along = V3 { x: head.x - pelvis.x, y: head.y - pelvis.y, z: 0.0 };
    let len = along.x.hypot(along.y).max(1e-6);
    let (ax, ay) = (along.x / len, along.y / len);
    // Across the body, level: the along line turned a quarter clockwise.
    let across = chest_forward.x * ay - chest_forward.y * ax;
    across.atan2(chest_forward.z)
}

/// Words for a roll: face up, face down or on its side.
pub fn roll_word(roll: f32) -> &'static str {
    let a = roll.abs();
    if a <= std::f32::consts::FRAC_PI_4 {
        "face up"
    } else if a >= 3.0 * std::f32::consts::FRAC_PI_4 {
        "face down"
    } else {
        "on its side"
    }
}

/// A get-up clip measured on a skeleton: how its first pose lies (its chest
/// roll, the way it lies in its model, its pelvis there, model units) and
/// when it is up (seconds), matching taking over from then.
#[derive(Clone, Debug)]
pub struct GetUp {
    pub clip: u32,
    pub end: RiseEnd,
    pub roll: f32,
    pub way: f32,
    pub pelvis: [f32; 2],
    pub up_at: f32,
}

/// The share of the climb from the lowest pelvis to the last frame's at
/// which a get-up counts as up, and the share it must not drop below after
/// [design; by eye].
pub const UP_SHARE: f32 = 0.85;
pub const UP_STAYS: f32 = 0.7;

/// When a get-up is up, from its pelvis heights a frame (any unit, the
/// height of the hips): the first frame from which the hips reach
/// `UP_SHARE` of the climb from their lowest to their last height and stay
/// above `UP_STAYS` of it; the clip's end when they never do.
pub fn up_at(heights: &[f32], rate: f32) -> f32 {
    let Some(&last) = heights.last() else { return 0.0 };
    let low = heights.iter().copied().fold(f32::INFINITY, f32::min);
    let climb = last - low;
    let end = heights.len().saturating_sub(1) as f32 / rate.max(1e-3);
    if climb <= 1e-4 {
        return end;
    }
    let (up, stays) = (low + climb * UP_SHARE, low + climb * UP_STAYS);
    // The last frame below the floor that must hold; up is after it.
    let after = heights.iter().rposition(|&h| h < stays).map_or(0, |i| i + 1);
    heights[after..]
        .iter()
        .position(|&h| h >= up)
        .map_or(end, |i| (after + i) as f32 / rate.max(1e-3))
}

/// The get-up for a body lying at `roll` that should end `end`: the one of
/// that end whose first pose lies nearest it, else the nearest standing
/// one, else the nearest of any.
pub fn pick_getup(roll: f32, end: RiseEnd, getups: &[GetUp]) -> Option<&GetUp> {
    let off = |g: &&GetUp| crate::sim::wrap(g.roll - roll).abs();
    let nearest = |want: Option<RiseEnd>| {
        getups
            .iter()
            .filter(|g| want.is_none_or(|w| g.end == w))
            .min_by(|a, b| off(a).total_cmp(&off(b)))
    };
    nearest(Some(end)).or_else(|| nearest(Some(RiseEnd::Stand))).or_else(|| nearest(None))
}

/// A model-space offset (x right, y forward) turned to a game heading, in
/// the world.
pub fn to_world(offset: [f32; 2], heading: f32) -> [f32; 2] {
    let (s, c) = heading.sin_cos();
    [offset[0] * c + offset[1] * s, -offset[0] * s + offset[1] * c]
}

#[cfg(test)]
mod tests {

    #[test]
    fn lying_down_holds_softer_than_reaching() {
        for bone in ["Bip01 L UpperArm", "Bip01 Head", "Bip01 Spine1", "Bip01 R Thigh"] {
            let (rest, reach) = (rest_stiffness(bone), reach_stiffness(bone));
            assert!(rest > 0.0 && rest < reach, "{bone}: {rest} of {reach}");
        }
        assert!(rest_stiffness("Bip01 L Forearm") > rest_stiffness("Bip01 L Calf"), "the arms hold more than the legs");
    }

    use super::*;

    #[test]
    fn a_fall_settles_once_the_body_lies_on_the_ground_slow() {
        assert!(!settled_on_ground(FALL_LEAST - 0.1, 0.0, 6), "too soon");
        assert!(settled_on_ground(FALL_LEAST, 10.0, LYING_ON));
        assert!(!settled_on_ground(FALL_LEAST, 10.0, LYING_ON - 1), "held up by too few bodies");
        assert!(!settled_on_ground(2.0, SETTLED_SPEED + 1.0, 8), "still sliding");
        assert!(settled_on_ground(FALL_MOST, 500.0, 0), "the longest a fall lasts");
        assert_eq!(support(&[]), None);
        assert_eq!(support(&[[0.0, 0.0], [10.0, 4.0]]), Some([5.0, 2.0]));
    }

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
    fn the_chest_roll_reads_how_a_body_lies() {
        let (pelvis, head) = (v3(0.0, 0.0, 0.0), v3(0.0, 10.0, 0.0));
        assert!(chest_roll(v3(0.0, 0.0, 1.0), pelvis, head).abs() < 1e-5);
        assert!((chest_roll(v3(0.0, 0.0, -1.0), pelvis, head).abs() - std::f32::consts::PI).abs() < 1e-5);
        let side = chest_roll(v3(1.0, 0.0, 0.0), pelvis, head);
        assert!((side.abs() - std::f32::consts::FRAC_PI_2).abs() < 1e-5);
        assert_eq!(roll_word(side), "on its side");
        // The same lie turned to another heading reads the same.
        let turned = chest_roll(v3(0.0, -1.0, 0.0), pelvis, v3(10.0, 0.0, 0.0));
        assert!((turned - side).abs() < 1e-5, "{turned} {side}");
        assert_eq!(roll_word(0.3), "face up");
        assert_eq!(roll_word(-3.0), "face down");
    }

    #[test]
    fn a_get_up_is_up_once_the_hips_reach_and_stay_high() {
        // Lying, a stumble back down, then up with a walk's bob.
        let h = [0.1, 0.1, 0.5, 0.3, 0.6, 0.85, 0.95, 0.9, 0.95, 0.92, 0.95];
        let t = up_at(&h, 10.0);
        assert!((t - 0.5).abs() < 1e-5, "{t}");
        // Never climbing: the end.
        assert!((up_at(&[0.2, 0.2, 0.2], 10.0) - 0.2).abs() < 1e-5);
    }

    #[test]
    fn a_get_up_is_picked_by_its_end_and_how_it_lies() {
        let g = |clip, end, roll: f32| GetUp { clip, end, roll, way: 0.0, pelvis: [0.0; 2], up_at: 1.0 };
        let all = [
            g(0, RiseEnd::Stand, 0.0),
            g(1, RiseEnd::Stand, 3.1),
            g(2, RiseEnd::Walk, 1.5),
            g(3, RiseEnd::Walk, -3.0),
        ];
        assert_eq!(pick_getup(3.0, RiseEnd::Walk, &all).unwrap().clip, 3);
        assert_eq!(pick_getup(-3.1, RiseEnd::Stand, &all).unwrap().clip, 1);
        // No crouched get-up: the nearest standing one.
        assert_eq!(pick_getup(0.2, RiseEnd::Crouch, &all).unwrap().clip, 0);
        assert_eq!(rise_end(true, 300.0), RiseEnd::Crouch);
        assert_eq!(rise_end(false, 300.0), RiseEnd::Run);
        assert_eq!(rise_end(false, 80.0), RiseEnd::Walk);
        assert_eq!(rise_end(false, 0.0), RiseEnd::Stand);
        assert_eq!(RiseEnd::of_name("M_ragdoll_getup_crouch_L"), Some(RiseEnd::Crouch));
        assert_eq!(RiseEnd::of_name("M_Neutral_GetUp_Back"), Some(RiseEnd::Stand));
        assert_eq!(RiseEnd::of_name("M_ragdoll_getup_roll_R"), Some(RiseEnd::Stand));
        assert_eq!(RiseEnd::of_name("M_ragdoll_reach_left"), None);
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
