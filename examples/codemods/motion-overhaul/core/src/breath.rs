// SPDX-License-Identifier: MIT OR Apache-2.0
//! Breathing (layer 4's additive; docs/codemods/anim-overhaul-mod.md §8):
//! GASP's `M_Additive_Stand_Breath` laid on the standing pose, deeper and
//! faster the harder the body has worked, as a body breathes hard after a
//! sprint and slowly at rest.

/// How hard the body has worked, 0 at rest to 1 out of breath: it climbs
/// toward what the pace asks and falls back at rest.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Breath {
    pub exertion: f32,
    /// Where in the breath's cycle the body is (seconds of the clip).
    pub phase: f32,
}

/// Exertion a pace asks for: a sprint all of it, a run some [design; by eye].
pub const SPRINT_EXERTION: f32 = 1.0;
pub const RUN_EXERTION: f32 = 0.5;
/// Ground speed (units/s) from which a pace counts as a run.
pub const RUN_FROM: f32 = 250.0;
/// Seconds a sprint takes from rest to out of breath, and the half-life of
/// catching it back [design; by eye].
pub const CLIMB_SECONDS: f32 = 6.0;
pub const CATCH_HALFLIFE: f32 = 6.0;
/// The breath's depth and its cycle's pace at rest (the clip's own, 1.57 s,
/// is a hard breath) against out of breath [design; by eye].
pub const REST_DEPTH: f32 = 0.35;
pub const REST_RATE: f32 = 0.5;
/// Ground speeds (units/s) over which the breathing fades out: moving, the
/// clips' own breathing shows.
pub const FADE_FROM: f32 = 50.0;
pub const FADE_TO: f32 = 200.0;

impl Breath {
    /// A frame: exertion toward what the pace asks, the cycle on at its
    /// pace. Gives the breath's depth (0 to 1) for this frame at `speed`.
    pub fn step(&mut self, dt: f32, speed: f32, sprint: bool, length: f32) -> f32 {
        let dt = dt.clamp(0.0, 0.25);
        let asked = if sprint {
            SPRINT_EXERTION
        } else if speed >= RUN_FROM {
            RUN_EXERTION
        } else {
            0.0
        };
        if asked > self.exertion {
            self.exertion = (self.exertion + dt / CLIMB_SECONDS).min(asked);
        } else {
            let k = (-dt * std::f32::consts::LN_2 / CATCH_HALFLIFE).exp();
            self.exertion = asked + (self.exertion - asked) * k;
        }
        let rate = REST_RATE + (1.0 - REST_RATE) * self.exertion;
        self.phase = (self.phase + dt * rate).rem_euclid(length.max(1e-3));
        let depth = REST_DEPTH + (1.0 - REST_DEPTH) * self.exertion;
        let still = 1.0 - ((speed - FADE_FROM) / (FADE_TO - FADE_FROM)).clamp(0.0, 1.0);
        depth * still
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sprint_leaves_the_body_out_of_breath_and_rest_brings_it_back() {
        let mut b = Breath::default();
        // At rest: a shallow, slow breath.
        let rest = b.step(1.0 / 30.0, 0.0, false, 1.57);
        assert!((rest - REST_DEPTH).abs() < 1e-3);
        // A sprint: out of breath after its climb (no breathing shown while
        // moving fast).
        for _ in 0..(30.0 * CLIMB_SECONDS) as usize + 5 {
            assert_eq!(b.step(1.0 / 30.0, 500.0, true, 1.57), 0.0);
        }
        assert!((b.exertion - 1.0).abs() < 1e-3);
        // Stopped: deep at once, half caught back after the half-life.
        assert!(b.step(1.0 / 30.0, 0.0, false, 1.57) > 0.95);
        for _ in 0..(30.0 * CATCH_HALFLIFE) as usize {
            b.step(1.0 / 30.0, 0.0, false, 1.57);
        }
        assert!((b.exertion - 0.5).abs() < 0.02, "{}", b.exertion);
    }

    #[test]
    fn the_cycle_runs_faster_out_of_breath() {
        let mut calm = Breath::default();
        let mut hard = Breath { exertion: 1.0, phase: 0.0 };
        calm.step(0.1, 0.0, false, 10.0);
        // `hard` asks for nothing either, so it starts to recover; its step
        // still runs at about the full rate.
        hard.step(0.1, 0.0, false, 10.0);
        assert!(hard.phase > calm.phase * 1.8);
    }
}
