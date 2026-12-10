// SPDX-License-Identifier: MIT OR Apache-2.0
//! The character simulation that gives the body its weight (overhaul doc §7):
//! the capsule's ground velocity follows the player's wish through a critically
//! damped spring, so speeding up, slowing down and turning take time; the body's
//! visible yaw trails the heading the same way; the body leans with the
//! simulated acceleration; and the stance (standing, crouched) blends over a
//! moment instead of switching in one frame.
//!
//! The springs are the textbook critically damped spring-damper written out in
//! closed form (exact for any time step): a value `x` with velocity `v` pulled
//! towards a goal, reaching half the way in `halflife` seconds [documented:
//! the critically damped oscillator, x(t) = (j0 + j1·t)·e^(−y·t); the half-life
//! parameterisation is our choice of units].

use crate::math::{v3, Q, V3};

/// Seconds for the ground velocity to close half its gap to the wanted one.
pub const MOVE_HALFLIFE: f32 = 0.17;
/// Seconds for the visible body yaw to close half its gap to the heading.
pub const YAW_HALFLIFE: f32 = 0.09;
/// Seconds for the lean to close half its gap to what the acceleration asks.
pub const LEAN_HALFLIFE: f32 = 0.12;
/// Seconds a stance change takes, end to end.
pub const STANCE_SECONDS: f32 = 0.35;
/// Share of the balancing angle (atan(a/g)) the body actually leans, and the
/// largest lean, degrees, forward/back and to the side.
pub const LEAN_SHARE: f32 = 0.35;
pub const MAX_LEAN_PITCH: f32 = 11.0;
pub const MAX_LEAN_ROLL: f32 = 13.0;
/// Gravity, metres a second squared.
const G: f32 = 9.81;

/// `y` (half the damping) of the spring for a half-life: the usual
/// approximation, damping = 4·ln 2 / h (closer than exact; the test allows it).
fn spring_y(halflife: f32) -> f32 {
    (4.0 * std::f32::consts::LN_2) / halflife.max(1e-4) / 2.0
}

/// One critically damped spring step: `x` and its velocity `v` towards `goal`.
pub fn spring(x: &mut f32, v: &mut f32, goal: f32, halflife: f32, dt: f32) {
    let y = spring_y(halflife);
    let j0 = *x - goal;
    let j1 = *v + j0 * y;
    let e = (-y * dt).exp();
    *x = e * (j0 + j1 * dt) + goal;
    *v = e * (*v - j1 * y * dt);
}

/// One step of a velocity spring: velocity `v` with acceleration `a` towards
/// `goal`; returns the distance covered in the step (exact, not v·dt).
pub fn velocity_spring(v: &mut f32, a: &mut f32, goal: f32, halflife: f32, dt: f32) -> f32 {
    let y = spring_y(halflife);
    let j0 = *v - goal;
    let j1 = *a + j0 * y;
    let e = (-y * dt).exp();
    let moved = e * ((-j1) / (y * y) + (-j0 - j1 * dt) / y) + j1 / (y * y) + j0 / y + goal * dt;
    *v = e * (j0 + j1 * dt) + goal;
    *a = e * (*a - j1 * y * dt);
    moved
}

/// Wraps radians into (−π, π].
pub fn wrap(a: f32) -> f32 {
    use std::f32::consts::{PI, TAU};
    let a = (a + PI).rem_euclid(TAU) - PI;
    if a <= -PI {
        a + TAU
    } else {
        a
    }
}

/// Carried between frames (part of the actor's state blob).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Sim {
    /// Ground velocity and acceleration (world, game units).
    pub vel: [f32; 2],
    pub acc: [f32; 2],
    /// Visible body yaw (radians, game heading) and its rate.
    pub yaw: f32,
    pub yaw_rate: f32,
    /// Lean, degrees: forward (+) / back, and right (+) / left, with rates.
    pub lean: [f32; 2],
    pub lean_rate: [f32; 2],
    /// 0 standing, 1 crouched.
    pub crouch: f32,
    /// The yaw has been set once (a new state starts at the heading).
    pub started: bool,
}

impl Sim {
    pub const BYTES: usize = 48;

    pub fn to_bytes(&self) -> Vec<u8> {
        [
            self.vel[0],
            self.vel[1],
            self.acc[0],
            self.acc[1],
            self.yaw,
            self.yaw_rate,
            self.lean[0],
            self.lean[1],
            self.lean_rate[0],
            self.lean_rate[1],
            self.crouch,
            if self.started { 1.0 } else { 0.0 },
        ]
        .iter()
        .flat_map(|v| v.to_le_bytes())
        .collect()
    }

    pub fn from_bytes(b: &[u8]) -> Sim {
        let f = |i: usize| {
            b.get(i * 4..i * 4 + 4)
                .map_or(0.0, |s| f32::from_le_bytes(s.try_into().unwrap()))
        };
        let v: Vec<f32> = (0..12).map(f).collect();
        if v.iter().any(|x| !x.is_finite()) {
            return Sim::default();
        }
        Sim {
            vel: [v[0], v[1]],
            acc: [v[2], v[3]],
            yaw: v[4],
            yaw_rate: v[5],
            lean: [v[6], v[7]],
            lean_rate: [v[8], v[9]],
            crouch: v[10].clamp(0.0, 1.0),
            started: v[11] > 0.5,
        }
    }

    /// Snaps to the game's own state (first person, in the air, the game's pose).
    pub fn hold(&mut self, wanted: [f32; 2], heading: f32, crouched: bool) {
        *self = Sim {
            vel: wanted,
            yaw: heading,
            crouch: if crouched { 1.0 } else { 0.0 },
            started: true,
            ..Sim::default()
        };
    }

    /// Advances by `dt` towards the `wanted` ground velocity (world, game units
    /// a second), the `heading` (radians) and the stance; `scale` is game units
    /// a metre. Returns the capsule's displacement for the step.
    pub fn step(
        &mut self,
        dt: f32,
        wanted: [f32; 2],
        heading: f32,
        crouched: bool,
        scale: f32,
    ) -> [f32; 2] {
        let dt = dt.clamp(0.0, 0.25);
        if !self.started {
            self.hold(wanted, heading, crouched);
        }
        let mut moved = [0.0; 2];
        for (i, m) in moved.iter_mut().enumerate() {
            *m = velocity_spring(
                &mut self.vel[i],
                &mut self.acc[i],
                wanted[i],
                MOVE_HALFLIFE,
                dt,
            );
        }
        // The yaw follows the heading the short way round.
        let goal = self.yaw + wrap(heading - self.yaw);
        spring(&mut self.yaw, &mut self.yaw_rate, goal, YAW_HALFLIFE, dt);
        self.yaw = wrap(self.yaw);

        // Lean into the acceleration, in the body's frame.
        let [right, forward] = self.to_body(self.acc);
        let lean = |a: f32, max: f32| {
            { ((a / scale.max(1e-3)) / G).atan().to_degrees() * LEAN_SHARE }.clamp(-max, max)
        };
        let goals = [lean(forward, MAX_LEAN_PITCH), lean(right, MAX_LEAN_ROLL)];
        for i in 0..2 {
            spring(
                &mut self.lean[i],
                &mut self.lean_rate[i],
                goals[i],
                LEAN_HALFLIFE,
                dt,
            );
        }

        let step = dt / STANCE_SECONDS;
        let goal = if crouched { 1.0 } else { 0.0 };
        self.crouch += (goal - self.crouch).clamp(-step, step);
        moved
    }

    /// Where the simulation will be `t` seconds on if the wish stays as it is:
    /// the capsule's displacement (world, game units) and the yaw (radians).
    pub fn predict(&self, wanted: [f32; 2], heading: f32, t: f32) -> ([f32; 2], f32) {
        let mut moved = [0.0; 2];
        for (i, m) in moved.iter_mut().enumerate() {
            let (mut v, mut a) = (self.vel[i], self.acc[i]);
            *m = velocity_spring(&mut v, &mut a, wanted[i], MOVE_HALFLIFE, t);
        }
        let (mut yaw, mut rate) = (self.yaw, self.yaw_rate);
        let goal = yaw + wrap(heading - yaw);
        spring(&mut yaw, &mut rate, goal, YAW_HALFLIFE, t);
        (moved, wrap(yaw))
    }

    /// A world ground vector in the visible body's frame: (right, forward).
    pub fn to_body(&self, w: [f32; 2]) -> [f32; 2] {
        let (s, c) = self.yaw.sin_cos();
        [w[0] * c - w[1] * s, w[0] * s + w[1] * c]
    }

    /// The stance blend eased (smoothstep): the crouched graph's weight.
    pub fn crouch_weight(&self) -> f32 {
        let t = self.crouch.clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    }

    /// The lean as a turn in the canonical frame (+X right, +Y forward, +Z up).
    pub fn lean_q(&self) -> Q {
        let pitch = Q::from_axis_angle(v3(1.0, 0.0, 0.0), -self.lean[0].to_radians());
        let roll = Q::from_axis_angle(v3(0.0, 1.0, 0.0), self.lean[1].to_radians());
        roll * pitch
    }

    /// Ground speed, game units a second.
    pub fn speed(&self) -> f32 {
        V3 {
            x: self.vel[0],
            y: self.vel[1],
            z: 0.0,
        }
        .length()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_spring_closes_half_the_gap_in_about_its_halflife() {
        let (mut x, mut v) = (0.0, 0.0);
        let mut t: f32 = 0.0;
        while x < 0.5 {
            spring(&mut x, &mut v, 1.0, 0.2, 1.0 / 120.0);
            t += 1.0 / 120.0;
        }
        assert!((t - 0.2).abs() < 0.06, "{t}");
        for _ in 0..600 {
            spring(&mut x, &mut v, 1.0, 0.2, 1.0 / 60.0);
        }
        assert!((x - 1.0).abs() < 1e-4 && v.abs() < 1e-3);
    }

    #[test]
    fn the_velocity_spring_moves_what_its_velocity_integrates_to() {
        let (mut v, mut a) = (0.0, 0.0);
        let (mut moved, mut sum) = (0.0, 0.0);
        let dt = 1.0 / 1000.0;
        for _ in 0..1000 {
            let before = v;
            moved += velocity_spring(&mut v, &mut a, 300.0, MOVE_HALFLIFE, dt);
            sum += (before + v) * 0.5 * dt;
        }
        assert!((moved - sum).abs() < 0.5, "{moved} {sum}");
        // A frame step gives the same distance as many small ones.
        let (mut v2, mut a2) = (0.0, 0.0);
        let big: f32 = (0..30)
            .map(|_| velocity_spring(&mut v2, &mut a2, 300.0, MOVE_HALFLIFE, 1.0 / 30.0))
            .sum();
        assert!((big - moved).abs() < 0.5, "{big} {moved}");
        assert!((v - 300.0).abs() < 3.0);
    }

    #[test]
    fn speeding_up_takes_time_and_leans_forward() {
        let mut sim = Sim::default();
        sim.step(1.0 / 60.0, [0.0, 0.0], 0.0, false, 70.0);
        // Heading 0 is north (+Y): run north.
        for _ in 0..6 {
            sim.step(1.0 / 60.0, [0.0, 400.0], 0.0, false, 70.0);
        }
        assert!(sim.speed() < 200.0, "{}", sim.speed());
        assert!(sim.lean[0] > 1.0, "{:?}", sim.lean);
        for _ in 0..120 {
            sim.step(1.0 / 60.0, [0.0, 400.0], 0.0, false, 70.0);
        }
        assert!((sim.speed() - 400.0).abs() < 2.0);
        assert!(sim.lean[0].abs() < 0.5, "{:?}", sim.lean);
        // Braking leans back.
        for _ in 0..6 {
            sim.step(1.0 / 60.0, [0.0, 0.0], 0.0, false, 70.0);
        }
        assert!(sim.lean[0] < -1.0, "{:?}", sim.lean);
    }

    #[test]
    fn a_sharp_turn_leans_into_the_turn_and_the_body_trails_the_heading() {
        let mut sim = Sim::default();
        for _ in 0..120 {
            sim.step(1.0 / 60.0, [0.0, 400.0], 0.0, false, 70.0);
        }
        // Turn right (clockwise) by 90 degrees at once: east is +X.
        let east = std::f32::consts::FRAC_PI_2;
        sim.step(1.0 / 60.0, [400.0, 0.0], east, false, 70.0);
        assert!(sim.yaw > 0.0 && sim.yaw < 0.3, "{}", sim.yaw);
        for _ in 0..8 {
            sim.step(1.0 / 60.0, [400.0, 0.0], east, false, 70.0);
        }
        assert!(
            sim.lean[1] > 1.0,
            "lean right into the turn: {:?}",
            sim.lean
        );
        assert!(sim.lean[1] <= MAX_LEAN_ROLL && sim.lean[0].abs() <= MAX_LEAN_PITCH);
        for _ in 0..120 {
            sim.step(1.0 / 60.0, [400.0, 0.0], east, false, 70.0);
        }
        assert!((sim.yaw - east).abs() < 1e-2);
    }

    #[test]
    fn a_prediction_is_where_the_steps_get_to() {
        let mut sim = Sim::default();
        sim.step(1.0 / 60.0, [0.0, 0.0], 0.0, false, 70.0);
        sim.step(1.0 / 60.0, [0.0, 300.0], 1.0, false, 70.0);
        let (ahead, yaw) = sim.predict([0.0, 300.0], 1.0, 0.5);
        let mut walked = sim;
        let mut sum = [0.0f32; 2];
        for _ in 0..30 {
            let m = walked.step(1.0 / 60.0, [0.0, 300.0], 1.0, false, 70.0);
            sum = [sum[0] + m[0], sum[1] + m[1]];
        }
        assert!(
            (sum[1] - ahead[1]).abs() < 0.5 && sum[0].abs() < 1e-3,
            "{sum:?} {ahead:?}"
        );
        assert!((walked.yaw - yaw).abs() < 1e-3);
    }

    #[test]
    fn the_yaw_goes_the_short_way_round() {
        let mut sim = Sim::default();
        sim.step(1.0 / 60.0, [0.0; 2], 3.0, false, 70.0);
        sim.step(1.0 / 60.0, [0.0; 2], -3.0, false, 70.0);
        assert!(sim.yaw > 2.9 || sim.yaw < -3.0, "{}", sim.yaw);
    }

    #[test]
    fn crouching_blends_over_the_stance_time() {
        let mut sim = Sim::default();
        sim.step(1.0 / 60.0, [0.0; 2], 0.0, false, 70.0);
        let mut frames = 0;
        while sim.crouch < 1.0 {
            sim.step(1.0 / 60.0, [0.0; 2], 0.0, true, 70.0);
            frames += 1;
            assert!(frames < 100);
        }
        assert!(
            (frames as f32 / 60.0 - STANCE_SECONDS).abs() < 0.03,
            "{frames}"
        );
        assert!(sim.crouch_weight() == 1.0);
    }

    #[test]
    fn the_state_survives_its_blob_and_rejects_garbage() {
        let mut sim = Sim::default();
        for _ in 0..10 {
            sim.step(1.0 / 60.0, [100.0, 50.0], 1.0, true, 70.0);
        }
        assert_eq!(Sim::from_bytes(&sim.to_bytes()), sim);
        assert_eq!(sim.to_bytes().len(), Sim::BYTES);
        assert_eq!(Sim::from_bytes(&[0xff; Sim::BYTES]), Sim::default());
    }
}
