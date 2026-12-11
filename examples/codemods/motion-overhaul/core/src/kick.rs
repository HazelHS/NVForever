// SPDX-License-Identifier: MIT OR Apache-2.0
//! Additive kicks: a shot's recoil (and later a hit's flinch) as a damped
//! spring on the upper body's pitch and yaw, laid on top of the pose
//! (anim-overhaul-mod.md §8, layer 4) [design].
//!
//! A kick sets the spring moving so that it peaks at the asked angle and
//! settles back, the same at any frame rate.

/// The spring's natural frequency (radians per second) and damping ratio: a
/// peak about 0.05 s after the kick, back within about 0.3 s [design; values
/// chosen by eye].
pub const OMEGA: f32 = 28.0;
pub const ZETA: f32 = 0.55;

/// The most a pile of kicks may show (radians), so a fast automatic does not
/// bend the body over.
pub const MOST: f32 = 0.35;

/// A kick spring on two angles: pitch (up, the muzzle rising and the body
/// tipping back) and yaw (to the left).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Kick {
    pub angle: [f32; 2],
    velocity: [f32; 2],
}

/// The peak a unit starting speed reaches.
fn peak_per_speed() -> f32 {
    let wd = OMEGA * (1.0 - ZETA * ZETA).sqrt();
    let t = (wd / (ZETA * OMEGA)).atan() / wd;
    (-ZETA * OMEGA * t).exp() * (wd * t).sin() / wd
}

impl Kick {
    /// A kick peaking at `pitch` and `yaw` (radians) from rest.
    pub fn hit(&mut self, pitch: f32, yaw: f32) {
        let g = peak_per_speed();
        self.velocity[0] += pitch / g;
        self.velocity[1] += yaw / g;
    }

    /// Steps the spring by `dt`, by its exact solution, so any frame rate agrees.
    pub fn step(&mut self, dt: f32) {
        let dt = dt.clamp(0.0, 0.25);
        let wd = OMEGA * (1.0 - ZETA * ZETA).sqrt();
        let e = (-ZETA * OMEGA * dt).exp();
        let (s, c) = (wd * dt).sin_cos();
        for i in 0..2 {
            let (x, v) = (self.angle[i], self.velocity[i]);
            let b = (v + ZETA * OMEGA * x) / wd;
            self.angle[i] = e * (x * c + b * s);
            self.velocity[i] = e * (v * c + (-ZETA * OMEGA * b - wd * x) * s);
            if self.angle[i].abs() > MOST {
                self.angle[i] = self.angle[i].clamp(-MOST, MOST);
                self.velocity[i] = 0.0;
            }
        }
    }

    /// Settled: nothing to show.
    pub fn still(&self) -> bool {
        self.angle.iter().chain(&self.velocity).all(|v| v.abs() < 1e-4)
    }
}

/// A shot's kick by the vanilla weapon type (animation.md §9.1 prefixes):
/// how far the upper body tips back (radians) [design; values by eye].
/// None for melee and unarmed, whose attacks are not shots.
pub fn recoil(weapon_type: &str) -> Option<f32> {
    let degrees = match weapon_type {
        "1hp" => 2.5,
        "2ha" => 2.0,
        "2hr" => 4.5,
        "2hh" => 3.0,
        "2hl" => 6.0,
        "1gt" => 0.0,
        _ => return None,
    };
    Some(f32::to_radians(degrees))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(fps: f32, seconds: f32, k: &mut Kick) -> f32 {
        let mut most: f32 = 0.0;
        let mut t = 0.0;
        while t < seconds {
            k.step(1.0 / fps);
            most = most.max(k.angle[0]);
            t += 1.0 / fps;
        }
        most
    }

    #[test]
    fn a_kick_peaks_at_its_angle_and_settles() {
        let mut k = Kick::default();
        k.hit(0.08, 0.0);
        let peak = run(240.0, 0.6, &mut k);
        assert!((peak - 0.08).abs() < 0.004, "{peak}");
        assert!(k.angle[0].abs() < 0.002, "settled: {:?}", k.angle);
    }

    #[test]
    fn any_frame_rate_shows_the_same_kick() {
        let (mut a, mut b) = (Kick::default(), Kick::default());
        a.hit(0.08, 0.02);
        b.hit(0.08, 0.02);
        run(30.0, 0.1, &mut a);
        run(144.0, 0.1, &mut b);
        assert!((a.angle[0] - b.angle[0]).abs() < 0.005, "{:?} {:?}", a, b);
    }

    #[test]
    fn kicks_pile_up_no_further_than_the_most() {
        let mut k = Kick::default();
        for _ in 0..40 {
            k.hit(0.1, 0.0);
            k.step(1.0 / 60.0);
        }
        assert!(k.angle[0] <= MOST + 1e-6, "{:?}", k.angle);
    }

    #[test]
    fn melee_and_unarmed_have_no_recoil() {
        assert!(recoil("h2h").is_none() && recoil("1hm").is_none() && recoil("2hm").is_none());
        assert!(recoil("2hr").unwrap() > recoil("2ha").unwrap());
    }
}
