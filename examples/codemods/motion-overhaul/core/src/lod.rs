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

/// The share of the motion budget (`motion-types.motion-load`) past which
/// full detail is shed, one person a frame, and under which, held for
/// `CALM` seconds, one more is given back [design; values by eye: past the
/// budget a call is interrupted and the instance stopped, and twenty at full
/// detail peaked at 3.7 of 4 ms with three games running, 2026-12-12].
pub const SHED_PAST: f32 = 0.75;
pub const CALM_UNDER: f32 = 0.5;
pub const CALM: f32 = 1.0;

/// How many may have full detail now, under the motion budget: at most the
/// setting's count, fewer while the mod's calls take too much of the budget.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Shed {
    /// The most allowed now; `None` until the first step (the setting's).
    cap: Option<usize>,
    /// Seconds the load has stayed under `CALM_UNDER`.
    calm: f32,
}

impl Shed {
    /// Steps by a frame of `dt` seconds with the last frame's `load`; gives
    /// how many may have full detail, at most `want`.
    pub fn step(&mut self, load: f32, want: usize, dt: f32) -> usize {
        let cap = self.cap.unwrap_or(want).min(want);
        let cap = if load > SHED_PAST {
            self.calm = 0.0;
            cap.saturating_sub(1)
        } else if load < CALM_UNDER {
            self.calm += dt;
            if self.calm >= CALM && cap < want {
                self.calm = 0.0;
                cap + 1
            } else {
                cap
            }
        } else {
            self.calm = 0.0;
            cap
        };
        self.cap = Some(cap);
        cap
    }

    /// Fewer than the setting's are allowed now.
    pub fn shedding(&self, want: usize) -> bool {
        self.cap.is_some_and(|c| c < want)
    }
}

/// Seconds over which a change of level fades from the pose before it.
pub const FADE: f32 = 0.3;

/// The third level: past `HAND_BACK_FROM` units from the player a person's
/// pose eases into the game's own, all of it by `HAND_BACK_TO`, so letting
/// the person go (the mod's `NPC_LET_GO`, further out) shows no jump
/// [design; values by eye, inside the engine's motion range].
pub const HAND_BACK_FROM: f32 = 1700.0;
pub const HAND_BACK_TO: f32 = 1900.0;

/// How much of the game's own pose a person at `distance` takes (0 to 1,
/// eased at both ends).
pub fn hand_back(distance: f32) -> f32 {
    let t = ((distance - HAND_BACK_FROM) / (HAND_BACK_TO - HAND_BACK_FROM)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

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
    fn far_people_ease_into_the_game_s_pose() {
        assert_eq!(hand_back(HAND_BACK_FROM - 1.0), 0.0);
        assert_eq!(hand_back(HAND_BACK_TO + 1.0), 1.0);
        let mid = hand_back((HAND_BACK_FROM + HAND_BACK_TO) / 2.0);
        assert!((mid - 0.5).abs() < 1e-5);
        assert!(hand_back(HAND_BACK_FROM + 10.0) < 0.05, "eased in");
    }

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
    fn full_detail_is_shed_under_load_and_given_back_when_calm() {
        let mut s = Shed::default();
        assert_eq!(s.step(0.3, 5, 0.016), 5, "the setting's at first");
        // Over: one a frame.
        assert_eq!(s.step(0.9, 5, 0.016), 4);
        assert_eq!(s.step(0.9, 5, 0.016), 3);
        assert!(s.shedding(5));
        // Between: held.
        assert_eq!(s.step(0.6, 5, 0.016), 3);
        // Calm: one back each CALM seconds.
        let mut cap = 3;
        for _ in 0..64 {
            cap = s.step(0.2, 5, 0.016);
        }
        assert_eq!(cap, 4);
        for _ in 0..200 {
            cap = s.step(0.2, 5, 0.016);
        }
        assert_eq!(cap, 5, "never past the setting");
        assert!(!s.shedding(5));
        // A lower setting is followed at once.
        assert_eq!(s.step(0.2, 2, 0.016), 2);
        // Never below none.
        for _ in 0..10 {
            s.step(2.0, 2, 0.016);
        }
        assert_eq!(s.step(2.0, 2, 0.016), 0);
    }

    #[test]
    fn a_fade_goes_from_the_old_pose_to_the_new() {
        assert_eq!(fade_weight(FADE), 1.0);
        assert_eq!(fade_weight(0.0), 0.0);
        assert!((fade_weight(FADE / 2.0) - 0.5).abs() < 1e-6);
    }
}
