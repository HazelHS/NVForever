// SPDX-License-Identifier: MIT OR Apache-2.0
//! The pace a stick's push asks for: the walk's pace grows with the push up to
//! `walk_at`, then eases on to the full push's (a run) by `run_at`, so pushing
//! the stick further speeds the body up smoothly instead of switching from a
//! walk to a run at one point, as the game's own movement does [design: the
//! analog locomotion of GASP-style samples; the mod's settings, config.toml].

/// The curve's settings (config.toml).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Curve {
    /// The push at which the walk reaches its full pace.
    pub walk_at: f32,
    /// The push from which the pace is the full push's.
    pub run_at: f32,
    /// The slowest pace a small push asks for, as a share of the walk's.
    pub least: f32,
}

impl Default for Curve {
    fn default() -> Self {
        // The owner's settings from play, 2026-12-13 (before: 0.45, 0.95, 0.35).
        Curve {
            walk_at: 0.5,
            run_at: 0.9,
            least: 0.4,
        }
    }
}

impl Curve {
    /// The settings made safe: shares within 0–1, `run_at` past `walk_at`.
    pub fn checked(self) -> Curve {
        let finite = |v: f32, d: f32| if v.is_finite() { v } else { d };
        let d = Curve::default();
        let walk_at = finite(self.walk_at, d.walk_at).clamp(0.05, 0.95);
        Curve {
            walk_at,
            run_at: finite(self.run_at, d.run_at).clamp(walk_at + 0.05, 1.0),
            least: finite(self.least, d.least).clamp(0.0, 1.0),
        }
    }

    /// The ground speed for a `push` (0–1), given the walk's speed and the full
    /// push's (the same when the player walks by choice).
    pub fn pace(self, push: f32, walk: f32, full: f32) -> f32 {
        let c = self.checked();
        let push = push.clamp(0.0, 1.0);
        let walking = walk * (c.least + (1.0 - c.least) * (push / c.walk_at).min(1.0));
        let t = ((push - c.walk_at) / (c.run_at - c.walk_at)).clamp(0.0, 1.0);
        let ease = t * t * (3.0 - 2.0 * t);
        walking + (full - walk).max(0.0) * ease
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pace_grows_smoothly_from_a_creep_to_a_run() {
        let c = Curve::default();
        let paces: Vec<f32> = (0..=20)
            .map(|i| c.pace(i as f32 * 0.05, 87.0, 344.0))
            .collect();
        assert!(paces.windows(2).all(|w| w[1] >= w[0] - 1e-3), "{paces:?}");
        assert!((c.pace(0.5, 87.0, 344.0) - 87.0).abs() < 1e-3);
        assert!((c.pace(1.0, 87.0, 344.0) - 344.0).abs() < 1e-3);
        assert!((c.pace(0.0, 87.0, 344.0) - 87.0 * 0.4).abs() < 1e-3);
        let most = paces.windows(2).map(|w| w[1] - w[0]).fold(0.0, f32::max);
        assert!(most < 60.0, "no jump between walk and run: {paces:?}");
    }

    #[test]
    fn a_chosen_walk_stays_a_walk_and_bad_settings_are_mended() {
        let c = Curve::default();
        assert!((c.pace(1.0, 87.0, 87.0) - 87.0).abs() < 1e-3);
        let odd = Curve {
            walk_at: 0.9,
            run_at: 0.2,
            least: f32::NAN,
        }
        .checked();
        assert!(odd.run_at > odd.walk_at && odd.least == Curve::default().least);
    }
}
