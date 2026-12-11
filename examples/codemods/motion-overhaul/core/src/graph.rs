// SPDX-License-Identifier: MIT OR Apache-2.0
//! The fallback locomotion graph (overhaul doc §7.5): an idle, and walk, run and
//! sprint loops in up to eight directions, blended by the wanted ground
//! velocity. Loops of different gaits and directions are kept in step by their
//! left-foot plants (`Clip::cycles`): one shared phase runs through a step cycle
//! and every loop is sampled at the same point of its own cycle.

use crate::bank::{Bank, Clip, Gait, Stance};
use crate::math::{QAccum, Q, V3};

const GAITS: [Gait; 3] = [Gait::Walk, Gait::Run, Gait::Sprint];

/// Below this share of the walk speed the character stands.
const STAND_SHARE: f32 = 0.08;
/// Slowest and fastest playback of a loop against its own speed. From the
/// slowest playback up the walk plays alone (slower), below it the idle comes in.
const MIN_RATE: f32 = 0.55;
const MAX_RATE: f32 = 1.6;
/// Sprint only within this many degrees of forward.
const SPRINT_CONE: f32 = 50.0;
/// How fast the blend follows the wanted speed and direction, per second.
const SPEED_FOLLOW: f32 = 9.0;
const TURN_FOLLOW: f32 = 7.0;

/// One gait around a direction: its clips with weights, its speed (source
/// metres a second) and its step-cycle seconds.
#[derive(Clone, Debug)]
struct GaitAt {
    clips: Vec<(usize, f32)>,
    speed: f32,
    seconds: f32,
}

#[derive(Clone, Debug, Default)]
pub struct Locomotion {
    idle: Option<usize>,
    /// Per gait: (angle, clip), ascending by angle.
    loops: [Vec<(f32, usize)>; 3],
}

/// Carried between frames (the actor's state blob).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LocoState {
    /// Through the current step cycle, 0..1.
    pub phase: f32,
    /// Step cycles done (picks the cycle of a loop that holds several).
    pub cycle: u32,
    pub idle_time: f32,
    /// Smoothed speed (target units a second) and direction (degrees).
    pub speed: f32,
    pub direction: f32,
}

impl LocoState {
    pub const BYTES: usize = 20;
    pub fn to_bytes(&self) -> Vec<u8> {
        [
            self.phase,
            f32::from_bits(self.cycle),
            self.idle_time,
            self.speed,
            self.direction,
        ]
        .iter()
        .flat_map(|v| v.to_le_bytes())
        .collect()
    }
    pub fn from_bytes(b: &[u8]) -> LocoState {
        let f = |i: usize| {
            b.get(i * 4..i * 4 + 4)
                .map_or(0.0, |s| f32::from_le_bytes(s.try_into().unwrap()))
        };
        let state = LocoState {
            phase: f(0),
            cycle: f(1).to_bits(),
            idle_time: f(2),
            speed: f(3),
            direction: f(4),
        };
        if [state.phase, state.idle_time, state.speed, state.direction]
            .iter()
            .all(|v| v.is_finite())
        {
            state
        } else {
            LocoState::default()
        }
    }
}

/// The blended pose: per-track deltas and the pelvis offset.
#[derive(Clone, Debug, Default)]
pub struct Blend {
    pub rot: Vec<Q>,
    pub pelvis: V3,
    /// (clip, weight) that went in, for reports.
    pub used: Vec<(usize, f32)>,
}

impl Blend {
    /// This blend with `other` mixed in by `t` (0: this alone, 1: `other`).
    pub fn mix(&self, other: &Blend, t: f32) -> Blend {
        let t = t.clamp(0.0, 1.0);
        if t <= 0.0 || other.rot.len() != self.rot.len() {
            return self.clone();
        }
        if t >= 1.0 {
            return other.clone();
        }
        let mut used: Vec<(usize, f32)> =
            self.used.iter().map(|&(c, w)| (c, w * (1.0 - t))).collect();
        used.extend(other.used.iter().map(|&(c, w)| (c, w * t)));
        Blend {
            rot: self
                .rot
                .iter()
                .zip(&other.rot)
                .map(|(a, b)| a.nlerp(*b, t))
                .collect(),
            pelvis: self.pelvis.lerp(other.pelvis, t),
            used,
        }
    }
}

fn wrap_degrees(a: f32) -> f32 {
    let a = (a + 180.0).rem_euclid(360.0) - 180.0;
    if a <= -180.0 {
        a + 360.0
    } else {
        a
    }
}

/// The clips around `angle` and their weights.
fn around(loops: &[(f32, usize)], angle: f32) -> Vec<(usize, f32)> {
    match loops {
        [] => Vec::new(),
        [(_, c)] => vec![(*c, 1.0)],
        _ => {
            let n = loops.len();
            for i in 0..n {
                let (a, ca) = loops[i];
                let (b, cb) = loops[(i + 1) % n];
                let span = (b - a).rem_euclid(360.0);
                let span = if span == 0.0 { 360.0 } else { span };
                let off = (angle - a).rem_euclid(360.0);
                if off <= span {
                    let t = off / span;
                    return vec![(ca, 1.0 - t), (cb, t)];
                }
            }
            vec![(loops[0].1, 1.0)]
        }
    }
}

/// Seconds into `clip` at `phase` of step cycle `cycle`.
/// `phase` brought back into 0..1, the whole cycles taken off counted on
/// `cycle`. No loop: a phase grown huge (or not finite) cannot hold the call
/// (a loop of `phase -= 1.0` never ends once 1 is below the float's step).
fn wrap_phase(phase: f32, cycle: &mut u32) -> f32 {
    if !phase.is_finite() || phase < 0.0 {
        return 0.0;
    }
    let whole = phase.floor();
    *cycle = cycle.wrapping_add(whole.min(u32::MAX as f32) as u32);
    (phase - whole).clamp(0.0, 1.0 - f32::EPSILON)
}

fn cycle_time(clip: &Clip, cycle: u32, phase: f32) -> f32 {
    let length = clip.length().max(1e-3);
    let starts: &[f32] = if clip.cycles.is_empty() {
        &[0.0]
    } else {
        &clip.cycles
    };
    let n = starts.len();
    let j = cycle as usize % n;
    let start = starts[j];
    let end = if j + 1 < n {
        starts[j + 1]
    } else {
        starts[0] + length
    };
    (start + phase * (end - start)).rem_euclid(length)
}

fn cycle_seconds(clip: &Clip) -> f32 {
    clip.length().max(1e-3) / clip.cycles.len().max(1) as f32
}

/// Adds `clip` at `time` seconds with `weight` into the accumulators.
pub fn sample_into(
    clip: &Clip,
    tracks: usize,
    time: f32,
    weight: f32,
    rot: &mut [QAccum],
    pelvis: &mut V3,
) {
    if weight <= 0.0 || clip.frames == 0 {
        return;
    }
    let last = clip.frames as usize - 1;
    let f = (time * clip.rate).clamp(0.0, last as f32);
    let i0 = (f.floor() as usize).min(last);
    let i1 = (i0 + 1).min(last);
    let t = f - i0 as f32;
    for (k, acc) in rot.iter_mut().enumerate().take(tracks) {
        let a = clip.rot_at(i0 * tracks + k);
        let b = clip.rot_at(i1 * tracks + k);
        acc.add(a.nlerp(b, t), weight);
    }
    *pelvis = *pelvis + clip.pelvis[i0].lerp(clip.pelvis[i1], t) * weight;
}

impl Locomotion {
    /// The graph of one stance's clips.
    pub fn new(bank: &Bank, stance: Stance) -> Locomotion {
        let mut graph = Locomotion::default();
        for (i, clip) in bank
            .clips
            .iter()
            .enumerate()
            .filter(|(_, c)| c.stance == stance)
        {
            match clip.gait {
                Gait::Idle if graph.idle.is_none() => graph.idle = Some(i),
                g => {
                    if let Some(slot) = GAITS.iter().position(|x| *x == g) {
                        graph.loops[slot].push((wrap_degrees(clip.angle), i));
                    }
                }
            }
        }
        for l in &mut graph.loops {
            l.sort_by(|a, b| a.0.total_cmp(&b.0));
        }
        graph
    }

    pub fn ready(&self) -> bool {
        self.idle.is_some() && !self.loops[0].is_empty()
    }

    /// One gait at `angle`: its clips, speed (source m/s) and cycle seconds.
    fn gait_at(&self, bank: &Bank, slot: usize, angle: f32) -> Option<GaitAt> {
        let clips = around(&self.loops[slot], angle);
        if clips.is_empty() {
            return None;
        }
        let speed = clips.iter().map(|&(c, w)| bank.clips[c].speed() * w).sum();
        let seconds = clips
            .iter()
            .map(|&(c, w)| cycle_seconds(&bank.clips[c]) * w)
            .sum();
        Some(GaitAt {
            clips,
            speed,
            seconds,
        })
    }

    /// Advances `state` by `dt` towards the wanted ground velocity (`right`,
    /// `forward`, target units a second) and blends the pose. `scale` is target
    /// units per source metre.
    pub fn update(
        &self,
        bank: &Bank,
        state: &mut LocoState,
        dt: f32,
        right: f32,
        forward: f32,
        scale: f32,
    ) -> Blend {
        let tracks = bank.tracks.len();
        let dt = dt.clamp(0.0, 0.25);
        let wanted = (right * right + forward * forward).sqrt();
        state.speed += (wanted - state.speed) * (SPEED_FOLLOW * dt).min(1.0);
        if wanted > 1.0 {
            let target = right.atan2(forward).to_degrees();
            let diff = wrap_degrees(target - state.direction);
            // A reversal snaps rather than sweeping through the sides.
            state.direction = if diff.abs() > 150.0 {
                target
            } else {
                wrap_degrees(state.direction + diff * (TURN_FOLLOW * dt).min(1.0))
            };
        }
        let angle = state.direction;
        let s = state.speed / scale.max(1e-6);

        // Gait weights along walk → run → sprint, and the idle's share.
        let available: Vec<GaitAt> = (0..3)
            .filter(|&slot| slot != 2 || angle.abs() <= SPRINT_CONE)
            .filter_map(|slot| self.gait_at(bank, slot, angle))
            .filter(|g| g.speed > 0.0)
            .collect();
        let mut gaits: Vec<(&GaitAt, f32)> = Vec::new();
        let mut idle_weight = 1.0;
        if let Some(first) = available.first() {
            let moving =
                ((s / first.speed - STAND_SHARE) / (MIN_RATE - STAND_SHARE)).clamp(0.0, 1.0);
            idle_weight = 1.0 - moving;
            match available.iter().position(|g| g.speed >= s) {
                Some(0) => gaits.push((first, moving)),
                None => gaits.push((available.last().unwrap(), moving)),
                Some(i) => {
                    let (lo, hi) = (&available[i - 1], &available[i]);
                    let t = ((s - lo.speed) / (hi.speed - lo.speed).max(1e-6)).clamp(0.0, 1.0);
                    gaits.push((lo, moving * (1.0 - t)));
                    gaits.push((hi, moving * t));
                }
            }
        }

        // One phase for all moving loops.
        let total: f32 = gaits.iter().map(|g| g.1).sum();
        if total > 0.0 {
            let speed: f32 = gaits.iter().map(|(g, w)| g.speed * w).sum::<f32>() / total;
            let seconds: f32 = gaits.iter().map(|(g, w)| g.seconds * w).sum::<f32>() / total;
            let rate = (s / speed.max(1e-6)).clamp(MIN_RATE, MAX_RATE);
            state.phase += dt * rate / seconds.max(0.05);
            state.phase = wrap_phase(state.phase, &mut state.cycle);
        }
        state.idle_time += dt;

        let mut rot = vec![QAccum::default(); tracks];
        let mut pelvis = V3::ZERO;
        let mut used = Vec::new();
        if let Some(i) = self.idle.filter(|_| idle_weight > 1e-3) {
            let clip = &bank.clips[i];
            let t = state.idle_time.rem_euclid(clip.length().max(1e-3));
            sample_into(clip, tracks, t, idle_weight, &mut rot, &mut pelvis);
            used.push((i, idle_weight));
        }
        for (gait, weight) in &gaits {
            for &(c, w) in &gait.clips {
                let w = w * weight;
                if w <= 1e-4 {
                    continue;
                }
                let clip = &bank.clips[c];
                let t = cycle_time(clip, state.cycle, state.phase);
                sample_into(clip, tracks, t, w, &mut rot, &mut pelvis);
                used.push((c, w));
            }
        }
        let weight_sum: f32 = used.iter().map(|u| u.1).sum();
        Blend {
            rot: rot.iter().map(QAccum::get).collect(),
            pelvis: if weight_sum > 0.0 {
                pelvis * (1.0 / weight_sum)
            } else {
                V3::ZERO
            },
            used,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bank::{Clip, Region, Track};
    use crate::math::v3;

    fn clip(name: &str, gait: Gait, angle: f32, speed: f32, turn: f32) -> Clip {
        // One track, turning about Z by `turn` × the clip's time.
        let frames = 31;
        Clip {
            packed: Vec::new(),
            name: name.into(),
            stance: Stance::Stand,
            gait,
            angle,
            looping: true,
            rate: 30.0,
            frames,
            velocity: v3(
                angle.to_radians().sin() * speed,
                angle.to_radians().cos() * speed,
                0.0,
            ),
            cycles: vec![0.0],
            rot: (0..frames)
                .map(|f| Q::from_axis_angle(v3(0.0, 0.0, 1.0), turn * f as f32 / 30.0))
                .collect(),
            pelvis: vec![V3::ZERO; frames as usize],
            root: Vec::new(),
            rise: Vec::new(),
            feet: Vec::new(),
        }
    }

    fn bank() -> Bank {
        Bank {
            tracks: vec![Track {
                target: "Pelvis".into(),
                source: "pelvis".into(),
                target_aim: String::new(),
                source_dir: None,
                region: Region::Body,
            }],
            pelvis_track: 0,
            source_leg: 1.0,
            target_legs: Default::default(),
            matching: Vec::new(),
            clips: vec![
                clip("idle", Gait::Idle, 0.0, 0.0, 0.0),
                clip("walk_f", Gait::Walk, 0.0, 1.5, 0.1),
                clip("walk_r", Gait::Walk, 90.0, 1.2, 0.2),
                clip("walk_b", Gait::Walk, 180.0, 1.0, 0.3),
                clip("walk_l", Gait::Walk, -90.0, 1.2, 0.4),
                clip("run_f", Gait::Run, 0.0, 4.0, 0.5),
            ],
        }
    }

    fn settle(graph: &Locomotion, bank: &Bank, right: f32, forward: f32) -> Blend {
        let mut state = LocoState::default();
        let mut out = Blend::default();
        for _ in 0..120 {
            out = graph.update(bank, &mut state, 1.0 / 30.0, right, forward, 1.0);
        }
        out
    }

    fn weight_of(blend: &Blend, clip: usize) -> f32 {
        blend.used.iter().filter(|u| u.0 == clip).map(|u| u.1).sum()
    }

    #[test]
    fn standing_still_plays_the_idle_alone() {
        let bank = bank();
        let graph = Locomotion::new(&bank, Stance::Stand);
        assert!(graph.ready());
        let blend = settle(&graph, &bank, 0.0, 0.0);
        assert_eq!(weight_of(&blend, 0), 1.0);
        assert_eq!(blend.used.len(), 1);
    }

    #[test]
    fn a_stance_without_clips_is_not_ready() {
        assert!(!Locomotion::new(&bank(), Stance::Crouch).ready());
    }

    #[test]
    fn walking_forward_at_walk_speed_plays_the_forward_walk() {
        let bank = bank();
        let graph = Locomotion::new(&bank, Stance::Stand);
        let blend = settle(&graph, &bank, 0.0, 1.5);
        assert!(
            (weight_of(&blend, 1) - 1.0).abs() < 0.02,
            "{:?}",
            blend.used
        );
    }

    #[test]
    fn a_slow_walk_plays_the_walk_slower_without_the_idle() {
        let bank = bank();
        let graph = Locomotion::new(&bank, Stance::Stand);
        let mut state = LocoState::default();
        let mut blend = Blend::default();
        let mut phase_steps = Vec::new();
        for _ in 0..120 {
            let before = state.phase;
            blend = graph.update(&bank, &mut state, 1.0 / 30.0, 0.0, 1.05, 1.0);
            phase_steps.push((state.phase - before).rem_euclid(1.0));
        }
        assert!(
            (weight_of(&blend, 1) - 1.0).abs() < 0.02,
            "{:?}",
            blend.used
        );
        // 0.7 of the walk's speed: the cycle runs at 0.7 of its rate.
        let step = phase_steps.last().unwrap();
        assert!((step - 0.7 / 30.0).abs() < 0.002, "{step}");
    }

    #[test]
    fn a_diagonal_blends_the_two_neighbouring_directions() {
        let bank = bank();
        let graph = Locomotion::new(&bank, Stance::Stand);
        let blend = settle(&graph, &bank, 1.0, 1.0);
        let (f, r) = (weight_of(&blend, 1), weight_of(&blend, 2));
        assert!((f - r).abs() < 0.05 && f > 0.3, "{:?}", blend.used);
    }

    #[test]
    fn between_walk_and_run_speed_both_play() {
        let bank = bank();
        let graph = Locomotion::new(&bank, Stance::Stand);
        let blend = settle(&graph, &bank, 0.0, 2.75);
        assert!(
            (weight_of(&blend, 1) - 0.5).abs() < 0.05,
            "{:?}",
            blend.used
        );
        assert!(
            (weight_of(&blend, 5) - 0.5).abs() < 0.05,
            "{:?}",
            blend.used
        );
    }

    #[test]
    fn faster_than_any_gait_plays_the_fastest() {
        let bank = bank();
        let graph = Locomotion::new(&bank, Stance::Stand);
        let blend = settle(&graph, &bank, 0.0, 9.0);
        assert!(
            (weight_of(&blend, 5) - 1.0).abs() < 0.02,
            "{:?}",
            blend.used
        );
    }

    #[test]
    fn state_survives_its_blob_and_rejects_garbage() {
        let s = LocoState {
            phase: 0.25,
            cycle: 7,
            idle_time: 3.0,
            speed: 120.0,
            direction: -45.0,
        };
        assert_eq!(LocoState::from_bytes(&s.to_bytes()), s);
        assert_eq!(LocoState::from_bytes(&[0xff; 20]), LocoState::default());
        assert_eq!(LocoState::from_bytes(&[]), LocoState::default());
    }

    #[test]
    fn mixing_two_blends_goes_between_them() {
        let a = Blend {
            rot: vec![Q::IDENTITY],
            pelvis: v3(0.0, 0.0, 0.0),
            used: vec![(0, 1.0)],
        };
        let b = Blend {
            rot: vec![Q::from_axis_angle(v3(0.0, 0.0, 1.0), 1.0)],
            pelvis: v3(0.0, 0.0, -0.4),
            used: vec![(3, 1.0)],
        };
        let half = a.mix(&b, 0.5);
        assert!((half.rot[0].angle() - 0.5).abs() < 0.02);
        assert!((half.pelvis.z + 0.2).abs() < 1e-5);
        assert_eq!(half.used, vec![(0, 0.5), (3, 0.5)]);
        assert_eq!(a.mix(&b, 0.0).used, a.used);
        assert_eq!(a.mix(&b, 1.0).used, b.used);
    }

    #[test]
    fn several_cycles_in_one_loop_are_taken_in_turn() {
        let mut c = clip("walk", Gait::Walk, 0.0, 1.0, 0.0);
        c.cycles = vec![0.0, 0.4];
        assert!((cycle_time(&c, 0, 0.5) - 0.2).abs() < 1e-5);
        assert!((cycle_time(&c, 1, 0.5) - 0.7).abs() < 1e-5);
        assert!((cycle_time(&c, 2, 0.0) - 0.0).abs() < 1e-5);
    }

    #[test]
    fn a_phase_wraps_without_a_loop() {
        let mut cycle = 3;
        assert!((wrap_phase(2.25, &mut cycle) - 0.25).abs() < 1e-6);
        assert_eq!(cycle, 5);
        assert_eq!(wrap_phase(f32::INFINITY, &mut cycle), 0.0);
        assert_eq!(wrap_phase(f32::NAN, &mut cycle), 0.0);
        let huge = wrap_phase(1e30, &mut cycle);
        assert!((0.0..1.0).contains(&huge));
    }
}
