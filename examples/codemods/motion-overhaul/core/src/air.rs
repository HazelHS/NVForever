// SPDX-License-Identifier: MIT OR Apache-2.0
//! Where a jump clip leaves the ground and where a landing clip meets it, read
//! from the ankles' heights against the clip's root. A jump clip's root rises
//! with the body (the source's capsule), so in the air the ankles sink below
//! where they stood; a landing clip starts in the air, and touches down when the
//! lower ankle first comes back to its standing height [observed: the GASP-style
//! jump and landing clips, the ankles' heights printed frame by frame].

use crate::bank::Clip;

/// The lower ankle this far (metres) under its height at the clip's start has
/// left the ground.
const LEFT_BELOW: f32 = 0.05;
/// The lower ankle within this (metres) of its lowest has touched down.
const DOWN_WITHIN: f32 = 0.02;

fn lower_ankle(clip: &Clip, f: usize) -> Option<f32> {
    clip.feet.get(f).map(|[l, r]| l.z.min(r.z))
}

/// Seconds into a jump clip where it leaves the ground (0 when it is not seen).
pub fn takeoff(clip: &Clip) -> f32 {
    let Some(stood) = lower_ankle(clip, 0) else {
        return 0.0;
    };
    (1..clip.feet.len())
        .find(|&f| lower_ankle(clip, f).is_some_and(|z| z < stood - LEFT_BELOW))
        .map_or(0.0, |f| f as f32 / clip.rate)
}

/// Seconds into a landing clip where it touches down (0 when it is not seen).
pub fn touchdown(clip: &Clip) -> f32 {
    let lowest = (0..clip.feet.len())
        .filter_map(|f| lower_ankle(clip, f))
        .fold(f32::INFINITY, f32::min);
    if !lowest.is_finite() {
        return 0.0;
    }
    (0..clip.feet.len())
        .find(|&f| lower_ankle(clip, f).is_some_and(|z| z <= lowest + DOWN_WITHIN))
        .map_or(0.0, |f| f as f32 / clip.rate)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bank::{Gait, Stance};
    use crate::math::{v3, V3};

    fn clip_with(heights: &[(f32, f32)]) -> Clip {
        Clip {
            packed: Vec::new(),
            name: "jump".into(),
            stance: Stance::Stand,
            gait: Gait::Air,
            angle: 0.0,
            looping: false,
            rate: 10.0,
            frames: heights.len() as u32,
            velocity: V3::ZERO,
            cycles: Vec::new(),
            rot: Vec::new(),
            pelvis: Vec::new(),
            root: Vec::new(),
            rise: Vec::new(),
            feet: heights
                .iter()
                .map(|&(l, r)| [v3(0.0, 0.0, l), v3(0.0, 0.0, r)])
                .collect(),
        }
    }

    #[test]
    fn a_jump_leaves_when_the_root_rises_past_the_feet() {
        // Stands on the left, swings the right, pushes off at 0.3 s.
        let c = clip_with(&[
            (0.1, 0.3),
            (0.1, 0.35),
            (0.08, 0.3),
            (0.0, 0.3),
            (-0.2, 0.2),
        ]);
        assert!((takeoff(&c) - 0.3).abs() < 1e-6);
        assert_eq!(takeoff(&clip_with(&[(0.1, 0.1), (0.1, 0.1)])), 0.0);
    }

    #[test]
    fn a_landing_touches_down_at_its_lowest() {
        let c = clip_with(&[
            (0.45, 0.3),
            (0.3, 0.25),
            (0.2, 0.15),
            (0.1, 0.3),
            (0.09, 0.1),
        ]);
        assert!((touchdown(&c) - 0.3).abs() < 1e-6);
    }
}
