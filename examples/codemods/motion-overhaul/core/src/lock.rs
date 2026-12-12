// SPDX-License-Identifier: MIT OR Apache-2.0
//! Foot locking (docs/codemods/anim-overhaul-mod.md §4.2 step 6, done at run
//! time): a foot the clip plants stays where it landed while the body moves
//! over it, so the gap between the clip's own travel and the capsule's (play
//! rate, blends, the simulation's turn) does not show as sliding. A foot is
//! held when the clip's ankle almost stops in the world, and let go when the
//! clip lifts it (it moves fast again) or the leg would have to reach too far
//! from where the clip has it; the hold eases in and out. Only the ground
//! plane is held: the height stays the clip's and the ground IK's. [design:
//! our own, after the common practice of locking planted feet]

use crate::math::V3;

/// Below this ground speed (units/s) the clip's ankle counts as planted: a
/// planted foot of the GASPALS clips slides 8 cm/s in the median and a few
/// tens of cm/s at worst (motion-bake validation, 2026-12-12) [design].
pub const LOCK_SPEED: f32 = 30.0;
/// Above this ground or vertical speed (units/s) the clip is lifting it.
pub const UNLOCK_SPEED: f32 = 60.0;
/// The furthest the held foot may lie from the clip's (units, about 13 cm).
pub const LOCK_REACH: f32 = 10.0;
/// Seconds the hold takes to ease in and out.
pub const LOCK_IN: f32 = 0.08;
pub const LOCK_OUT: f32 = 0.15;
/// Seconds the ankle's speeds are averaged over: an NPC's capsule moves in the
/// physics' steps, not every drawn frame, so a still foot's speed jumps from
/// frame to frame [observed: NPCs' holds of 0.06 to 0.13 s on average
/// unsmoothed, crowd smoke 2026-12-12].
pub const LOCK_SMOOTH: f32 = 0.05;

/// One foot's lock.
#[derive(Clone, Copy, Debug, Default)]
pub struct FootLock {
    /// Where the foot is held (world), while held or easing out.
    held: Option<V3>,
    locked: bool,
    weight: f32,
    /// The clip's ankle last frame (world), and its smoothed ground and
    /// vertical speeds.
    prev: Option<V3>,
    speed: f32,
    rise: f32,
    /// This hold: seconds, and the most the held foot lay from the clip's.
    time: f32,
    most: f32,
}

/// A hold let go: how long it held and the most it lay from the clip's foot.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Released {
    pub secs: f32,
    pub most: f32,
}

fn flat(a: V3, b: V3) -> f32 {
    (a.x - b.x).hypot(a.y - b.y)
}

impl FootLock {
    /// A frame: `ankle` where the clip puts the ankle (world). Returns where
    /// to put it (the clip's height, the held place on the ground plane as far
    /// as the hold weighs) and a hold let go this frame.
    pub fn step(&mut self, ankle: V3, dt: f32) -> (V3, Option<Released>) {
        let dt = dt.max(1e-4);
        let (now, now_rise) = self.prev.map_or((0.0, 0.0), |p| (flat(ankle, p) / dt, (ankle.z - p.z).abs() / dt));
        let k = dt / (LOCK_SMOOTH + dt);
        self.speed += (now - self.speed) * k;
        self.rise += (now_rise - self.rise) * k;
        let (speed, rise) = (self.speed, self.rise);
        self.prev = Some(ankle);
        let mut released = None;
        if let Some(h) = self.held {
            let off = flat(ankle, h);
            if self.locked {
                self.time += dt;
                if speed > UNLOCK_SPEED || rise > UNLOCK_SPEED || off > LOCK_REACH {
                    self.locked = false;
                    released = Some(Released { secs: self.time, most: self.most });
                } else {
                    self.most = self.most.max(off);
                }
            }
        }
        if !self.locked && self.weight <= 0.0 {
            self.held = None;
            if speed < LOCK_SPEED && rise < LOCK_SPEED {
                *self = FootLock { held: Some(ankle), locked: true, time: 0.0, most: 0.0, ..*self };
            }
        }
        let rate = if self.locked { dt / LOCK_IN } else { -dt / LOCK_OUT };
        self.weight = (self.weight + rate).clamp(0.0, 1.0);
        let at = match self.held {
            Some(h) => V3 { x: ankle.x + (h.x - ankle.x) * self.weight, y: ankle.y + (h.y - ankle.y) * self.weight, z: ankle.z },
            None => ankle,
        };
        (at, released)
    }

    /// Whether the hold moves the foot at all this frame.
    pub fn holds(&self) -> bool {
        self.held.is_some() && self.weight > 0.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::math::v3;

    const DT: f32 = 1.0 / 60.0;

    #[test]
    fn a_planted_foot_that_slides_is_held_where_it_landed() {
        let mut lock = FootLock::default();
        // The clip's planted ankle drifts 20 units/s (a play-rate mismatch).
        let mut at = v3(0.0, 0.0, 7.0);
        let mut put = at;
        for _ in 0..30 {
            at = at + v3(20.0 * DT, 0.0, 0.0);
            put = lock.step(at, DT).0;
        }
        assert!(lock.holds());
        // Half a second on: the clip's ankle is 10 units on, the held one near
        // where it landed, at the clip's height.
        assert!(put.x < 1.0 && (put.z - 7.0).abs() < 1e-5, "{put:?}");
    }

    #[test]
    fn a_lifted_foot_is_let_go_and_eases_back_to_the_clip() {
        let mut lock = FootLock::default();
        let start = v3(0.0, 0.0, 7.0);
        for _ in 0..20 {
            lock.step(start, DT);
        }
        assert!(lock.holds());
        // The clip lifts the foot forward at 200 units/s.
        let mut at = start;
        let mut released = None;
        let mut put = at;
        for _ in 0..30 {
            at = at + v3(0.0, 200.0 * DT, 1.0);
            let (p, r) = lock.step(at, DT);
            put = p;
            released = released.or(r);
        }
        let r = released.expect("let go");
        assert!(r.secs > 0.3 && r.most < LOCK_REACH, "{r:?}");
        // Eased out: the foot is the clip's again.
        assert!(flat(put, at) < 1e-3 && !lock.holds());
    }

    #[test]
    fn a_still_foot_on_a_stepping_capsule_stays_held() {
        // The capsule moves in physics steps: every third frame the ankle
        // jumps 1.5 units, the others it stays; 30 units/s on average, a
        // planted foot sliding with the body. The hold must not break.
        let mut lock = FootLock::default();
        let mut at = v3(0.0, 0.0, 7.0);
        let mut released = None;
        for f in 0..20 {
            if f % 3 == 2 {
                at = at + v3(0.5, 0.0, 0.0);
            }
            released = released.or(lock.step(at, DT).1);
        }
        assert!(released.is_none() && lock.holds());
    }

    #[test]
    fn a_leg_that_would_reach_too_far_lets_go() {
        let mut lock = FootLock::default();
        let mut at = v3(0.0, 0.0, 7.0);
        let mut released = None;
        // A slow drift under the lock speed, on and on: past the reach it goes.
        for _ in 0..120 {
            at = at + v3(25.0 * DT, 0.0, 0.0);
            released = released.or(lock.step(at, DT).1);
        }
        let r = released.expect("let go past the reach");
        assert!(r.most > LOCK_REACH - 1.0 && r.most <= LOCK_REACH, "{r:?}");
    }
}
