// SPDX-License-Identifier: MIT OR Apache-2.0
//! Levels of detail for the people the mod poses (anim-overhaul-mod.md §10):
//! the nearest few get the whole work (motion matching, foot IK), the others
//! the clip graph and no foot IK, a change of level faded over a moment.

use std::collections::HashSet;

/// How many people get full detail, and within how far of the player
/// (game units); one who has it keeps it out to `KEEP` and is ranked as if
/// `KEEP - NEAR` nearer, so two at about the same distance do not trade it
/// back and forth [design; values by eye, the motion budget measured in
/// smoke `codemod-motion-overhaul-crowd`].
pub const FULL: usize = 3;
/// The most people posed, and the most at full detail (config `npc_count`
/// and `npc_full_detail`): the plan's 20 (anim-overhaul-mod.md §10). Twenty
/// at full detail cost the motion tier 1.2 ms a frame and nothing measurable
/// on the frame [observed 2026-12-12: smoke `codemod-motion-overhaul-crowd-20`].
pub const MOST: usize = 20;
pub const NEAR: f32 = 1000.0;
pub const KEEP: f32 = 1250.0;

/// Seconds over which a change of level fades from the pose before it.
pub const FADE: f32 = 0.3;

/// The people (`(actor, distance)`) with full detail now, given those who
/// had it (`had`), at most `count`.
pub fn full_detail(people: &[(u32, f32)], had: &HashSet<u32>, count: usize) -> HashSet<u32> {
    let mut ranked: Vec<(f32, u32)> = people
        .iter()
        .filter_map(|&(actor, d)| {
            let kept = had.contains(&actor);
            let reach = if kept { KEEP } else { NEAR };
            (d.is_finite() && d <= reach).then_some((if kept { d - (KEEP - NEAR) } else { d }, actor))
        })
        .collect();
    ranked.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    ranked.into_iter().take(count).map(|(_, a)| a).collect()
}

/// How much of the pose before a change of level still shows, `left`
/// seconds of the fade to go: 1 at the change, 0 at the end, smoothly.
pub fn fade_weight(left: f32) -> f32 {
    let t = (left / FADE).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_nearest_few_get_full_detail() {
        let people = [(1, 900.0), (2, 200.0), (3, 500.0), (4, 700.0), (5, 1100.0)];
        let full = full_detail(&people, &HashSet::new(), FULL);
        assert_eq!(full, HashSet::from([2, 3, 4]));
        // Beyond NEAR, none.
        let far = full_detail(&[(6, 1100.0)], &HashSet::new(), FULL);
        assert!(far.is_empty());
    }

    #[test]
    fn full_detail_is_kept_against_one_a_little_nearer() {
        let had = HashSet::from([4]);
        // 4 drifted past NEAR and a little past 1: it keeps its place.
        let people = [(1, 900.0), (2, 200.0), (3, 500.0), (4, 1050.0)];
        assert_eq!(full_detail(&people, &had, FULL), HashSet::from([2, 3, 4]));
        // Past KEEP it goes.
        let people = [(1, 600.0), (2, 200.0), (3, 500.0), (4, 1300.0)];
        assert_eq!(full_detail(&people, &had, FULL), HashSet::from([1, 2, 3]));
    }

    #[test]
    fn a_fade_goes_from_the_old_pose_to_the_new() {
        assert_eq!(fade_weight(FADE), 1.0);
        assert_eq!(fade_weight(0.0), 0.0);
        assert!((fade_weight(FADE / 2.0) - 0.5).abs() < 1e-6);
    }
}
