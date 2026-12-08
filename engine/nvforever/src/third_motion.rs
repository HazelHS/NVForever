//! Third-person body motion (NVF Features › Visual Only, `third-person-motion`, off by
//! default: owner 2026-12-07, #6536) [design; every constant an engineering choice, to be judged
//! by eye]. The player's third-person body and the camera behind it move with the player's
//! own motion, on top of the clips the body plays:
//!
//! - **Body lean** ([`ThirdMotionSettings::lean`]): the body tips toward where it is going,
//!   forward when running ahead, to the side when strafing, about 6° at a full run.
//! - **Movement lag** ([`ThirdMotionSettings::lag`]): the body trails a little behind its
//!   movement, and the camera trails a rise or a fall, so a jump or a drop lifts or lowers
//!   the view a moment late.
//! - **Diagonal body turn** ([`ThirdMotionSettings::diagonal`]): running forward at an
//!   angle, the hips turn toward the way the player goes and the upper body turns back,
//!   so it still faces where the player aims.
//! - **Turn sway** ([`ThirdMotionSettings::turn_sway`]): turning fast, the body swings a
//!   little behind the turn while the head stays on the view; less while aiming.
//! - **Third-person head bob** ([`ThirdMotionSettings::head_bob`]): each footstep dips the
//!   camera and lifts it again, more the faster the player goes.
//! - **Lower camera indoors** ([`ThirdMotionSettings::interior_drop`]): in an interior the
//!   camera sits lower (8 units by default, up to 16), easing down and up at the door.
//! - **Head follows the view** ([`ThirdMotionSettings::head_look`]): with the weapon away
//!   the head tilts up and down with the camera; with the weapon out the chest leads a
//!   fast look up or down instead.
//! - **Free-turning camera** ([`ThirdMotionInput::holstered_free`]): when the body already
//!   turns toward where it walks (Detached camera, weapon holstered), the diagonal turn
//!   and the body's lag are off.
//!
//! Everything runs only in third person with the main switch on; otherwise it all fades
//! out through one gain that ends at exactly nothing ([`GAIN_FLOOR`], as `view_sway.rs`
//! and `head_bob.rs` do), so switched off the pose is the clips' own, as before.
//! Every smoothed value follows its target by `1 - exp(-dt/tau)` a frame, exact for any
//! split of time into frames, so the motion is the same at any frame rate.
//!
//! Conventions [design]:
//! - `Player::heading` is a compass heading in radians, 0 north (+Y), π/2 east (+X), so it
//!   grows turning right (clockwise seen from above); `Player::pitch` is radians, positive
//!   looking up (`nvf_play::space::look_dir` is `(sin h cos p, cos h cos p, sin p)`).
//! - The body frame is x right, y ahead, z up; `player_body` turns it to the world by
//!   `Quat::from_rotation_z(-heading)` and multiplies [`ThirdMotionPose::root_rotation`]
//!   after that, as it does `sprint_view::lean` (whose forward lean is a negative turn about
//!   x: it tips the head toward +y).
//! - Every angle of [`ThirdMotionPose`] is right-handed about its body axis: a positive yaw
//!   about z turns left, a positive pitch about x tips the face up, a positive roll about y
//!   tips the head to the right. So a forward lean is a negative pitch, a turn to the right
//!   a negative yaw, and [`ThirdMotionPose::neck_pitch`] has `Player::pitch`'s sign.

use bevy::math::{Quat, Vec2, Vec3};
use std::f32::consts::{PI, TAU};

/// Game units per second in one motion unit: the player's run over 20, so a full run is
/// 20 motion units and leans the body about 6° at the default strength [design; the run is
/// `nvf_play::player::MoveSpeeds::OBSERVED`'s 344 units/s, observed in game].
pub const MOTION_UNIT: f32 = 344.0 / 20.0;
/// Fading out, below this share the motion is gone: the last of an exponential fade, at
/// most a few thousandths of a degree or a unit (as `view_sway::GAIN_FLOOR`).
pub const GAIN_FLOOR: f32 = 1e-3;
/// Seconds (time constant) the whole motion takes to fade in or out.
const FADE_SECONDS: f32 = 0.2;
/// Lean: degrees per motion unit forward and sideways, the velocity's smoothing (seconds)
/// and the most lean (degrees).
const LEAN_FORWARD: f32 = 0.3;
const LEAN_SIDE: f32 = 0.2;
const VELOCITY_SECONDS: f32 = 0.12;
const MAX_LEAN: f32 = 12.0;
/// Lag: units behind per motion unit forward and sideways, and the most (units).
const LAG_FORWARD: f32 = 0.6;
const LAG_SIDE: f32 = 0.4;
const MAX_LAG: f32 = 12.0;
/// The camera's vertical lag: units per motion unit of vertical speed, its smoothing
/// (seconds) and the most (units).
const LAG_VERTICAL: f32 = 0.2;
const VERTICAL_SECONDS: f32 = 0.18;
const MAX_VERTICAL_LAG: f32 = 10.0;
/// Diagonal turn: degrees per unit of sideways over half the forward speed, that ratio's
/// limit, the forward speed it needs (motion units) and its smoothing (seconds). The body's
/// lag comes and goes with the free-turning camera over the same time.
const DIAGONAL_STEP: f32 = 20.0;
const DIAGONAL_RATIO: f32 = 2.0;
const DIAGONAL_FROM: f32 = 1.0;
const DIAGONAL_SECONDS: f32 = 0.2;
/// Turn sway: degrees per degree/s of turn, the turn rate's smoothing (seconds), the share
/// while aiming and its smoothing (seconds), the most sway (degrees).
const SWAY_PER_RATE: f32 = 0.04;
const RATE_SECONDS: f32 = 0.125;
const AIMING_SWAY: f32 = 0.7;
const AIM_SECONDS: f32 = 0.2;
const MAX_SWAY: f32 = 15.0;
/// A frame whose heading or pitch changes faster than this (radians/s) is a jump (a
/// teleport, a snap of the view), not a turn: a rate, so the rule is the same at any frame
/// rate. 12π rad/s is 2160°/s, well above any mouse turn (whose sway `MAX_SWAY` caps
/// anyway) and well below a one-frame snap [design]. Placements reset the motion anyway
/// (`ThirdMotion::reset`).
const SNAP_RATE: f32 = 12.0 * PI;
/// Head bob: seconds from a footstep's dip to the rise, the bob's smoothing (seconds), its
/// size (units per motion unit of speed) and the most (units).
const BOB_RISE_AFTER: f32 = 0.2;
const BOB_SECONDS: f32 = 0.4;
const BOB_PER_SPEED: f32 = 0.1;
const MAX_BOB: f32 = 4.0;
/// Lower camera indoors: units at the slider's full part, and the smoothing (seconds).
const INTERIOR_DROP_FULL: f32 = 16.0;
const INTERIOR_SECONDS: f32 = 0.5;
/// Head follows the view: the weights' smoothing (seconds), the most head pitch (degrees),
/// degrees of lead per degree/s of pitch rate, the most chest lead (degrees).
const HEAD_SECONDS: f32 = 0.33;
const MAX_HEAD_PITCH: f32 = 45.0;
const LEAD_PER_RATE: f32 = 0.05;
const MAX_CHEST_LEAD: f32 = 10.0;

/// When the head follows the view's pitch.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum HeadLook {
    Off,
    #[default]
    Always,
    WhileMoving,
}

impl HeadLook {
    pub const ALL: [HeadLook; 3] = [HeadLook::Off, HeadLook::Always, HeadLook::WhileMoving];

    /// The settings page's label.
    pub fn name(self) -> &'static str {
        match self {
            HeadLook::Off => "Off",
            HeadLook::Always => "Always",
            HeadLook::WhileMoving => "While moving",
        }
    }

    /// The choice at `i` in [`HeadLook::ALL`]'s order; past the end the default.
    pub fn from_index(i: usize) -> HeadLook {
        HeadLook::ALL.get(i).copied().unwrap_or_default()
    }
}

/// The settings page's rows. A strength is a slider part `p` in 0–1 that multiplies its
/// effect by `2p` (0.5, the default, is 100%).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ThirdMotionSettings {
    pub on: bool,
    pub head_look: HeadLook,
    pub diagonal: bool,
    pub lean: f32,
    pub lag: f32,
    pub turn_sway: f32,
    pub head_bob: f32,
    /// 0–1 of [`INTERIOR_DROP_FULL`] units (0.5: 8 units).
    pub interior_drop: f32,
}

impl Default for ThirdMotionSettings {
    fn default() -> Self {
        ThirdMotionSettings { on: false, head_look: HeadLook::Always, diagonal: true, lean: 0.5, lag: 0.5, turn_sway: 0.5, head_bob: 0.5, interior_drop: 0.5 }
    }
}

/// What one frame's motion depends on.
#[derive(Clone, Copy, Debug, Default)]
pub struct ThirdMotionInput {
    pub dt: f32,
    /// Third-person view, body drawn, not in furniture, a dialogue close-up or an idle
    /// cutscene.
    pub active: bool,
    /// Planar velocity in the heading's frame, units/s: x right, y ahead.
    pub velocity: Vec2,
    /// Units/s, up positive.
    pub vertical_speed: f32,
    pub airborne: bool,
    /// `Player::heading` (module notes).
    pub heading: f32,
    /// `Player::pitch` (module notes).
    pub pitch: f32,
    pub aiming: bool,
    pub weapon_out: bool,
    /// Movement input held and speed above a small floor.
    pub moving: bool,
    pub interior: bool,
    /// The forward movement clip is playing (not a strafe run or a jump).
    pub diagonal_allowed: bool,
    /// Detached camera on and weapon holstered: the body already turns toward travel.
    pub holstered_free: bool,
    /// A player footstep landed since the last update.
    pub footstep: bool,
}

/// Body frame: x right, y ahead, z up (game space, before the heading turn). Angles are
/// in radians, right-handed about the named body axis.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ThirdMotionPose {
    /// Lean, diagonal yaw and turn sway, in the body frame.
    pub root_rotation: Quat,
    /// Lag, in the body frame, game units.
    pub root_offset: Vec3,
    /// `Bip01 Spine` about body up (the diagonal turn's counter-turn).
    pub spine_yaw: f32,
    /// `Bip01 Spine2` about body right.
    pub spine2_pitch: f32,
    /// `Bip01 Neck1` about body up.
    pub neck_yaw: f32,
    /// `Bip01 Neck1` about body right.
    pub neck_pitch: f32,
    /// Added to the third-person camera pivot's height, game units.
    pub pivot_z: f32,
}

impl ThirdMotionPose {
    pub const NONE: ThirdMotionPose = ThirdMotionPose { root_rotation: Quat::IDENTITY, root_offset: Vec3::ZERO, spine_yaw: 0.0, spine2_pitch: 0.0, neck_yaw: 0.0, neck_pitch: 0.0, pivot_z: 0.0 };

    pub fn is_none(&self) -> bool {
        *self == ThirdMotionPose::NONE
    }
}

/// The most of each effect shown, for the end-of-run summary line.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ThirdMotionPeaks {
    /// Frames the motion was active (gain above 0).
    pub frames: u32,
    /// Most lean (forward or sideways), degrees.
    pub lean_deg: f32,
    pub diagonal_deg: f32,
    pub turn_sway_deg: f32,
    /// Most `|root_offset|`, units.
    pub lag_units: f32,
    /// Most `|pivot_z|`, units.
    pub camera_units: f32,
    pub head_pitch_deg: f32,
    /// Footsteps that started a bob.
    pub bobs: u32,
}

/// The last update's effects, signed, after strength and gain (all 0 while nothing
/// shows), for the debug line.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ThirdMotionReadout {
    /// The lean ahead (positive) or back, degrees.
    pub lean_forward_deg: f32,
    /// The lean to the right (positive) or left, degrees.
    pub lean_side_deg: f32,
    /// The hips' diagonal turn to the right (positive) or left, degrees.
    pub diagonal_deg: f32,
    /// The turn sway, degrees: positive for a turn to the right (the body swings left).
    pub turn_sway_deg: f32,
    /// `|root_offset|`, units: negative while the body trails behind (its y below 0).
    pub lag_units: f32,
    /// `pivot_z`, units (positive up).
    pub camera_units: f32,
    /// `neck_pitch`, degrees (positive looking up).
    pub head_deg: f32,
}

/// The motion's state across frames.
#[derive(Clone, Debug, Default)]
pub struct ThirdMotion {
    /// How much of everything shows (0–1).
    gain: f32,
    /// Planar velocity in motion units (x right, y ahead) and vertical speed in motion
    /// units, smoothed.
    velocity: Vec2,
    vertical: f32,
    /// The diagonal turn, degrees, positive to the right.
    diagonal: f32,
    /// How much of the body's lag shows: 0 with the free-turning camera.
    lag_share: f32,
    /// Turn rate (degrees/s, positive turning right) and pitch rate (degrees/s, positive
    /// looking up), smoothed.
    yaw_rate: f32,
    pitch_rate: f32,
    /// The turn sway's share: [`AIMING_SWAY`] while aiming, 1 otherwise.
    aim_share: f32,
    /// The bob, its target (−1 down, +1 up), and the seconds left until the rise.
    bob: f32,
    bob_target: f32,
    rise_in: Option<f32>,
    /// The interior's camera drop, units.
    drop: f32,
    /// The head's and the chest's weight in following the view (0–1).
    head_weight: f32,
    chest_weight: f32,
    /// Last frame's heading and pitch; `None` from rest.
    last: Option<(f32, f32)>,
    /// The pose given last.
    pose: Option<ThirdMotionPose>,
    peaks: ThirdMotionPeaks,
    readout: ThirdMotionReadout,
}

impl ThirdMotion {
    pub fn update(&mut self, s: &ThirdMotionSettings, i: &ThirdMotionInput) -> ThirdMotionPose {
        if i.dt <= 0.0 {
            return self.pose.unwrap_or(ThirdMotionPose::NONE);
        }
        let dt = i.dt;
        let follow = |tau: f32| 1.0 - (-dt / tau).exp();
        let on = s.on && i.active;
        self.gain = ease_share(self.gain, on, follow(FADE_SECONDS));

        // The view's turn and tilt this frame; a jump of either is no turn.
        let (mut yaw_rate, mut pitch_rate) = (0.0, 0.0);
        if let Some((h, p)) = self.last {
            let dh = angle_diff(i.heading, h);
            if dh.abs() / dt <= SNAP_RATE {
                yaw_rate = dh.to_degrees() / dt;
            }
            let dp = i.pitch - p;
            if dp.abs() / dt <= SNAP_RATE {
                pitch_rate = dp.to_degrees() / dt;
            }
        }
        let fresh = self.last.is_none();
        self.last = Some((i.heading, i.pitch));
        self.yaw_rate += (yaw_rate - self.yaw_rate) * follow(RATE_SECONDS);
        self.pitch_rate += (pitch_rate - self.pitch_rate) * follow(RATE_SECONDS);

        // Lean and lag, from the smoothed velocity.
        self.velocity += (i.velocity / MOTION_UNIT - self.velocity) * follow(VELOCITY_SECONDS);
        self.vertical += (i.vertical_speed / MOTION_UNIT - self.vertical) * follow(VERTICAL_SECONDS);
        let v = self.velocity;
        let lean = 2.0 * s.lean;
        let lean_forward = soft_clamp(LEAN_FORWARD * v.y * lean, MAX_LEAN);
        let lean_side = soft_clamp(LEAN_SIDE * v.x * lean, MAX_LEAN);
        let lag = 2.0 * s.lag;
        self.lag_share = ease_share(self.lag_share, !i.holstered_free, follow(DIAGONAL_SECONDS));
        let offset = Vec3::new(soft_clamp(-LAG_SIDE * v.x * lag, MAX_LAG), soft_clamp(-LAG_FORWARD * v.y * lag, MAX_LAG), 0.0) * self.lag_share;
        let vertical_lag = soft_clamp(-LAG_VERTICAL * self.vertical * lag, MAX_VERTICAL_LAG);

        // Diagonal turn: forward at an angle, on the ground, in the forward clip.
        let diagonal = s.diagonal && i.diagonal_allowed && !i.airborne && !i.holstered_free && v.y > DIAGONAL_FROM;
        let target = if diagonal { (v.x / (v.y * 0.5)).clamp(-DIAGONAL_RATIO, DIAGONAL_RATIO) * DIAGONAL_STEP } else { 0.0 };
        self.diagonal += (target - self.diagonal) * follow(DIAGONAL_SECONDS);

        // Turn sway: the body swings back against the turn, the neck brings the head round.
        self.aim_share += ((if i.aiming { AIMING_SWAY } else { 1.0 }) - self.aim_share) * follow(AIM_SECONDS);
        if fresh {
            self.aim_share = if i.aiming { AIMING_SWAY } else { 1.0 };
        }
        let sway = soft_clamp(self.yaw_rate * SWAY_PER_RATE * 2.0 * s.turn_sway * self.aim_share, MAX_SWAY);

        // Head bob: a footstep dips it, the rise follows, standing still it settles.
        let mut bobbed = false;
        if i.moving {
            if let Some(t) = self.rise_in {
                let t = t - dt;
                self.rise_in = (t > 0.0).then_some(t);
                if t <= 0.0 {
                    self.bob_target = 1.0;
                }
            }
            if i.footstep {
                self.bob_target = -1.0;
                self.rise_in = Some(BOB_RISE_AFTER);
                bobbed = true;
            }
        } else {
            self.bob_target = 0.0;
            self.rise_in = None;
        }
        self.bob += (self.bob_target - self.bob) * follow(BOB_SECONDS);
        let bob = soft_clamp(self.bob * 2.0 * s.head_bob * BOB_PER_SPEED * (v.x.abs() + v.y.abs()), MAX_BOB);

        // Lower camera indoors; from rest (a load, a teleport) at once.
        let drop = if i.interior { s.interior_drop.clamp(0.0, 1.0) * INTERIOR_DROP_FULL } else { 0.0 };
        self.drop += (drop - self.drop) * follow(INTERIOR_SECONDS);
        if fresh {
            self.drop = drop;
        }

        // Head follows the view: the neck with the weapon away, the chest leads with it out.
        let looks = match s.head_look {
            HeadLook::Off => false,
            HeadLook::Always => true,
            HeadLook::WhileMoving => i.moving,
        };
        self.head_weight = ease_share(self.head_weight, looks && !i.weapon_out, follow(HEAD_SECONDS));
        self.chest_weight = ease_share(self.chest_weight, looks && i.weapon_out, follow(HEAD_SECONDS));
        let lead = self.pitch_rate * LEAD_PER_RATE;
        let head_pitch = self.head_weight * (i.pitch.to_degrees().clamp(-MAX_HEAD_PITCH, MAX_HEAD_PITCH) + lead);
        let chest_pitch = self.chest_weight * soft_clamp(lead, MAX_CHEST_LEAD);

        let g = self.gain;
        let pose = if g == 0.0 {
            ThirdMotionPose::NONE
        } else {
            // The lean is about the heading's frame, where the velocity is; the hips' yaw
            // (the diagonal turn to the right, the sway back against a turn) under it.
            let yaw = (sway - self.diagonal).to_radians() * g;
            let root_rotation = Quat::from_rotation_x(-lean_forward.to_radians() * g) * Quat::from_rotation_y(lean_side.to_radians() * g) * Quat::from_rotation_z(yaw);
            ThirdMotionPose {
                root_rotation,
                root_offset: offset * g,
                spine_yaw: self.diagonal.to_radians() * g,
                spine2_pitch: chest_pitch.to_radians() * g,
                neck_yaw: -sway.to_radians() * g,
                neck_pitch: head_pitch.to_radians() * g,
                pivot_z: (vertical_lag + bob - self.drop) * g,
            }
        };
        if g > 0.0 {
            let p = &mut self.peaks;
            p.frames += 1;
            p.lean_deg = p.lean_deg.max(lean_forward.abs().max(lean_side.abs()) * g);
            p.diagonal_deg = p.diagonal_deg.max(self.diagonal.abs() * g);
            p.turn_sway_deg = p.turn_sway_deg.max(sway.abs() * g);
            p.lag_units = p.lag_units.max(pose.root_offset.length());
            p.camera_units = p.camera_units.max(pose.pivot_z.abs());
            p.head_pitch_deg = p.head_pitch_deg.max(pose.neck_pitch.abs().to_degrees());
            if bobbed && s.head_bob > 0.0 {
                p.bobs += 1;
            }
        }
        let lag_units = pose.root_offset.length();
        self.readout = if g == 0.0 {
            ThirdMotionReadout::default()
        } else {
            ThirdMotionReadout {
                lean_forward_deg: lean_forward * g,
                lean_side_deg: lean_side * g,
                diagonal_deg: self.diagonal * g,
                turn_sway_deg: sway * g,
                lag_units: if pose.root_offset.y < 0.0 { -lag_units } else { lag_units },
                camera_units: pose.pivot_z,
                head_deg: pose.neck_pitch.to_degrees(),
            }
        };
        self.pose = Some(pose);
        pose
    }

    /// Snap to rest (a teleport, a load): the smoothed motion starts again from still; the
    /// fade, the peaks and the head's and chest's weights in following the view carry on, so
    /// the head keeps the view's pitch through a door instead of starting level.
    pub fn reset(&mut self) {
        *self = ThirdMotion {
            gain: self.gain,
            peaks: self.peaks,
            head_weight: self.head_weight,
            chest_weight: self.chest_weight,
            ..ThirdMotion::default()
        };
    }

    /// The last update's effects, signed (`ThirdMotionReadout`).
    pub fn readout(&self) -> ThirdMotionReadout {
        self.readout
    }

    pub fn peaks(&self) -> ThirdMotionPeaks {
        self.peaks
    }

    /// How much of the motion shows, 0–1.
    pub fn gain(&self) -> f32 {
        self.gain
    }
}

/// A 0–1 share `x` one frame of `k` toward 1 (`up`) or 0, landing exactly on its end once
/// within [`GAIN_FLOOR`] of it (the exponential tail never reaches it by itself).
fn ease_share(x: f32, up: bool, k: f32) -> f32 {
    let to = f32::from(u8::from(up));
    let x = x + (to - x) * k;
    if (to - x).abs() < GAIN_FLOOR {
        to
    } else {
        x
    }
}

/// `x` unchanged up to half of `max`, then bending smoothly toward `max` (a tanh with the
/// same slope where it starts) and never past it, so a normal amount shows as asked and
/// only an extreme one is held back.
fn soft_clamp(x: f32, max: f32) -> f32 {
    let knee = 0.5 * max;
    let a = x.abs();
    if a <= knee {
        x
    } else {
        (knee + (max - knee) * ((a - knee) / (max - knee)).tanh()).copysign(x)
    }
}

/// `a - b` as the shorter way round, radians.
fn angle_diff(a: f32, b: f32) -> f32 {
    (a - b + PI).rem_euclid(TAU) - PI
}

#[cfg(test)]
mod tests {
    use super::*;

    const RUN: f32 = 344.0;

    fn on() -> ThirdMotionSettings {
        ThirdMotionSettings { on: true, ..ThirdMotionSettings::default() }
    }

    fn input() -> ThirdMotionInput {
        ThirdMotionInput { dt: 1.0 / 60.0, active: true, diagonal_allowed: true, ..ThirdMotionInput::default() }
    }

    fn running(velocity: Vec2) -> ThirdMotionInput {
        ThirdMotionInput { velocity, moving: true, ..input() }
    }

    /// `seconds` of frames of `i` at `fps`, turning the heading at `turn` (radians/s) and
    /// the pitch at `tilt`; the last pose.
    fn run_turning(m: &mut ThirdMotion, s: &ThirdMotionSettings, i: &mut ThirdMotionInput, seconds: f32, fps: f32, turn: f32, tilt: f32) -> ThirdMotionPose {
        i.dt = 1.0 / fps;
        let mut pose = ThirdMotionPose::NONE;
        for _ in 0..(seconds * fps).round() as usize {
            i.heading += turn * i.dt;
            i.pitch += tilt * i.dt;
            pose = m.update(s, i);
        }
        pose
    }

    fn run(m: &mut ThirdMotion, s: &ThirdMotionSettings, i: &mut ThirdMotionInput, seconds: f32) -> ThirdMotionPose {
        run_turning(m, s, i, seconds, 60.0, 0.0, 0.0)
    }

    /// The forward lean (degrees, positive ahead) and the roll (positive to the right) of a
    /// root rotation: where it tips the body's up.
    fn tilt(q: Quat) -> (f32, f32) {
        let up = q * Vec3::Z;
        (up.y.asin().to_degrees(), up.x.asin().to_degrees())
    }

    #[test]
    fn switched_off_or_first_person_fades_to_exactly_none_and_stays() {
        for first_person in [false, true] {
            let (mut m, mut s) = (ThirdMotion::default(), on());
            let mut i = ThirdMotionInput { interior: true, aiming: true, pitch: 0.4, ..running(Vec2::new(200.0, RUN)) };
            let shown = run_turning(&mut m, &s, &mut i, 2.0, 60.0, 1.5, 0.0);
            assert!(!shown.is_none() && m.gain() == 1.0, "{shown:?}");
            if first_person {
                i.active = false;
            } else {
                s.on = false;
            }
            run_turning(&mut m, &s, &mut i, 2.0, 60.0, 1.5, 0.0);
            assert_eq!(m.gain(), 0.0);
            for _ in 0..300 {
                i.heading += 0.02;
                i.footstep = !i.footstep;
                assert!(m.update(&s, &i).is_none());
            }
            assert_eq!(m.gain(), 0.0);
        }
        // Never switched on, nothing ever shows and nothing counts.
        let mut m = ThirdMotion::default();
        let mut i = running(Vec2::new(0.0, RUN));
        assert!(run(&mut m, &ThirdMotionSettings::default(), &mut i, 1.0).is_none());
        assert_eq!(m.peaks(), ThirdMotionPeaks::default());
    }

    #[test]
    fn a_run_leans_the_body_forward_and_a_strafe_to_its_side() {
        let mut m = ThirdMotion::default();
        let pose = run(&mut m, &on(), &mut running(Vec2::new(0.0, RUN)), 3.0);
        let (ahead, side) = tilt(pose.root_rotation);
        assert!((ahead - 6.0).abs() < 0.05 && side.abs() < 1e-3, "{ahead} {side}");
        // It trails its run backward.
        assert!(pose.root_offset.y < -5.0 && pose.root_offset.x.abs() < 1e-3, "{pose:?}");
        // Backing up leans it back.
        let (back, _) = tilt(run(&mut m, &on(), &mut running(Vec2::new(0.0, -RUN)), 3.0).root_rotation);
        assert!(back < -5.0, "{back}");

        let none = ThirdMotionSettings { lean: 0.0, ..on() };
        let (ahead, side) = tilt(run(&mut ThirdMotion::default(), &none, &mut running(Vec2::new(0.0, RUN)), 3.0).root_rotation);
        assert!(ahead.abs() < 1e-4 && side.abs() < 1e-4, "{ahead} {side}");

        // Strafing right tips the head right (4° at a run's speed), left the other way.
        let (_, right) = tilt(run(&mut ThirdMotion::default(), &on(), &mut running(Vec2::new(RUN, 0.0)), 3.0).root_rotation);
        let (_, left) = tilt(run(&mut ThirdMotion::default(), &on(), &mut running(Vec2::new(-RUN, 0.0)), 3.0).root_rotation);
        assert!((right - 4.0).abs() < 0.05 && (left + 4.0).abs() < 0.05, "{right} {left}");
        // Twice the strength, twice the lean, but held under the limit.
        let full = ThirdMotionSettings { lean: 1.0, ..on() };
        let (ahead, _) = tilt(run(&mut ThirdMotion::default(), &full, &mut running(Vec2::new(0.0, 3.0 * RUN)), 3.0).root_rotation);
        assert!(ahead > 9.0 && ahead < MAX_LEAN, "{ahead}");
    }

    #[test]
    fn the_settled_pose_is_the_same_at_any_frame_rate() {
        let s = ThirdMotionSettings { head_look: HeadLook::Always, ..on() };
        let at = |fps: f32| {
            let mut m = ThirdMotion::default();
            let mut i = ThirdMotionInput { interior: true, aiming: true, vertical_speed: -120.0, ..running(Vec2::new(150.0, 300.0)) };
            run_turning(&mut m, &s, &mut i, 4.0, fps, 1.2, 0.15)
        };
        let (slow, fast) = (at(30.0), at(144.0));
        assert!(!slow.is_none());
        assert!(slow.root_rotation.abs_diff_eq(fast.root_rotation, 1e-5), "{slow:?} {fast:?}");
        assert!((slow.root_offset - fast.root_offset).length() < 1e-3, "{slow:?} {fast:?}");
        for (a, b) in [(slow.spine_yaw, fast.spine_yaw), (slow.spine2_pitch, fast.spine2_pitch), (slow.neck_yaw, fast.neck_yaw), (slow.neck_pitch, fast.neck_pitch), (slow.pivot_z, fast.pivot_z)] {
            assert!((a - b).abs() < 1e-3, "{slow:?} {fast:?}");
        }
    }

    #[test]
    fn forward_right_turns_the_hips_right_and_the_chest_back() {
        // Sideways half the forward speed: one step of the turn, 20°.
        let mut m = ThirdMotion::default();
        let pose = run(&mut m, &on(), &mut running(Vec2::new(150.0, 300.0)), 3.0);
        let ahead = pose.root_rotation * Vec3::Y;
        assert!(ahead.x > 0.3, "the hips face right of ahead: {ahead}");
        assert!((pose.spine_yaw - 20f32.to_radians()).abs() < 1e-3, "the chest turns back left: {pose:?}");
        assert!(m.peaks().diagonal_deg > 19.9);
        // Going left, the other way.
        let left = run(&mut ThirdMotion::default(), &on(), &mut running(Vec2::new(-150.0, 300.0)), 3.0);
        assert!((left.spine_yaw + 20f32.to_radians()).abs() < 1e-3 && (left.root_rotation * Vec3::Y).x < -0.3);
        // Mostly sideways: held at 40°.
        let wide = run(&mut ThirdMotion::default(), &on(), &mut running(Vec2::new(RUN, 100.0)), 3.0);
        assert!((wide.spine_yaw - 40f32.to_radians()).abs() < 1e-3, "{wide:?}");

        // Switched off, with the free-turning camera, in the air or in a strafe clip: none.
        let off = ThirdMotionSettings { diagonal: false, ..on() };
        for (s, i) in [
            (off, running(Vec2::new(150.0, 300.0))),
            (on(), ThirdMotionInput { holstered_free: true, ..running(Vec2::new(150.0, 300.0)) }),
            (on(), ThirdMotionInput { airborne: true, ..running(Vec2::new(150.0, 300.0)) }),
            (on(), ThirdMotionInput { diagonal_allowed: false, ..running(Vec2::new(150.0, 300.0)) }),
        ] {
            let pose = run(&mut ThirdMotion::default(), &s, &mut { i }, 3.0);
            assert!(pose.spine_yaw == 0.0 && (pose.root_rotation * Vec3::Y).x.abs() < 1e-6, "{i:?} {pose:?}");
            if i.holstered_free {
                assert!(pose.root_offset.length() < 1e-6, "no lag either: {pose:?}");
            }
        }
    }

    #[test]
    fn turn_sway_swings_the_body_back_and_the_neck_round() {
        // Standing, turning right at 90°/s: 3.6° of sway at the default strength.
        let sway = |aiming: bool| run_turning(&mut ThirdMotion::default(), &on(), &mut ThirdMotionInput { aiming, ..input() }, 2.0, 60.0, 90f32.to_radians(), 0.0);
        let free = sway(false);
        let ahead = free.root_rotation * Vec3::Y;
        assert!(ahead.x < 0.0, "the body swings left, behind a right turn: {ahead}");
        assert!((free.neck_yaw + 3.6f32.to_radians()).abs() < 1e-4, "the neck turns right: {free:?}");
        assert!((ahead.x.asin() - free.neck_yaw).abs() < 1e-4, "the neck makes up the body's sway");
        let aimed = sway(true);
        assert!((aimed.neck_yaw / free.neck_yaw - AIMING_SWAY).abs() < 1e-3, "{aimed:?} {free:?}");

        // A heading change faster than SNAP_RATE in one frame is no turn.
        let (mut m, mut i) = (ThirdMotion::default(), input());
        run(&mut m, &on(), &mut i, 1.0);
        i.heading += 2.0;
        let pose = m.update(&on(), &i);
        assert_eq!(pose.neck_yaw, 0.0);
        assert!(pose.root_rotation.abs_diff_eq(Quat::IDENTITY, 1e-6), "{pose:?}");
        // Across ±π: a small step right, a small rate.
        let (mut m, mut i) = (ThirdMotion::default(), ThirdMotionInput { heading: PI - 0.01, ..input() });
        run(&mut m, &on(), &mut i, 1.0);
        i.heading = -PI + 0.01;
        let pose = m.update(&on(), &i);
        assert!(pose.neck_yaw < 0.0 && pose.neck_yaw.to_degrees() > -1.0, "{pose:?}");
    }

    #[test]
    fn the_snap_rule_is_the_same_at_any_frame_rate() {
        let sway = |fps: f32, degrees: f32, seconds: f32| {
            let (mut m, mut i) = (ThirdMotion::default(), input());
            run(&mut m, &on(), &mut i, 1.0);
            run_turning(&mut m, &on(), &mut i, seconds, fps, degrees.to_radians() / seconds, 0.0).neck_yaw
        };
        // 120° over 0.1 s (1200°/s, a turn): the same sway at 30 and 60 fps.
        let (at30, at60) = (sway(30.0, 120.0, 0.1), sway(60.0, 120.0, 0.1));
        assert!(at60 < -1f32.to_radians() && (at30 - at60).abs() < 1e-3, "{at30} {at60}");
        // 120° in one frame at 60 fps (7200°/s): a snap, no sway.
        assert_eq!(sway(60.0, 120.0, 1.0 / 60.0), 0.0);
        // 120° over 0.25 s (480°/s, a turn): the same sway, even in one frame at 4 fps.
        let at60 = sway(60.0, 120.0, 0.25);
        assert!(at60 < -1f32.to_radians(), "{at60}");
        for fps in [4.0, 20.0] {
            let at = sway(fps, 120.0, 0.25);
            assert!((at - at60).abs() < 1e-3, "{fps}: {at} {at60}");
        }
    }

    #[test]
    fn a_reset_keeps_the_head_on_the_views_pitch() {
        let s = ThirdMotionSettings { head_look: HeadLook::Always, ..on() };
        let (mut m, mut i) = (ThirdMotion::default(), ThirdMotionInput { pitch: 0.5, weapon_out: false, ..input() });
        let before = run(&mut m, &s, &mut i, 3.0).neck_pitch;
        assert!(before > 0.2, "{before}");
        m.reset();
        let after = m.update(&s, &i).neck_pitch;
        assert!((after - before).abs() < 1e-3, "{before} {after}");
    }

    #[test]
    fn a_footstep_dips_the_camera_then_lifts_it_and_standing_settles_it() {
        let (mut m, s) = (ThirdMotion::default(), on());
        let mut i = running(Vec2::new(0.0, RUN));
        assert!(run(&mut m, &s, &mut i, 2.0).pivot_z.abs() < 1e-6);
        i.footstep = true;
        let mut lowest: f32 = 0.0;
        for _ in 0..12 {
            lowest = lowest.min(m.update(&s, &i).pivot_z);
            i.footstep = false;
        }
        assert!(lowest < -0.5, "{lowest}");
        let mut highest: f32 = lowest;
        for _ in 0..60 {
            highest = highest.max(m.update(&s, &i).pivot_z);
        }
        assert!(highest > 0.5, "{highest}");
        assert_eq!(m.peaks().bobs, 1);
        let mut still = ThirdMotionInput { moving: false, ..input() };
        assert!(run(&mut m, &s, &mut still, 4.0).pivot_z.abs() < 1e-3);
        // Strength 0: no bob.
        let none = ThirdMotionSettings { head_bob: 0.0, ..on() };
        let (mut m, mut i) = (ThirdMotion::default(), ThirdMotionInput { footstep: true, ..running(Vec2::new(0.0, RUN)) });
        assert!(run(&mut m, &none, &mut i, 2.0).pivot_z.abs() < 1e-6);
    }

    #[test]
    fn indoors_the_camera_settles_lower() {
        for (part, units) in [(0.5, 8.0), (1.0, 16.0), (0.0, 0.0)] {
            let s = ThirdMotionSettings { interior_drop: part, ..on() };
            let mut m = ThirdMotion::default();
            run(&mut m, &s, &mut input(), 0.5);
            let pose = run(&mut m, &s, &mut ThirdMotionInput { interior: true, ..input() }, 5.0);
            assert!((pose.pivot_z + units).abs() < 1e-2, "{part}: {pose:?}");
            // Outside again, back up.
            assert!(run(&mut m, &s, &mut input(), 5.0).pivot_z.abs() < 1e-2);
        }
    }

    #[test]
    fn the_head_follows_the_view_unless_off_still_or_armed() {
        let look = |head_look: HeadLook, i: ThirdMotionInput| run(&mut ThirdMotion::default(), &ThirdMotionSettings { head_look, ..on() }, &mut { i }, 3.0);
        let up = ThirdMotionInput { pitch: 0.5, ..input() };
        // Looking up, the head looks up with it.
        assert!((look(HeadLook::Always, up).neck_pitch - 0.5).abs() < 1e-3);
        // Far up, held at 45°.
        assert!((look(HeadLook::Always, ThirdMotionInput { pitch: 1.2, ..input() }).neck_pitch - 45f32.to_radians()).abs() < 1e-3);
        assert_eq!(look(HeadLook::Off, up).neck_pitch, 0.0);
        assert_eq!(look(HeadLook::WhileMoving, up).neck_pitch, 0.0);
        let walking = ThirdMotionInput { moving: true, velocity: Vec2::new(0.0, 80.0), ..up };
        assert!((look(HeadLook::WhileMoving, walking).neck_pitch - 0.5).abs() < 1e-3);

        // The weapon out: the neck stays, the chest leads a look up.
        let s = on();
        let (mut m, mut i) = (ThirdMotion::default(), ThirdMotionInput { weapon_out: true, ..input() });
        let pose = run_turning(&mut m, &s, &mut i, 2.0, 60.0, 0.0, 20f32.to_radians());
        assert_eq!(pose.neck_pitch, 0.0);
        assert!((pose.spine2_pitch - 1f32.to_radians()).abs() < 1e-3, "{pose:?}");
        // Holstering hands the look back to the neck.
        i.weapon_out = false;
        let pose = run(&mut m, &s, &mut i, 3.0);
        assert!((pose.neck_pitch - i.pitch).abs() < 1e-3 && pose.spine2_pitch == 0.0, "{pose:?}");
        assert!(m.peaks().head_pitch_deg > 30.0);
    }

    #[test]
    fn the_readout_matches_the_pose_of_a_forward_run() {
        let mut m = ThirdMotion::default();
        let mut i = ThirdMotionInput { pitch: 0.3, ..running(Vec2::new(0.0, RUN)) };
        let pose = run(&mut m, &on(), &mut i, 3.0);
        let r = m.readout();
        let (ahead, side) = tilt(pose.root_rotation);
        assert!((r.lean_forward_deg - ahead).abs() < 1e-3 && (r.lean_forward_deg - 6.0).abs() < 1e-3, "{r:?}");
        assert!((r.lean_side_deg - side).abs() < 1e-3 && r.diagonal_deg == 0.0 && r.turn_sway_deg == 0.0, "{r:?}");
        assert!((r.lag_units + pose.root_offset.length()).abs() < 1e-4 && r.lag_units < -5.0, "trails behind: {r:?}");
        assert!((r.camera_units - pose.pivot_z).abs() < 1e-6 && (r.head_deg - pose.neck_pitch.to_degrees()).abs() < 1e-4, "{r:?}");
        // Switched off, it fades to nothing with the pose.
        run(&mut m, &ThirdMotionSettings::default(), &mut i, 3.0);
        assert_eq!(m.readout(), ThirdMotionReadout::default());
    }

    #[test]
    fn head_look_choices_round_trip() {
        for (n, h) in HeadLook::ALL.into_iter().enumerate() {
            assert_eq!(HeadLook::from_index(n), h);
        }
        assert_eq!(HeadLook::WhileMoving.name(), "While moving");
    }
}
