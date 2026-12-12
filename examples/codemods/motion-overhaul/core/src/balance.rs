// SPDX-License-Identifier: MIT OR Apache-2.0
//! Balance (anim-overhaul-mod.md §9.3, as built §9.10): after a hit, the
//! rig's centre of mass (the engine's `physical-rig.center-of-mass`) is
//! watched against where the feet stand. Its capture point, where the body
//! must step to stop (the linear inverted pendulum's: the offset plus the
//! velocity times sqrt(height / g)), leaving the feet's reach takes a step;
//! leaving it again with the steps spent, or far past it, a fall [design;
//! the capture point is the textbook measure, its use here our own].

/// Units the capture point may lie off where it lay at the hit before the
/// body must step, as a share of the body's metre (`scale`, units a metre):
/// about a foot's half length [design; by eye].
pub const SUPPORT: f32 = 0.15;

/// Past this many times [`SUPPORT`] a step cannot catch it: it falls
/// [design; by eye].
pub const FALL_PAST: f32 = 4.0;

/// Steps a body may take within [`WATCH`] seconds before it falls, and how
/// long a hit's balance is watched [design: §9.3, "two or three failed
/// steps"].
pub const STEPS_MOST: usize = 2;
pub const WATCH: f32 = 1.5;

/// Gravity, metres a second squared.
pub const G: f32 = 9.81;

/// How much of each frame's measured speed of the offset the smoothed one
/// takes: the offset is the difference of two poses a frame apart, and its
/// frame-to-frame change jumps by tens of units a second with the frames'
/// timing [observed 2026-12-12, smoke flinch: the animated centre's speed
/// read 124 units/s for one frame of a still body] [design; by eye].
pub const SPEED_SHARE: f32 = 0.3;

/// An offset that moves more than this share of a metre in one frame is
/// no push but the body put somewhere new (its capsule given or taken back,
/// a carry's end): the physical bodies follow the pose a frame late. The
/// watch starts again from there [observed 2026-12-12, smoke stumble: 50
/// units at once as a stumble ended].
pub const JUMP: f32 = 0.25;

/// Seconds after a step ends before the balance is judged again: the clip
/// stops the feet while the body still moves [design; observed 2026-12-12,
/// smoke flinch: a second step at once, 33 units off, as the first ended].
pub const STEP_SETTLE: f32 = 0.3;

/// The capture point's offset from the feet (world x, y, units): the centre
/// of mass's `offset` from the feet plus its velocity (units a second,
/// relative to the feet) times sqrt(height / g), `height` the centre's above
/// the feet and `scale` units a metre.
pub fn capture(offset: [f32; 2], vel: [f32; 2], height: f32, scale: f32) -> [f32; 2] {
    let g = G * scale.max(1.0);
    let t = (height.max(0.0) / g).sqrt();
    [offset[0] + vel[0] * t, offset[1] + vel[1] * t]
}

/// What the body does about its balance.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    Holds,
    Steps,
    Falls,
}

/// A body's balance watched after a hit: where the capture point lay at the
/// hit (the pose's own lean is no loss), the seconds since, the steps taken.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Watch {
    pub rest: Option<[f32; 2]>,
    pub age: f32,
    pub steps: usize,
    /// The most the capture point lay off its rest (units), for the log.
    pub most: f32,
    /// Seconds left of a step's settling.
    pub settle: f32,
    /// The offset last frame and its smoothed speed (units a second).
    pub last: Option<[f32; 2]>,
    pub speed: [f32; 2],
    /// The way the last hit went (world x, y): a step goes that way. The
    /// offset measured is no guide to it: a reaction clip's knock-back moves
    /// the feet back under the body, the centre of mass then ahead of them
    /// [observed 2026-12-12, smoke balance: hit from the front, a step forward].
    pub way: Option<[f32; 2]>,
}

impl Watch {
    /// A frame: the centre of mass's `offset` from where the pose puts it
    /// (world x, y, units), its `height` over the feet, `scale` units a
    /// metre, `stepping` whether a step is still playing. The capture point is
    /// the offset led by its smoothed speed. A step under way is not judged
    /// (its clip moves the feet), and where it ends is the new rest. Returns
    /// the verdict and how far off the capture point lay.
    pub fn judge(&mut self, offset: [f32; 2], height: f32, scale: f32, stepping: bool, dt: f32) -> (Verdict, [f32; 2]) {
        if self.last.is_some_and(|l| (offset[0] - l[0]).hypot(offset[1] - l[1]) > JUMP * scale) {
            self.last = Some(offset);
            self.rest = None;
            self.speed = [0.0; 2];
            return (Verdict::Holds, [0.0; 2]);
        }
        if let (Some(l), true) = (self.last, dt > 0.0) {
            for i in 0..2 {
                let v = (offset[i] - l[i]) / dt;
                self.speed[i] += (v - self.speed[i]) * SPEED_SHARE;
            }
        }
        self.last = Some(offset);
        let capture = capture(offset, self.speed, height, scale);
        self.age += dt;
        if stepping {
            self.rest = None;
            self.settle = STEP_SETTLE;
            return (Verdict::Holds, [0.0; 2]);
        }
        if self.settle > 0.0 {
            self.settle -= dt;
            return (Verdict::Holds, [0.0; 2]);
        }
        let rest = *self.rest.get_or_insert(capture);
        let off = [capture[0] - rest[0], capture[1] - rest[1]];
        let len = off[0].hypot(off[1]);
        self.most = self.most.max(len);
        let support = SUPPORT * scale;
        let verdict = if len > support * FALL_PAST || (len > support && self.steps >= STEPS_MOST) {
            Verdict::Falls
        } else if len > support {
            self.steps += 1;
            Verdict::Steps
        } else {
            Verdict::Holds
        };
        (verdict, off)
    }

    /// A hit starts the step under way again from its own way (§9.7): that
    /// is a step too. Returns whether the steps were spent already, in which
    /// case the hit fells the body instead.
    pub fn restep(&mut self) -> bool {
        if self.steps >= STEPS_MOST {
            return true;
        }
        self.steps += 1;
        false
    }

    /// The watch is over: long enough with no step under way.
    pub fn over(&self, stepping: bool) -> bool {
        self.age >= WATCH && !stepping
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCALE: f32 = 70.0;

    #[test]
    fn the_capture_point_leads_the_centre_by_its_speed() {
        assert_eq!(capture([3.0, 0.0], [0.0; 2], 70.0, SCALE), [3.0, 0.0]);
        // A metre high, 1 m/s: sqrt(1 / 9.81) s ahead.
        let c = capture([0.0; 2], [SCALE, 0.0], SCALE, SCALE);
        assert!((c[0] - SCALE * (1.0f32 / G).sqrt()).abs() < 1e-3, "{c:?}");
    }

    #[test]
    fn hits_restarting_a_step_spend_the_steps_then_fell() {
        let mut w = Watch::default();
        assert!(!w.restep());
        assert!(!w.restep());
        assert_eq!(w.steps, STEPS_MOST);
        assert!(w.restep(), "a third push with the steps spent fells");
    }

    #[test]
    fn a_body_steps_when_its_capture_point_leaves_the_feet_and_falls_when_steps_run_out() {
        let support = SUPPORT * SCALE;
        // Height 0: the capture point is the offset itself.
        let at = |w: &mut Watch, x: f32, stepping: bool, dt: f32| w.judge([x, 5.0], 0.0, SCALE, stepping, dt).0;
        let mut w = Watch::default();
        assert_eq!(at(&mut w, 5.0, false, 0.02), Verdict::Holds, "the rest is where it lay");
        assert_eq!(at(&mut w, 5.0 + support * 0.5, false, 0.02), Verdict::Holds);
        assert_eq!(at(&mut w, 5.0 + support * 1.5, false, 0.02), Verdict::Steps);
        assert_eq!(at(&mut w, 5.0 + support * 1.6, true, 0.02), Verdict::Holds, "a step under way");
        assert_eq!(at(&mut w, 5.0 + support * 1.7, false, STEP_SETTLE * 0.5), Verdict::Holds, "settling");
        assert_eq!(at(&mut w, 5.0 + support * 1.8, false, STEP_SETTLE * 0.6), Verdict::Holds, "settling");
        let rest = 5.0 + support * 1.8;
        assert_eq!(at(&mut w, rest, false, 0.02), Verdict::Holds, "where the step ends is the new rest");
        assert_eq!(at(&mut w, rest + support * 1.5, false, 0.02), Verdict::Steps);
        assert_eq!(w.steps, STEPS_MOST);
        w.settle = 0.0;
        assert_eq!(at(&mut w, rest + support * 1.6, false, 0.02), Verdict::Falls, "the steps spent");
        // Off four times the support at once (a hard shove's speed): it falls,
        // no step first.
        let mut far = Watch { rest: Some([0.0; 2]), ..Watch::default() };
        assert_eq!(far.judge([0.0, support * FALL_PAST * 1.1], 0.0, SCALE, false, 0.02).0, Verdict::Falls);
        assert!(!far.over(false) && Watch { age: WATCH, ..Watch::default() }.over(false));
    }

    #[test]
    fn the_offsets_speed_is_smoothed_so_one_frames_jump_does_not_step() {
        let support = SUPPORT * SCALE;
        let mut w = Watch::default();
        w.judge([0.0; 2], SCALE, SCALE, false, 0.016);
        // One frame's jitter of the offset, half a unit and back (31 units/s
        // measured): no step.
        assert_eq!(w.judge([0.5, 0.0], SCALE, SCALE, false, 0.016).0, Verdict::Holds);
        assert_eq!(w.judge([0.0, 0.0], SCALE, SCALE, false, 0.016).0, Verdict::Holds);
        // A push that keeps the centre moving off at 60 units/s steps.
        let mut x = 0.0;
        let stepped = (0..30).any(|_| {
            x += 60.0 * 0.016;
            w.judge([x, 0.0], SCALE, SCALE, false, 0.016).0 == Verdict::Steps
        });
        assert!(stepped && x < support * 2.0, "stepped by {x}");
        // The body put somewhere new at once: no fall, the watch starts again.
        let mut moved = Watch::default();
        moved.judge([0.0; 2], SCALE, SCALE, false, 0.016);
        assert_eq!(moved.judge([JUMP * SCALE * 1.5, 0.0], SCALE, SCALE, false, 0.016).0, Verdict::Holds);
        assert_eq!(moved.judge([JUMP * SCALE * 1.5, 0.0], SCALE, SCALE, false, 0.016).0, Verdict::Holds);
        assert_eq!(moved.rest, Some([JUMP * SCALE * 1.5, 0.0]));
    }
}
