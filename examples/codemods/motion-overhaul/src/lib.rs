// SPDX-License-Identifier: MIT OR Apache-2.0
//! Motion overhaul, milestone A (docs/codemods/anim-overhaul-mod.md §15): the
//! player's body is posed from the baked clip bank through the fallback
//! locomotion graph (standing and crouched), retargeted at run time onto
//! whatever skeleton the engine reports, and the player's movement is driven by
//! the mod through a character simulation (`motion_core::sim`): the capsule
//! speeds up, slows down and turns with inertia, the visible body trails the
//! heading and leans with the acceleration, and standing and crouching blend.
//! In the air, in water, in first person and while the engine holds the pose
//! (dialogue, death, ragdoll) the game's own pose and movement show; with a
//! weapon drawn the arms are left to the game's weapon clips.

use std::collections::HashMap;
use std::sync::Mutex;

use motion_core::bank::{Bank, Stance};
use motion_core::graph::{Blend, LocoState, Locomotion};
use motion_core::math::{Q, V3};
use motion_core::mm::{self, Ahead, Database, Player, AHEAD_SECONDS};
use motion_core::retarget::{Adjust, Rig, Skeleton};
use motion_core::sim::{self, Sim};
use nvforever_codemod::export_codemod_v04;
use nvforever_codemod::log::{self, Level};
use nvforever_codemod::types::{Quat, Vec3};
use nvforever_codemod::v04::{
    anim_assets, motion_types, movement_control, pose_control, spatial_batch, ActorFrameIn,
    ActorPost, BonePose, ClaimBones, ClaimSpec, CodeModV04, FrameFlags, MotionOut, PoseOut,
    QueryMask, Ray, RootMotionMode, SkeletonInfo, Stance as GameStance,
};

/// The player's reference.
const PLAYER: u32 = 0x14;
/// The bank inside the mod's package (baked by motion-bake; README.md).
const BANK: &str = "package/clips/locomotion.nvmb";
/// Seconds a report must stand before the log says the next one.
const REPORT_EVERY: f32 = 2.0;
/// Foot IK: how far a foot may be moved to meet the ground, game units, and
/// how fast its offset follows the ground found under it, per second.
const MAX_FOOT_LIFT: f32 = 24.0;
const FOOT_FOLLOW: f32 = 12.0;
/// Ground rays start this far above the body's feet and end this far below.
const RAY_ABOVE: f32 = 40.0;
const RAY_BELOW: f32 = 60.0;
/// With motion matching the clips carry their own leaning: the simulation's lean
/// is scaled down by this.
const MM_LEAN: f32 = 0.5;
/// Game units a metre before a skeleton is known (the male skeleton's, about).
const DEFAULT_SCALE: f32 = 75.0;
/// A turn is watched from this many degrees of body lag until under the last.
const TURN_FROM: f32 = 15.0;
const TURN_UNTIL: f32 = 3.0;
/// A speed change is watched from this gap to the wanted speed (units/s) until
/// under the second.
const SPEED_FROM: f32 = 40.0;
const SPEED_UNTIL: f32 = 6.0;
/// The capsule counts as stopped (a wall, a rock) when it covered less than this
/// share of a move of at least `BLOCKED_FROM` units.
const BLOCKED_SHARE: f32 = 0.7;
const BLOCKED_FROM: f32 = 0.5;
/// Frames longer than this (a hitch) are not judged.
const BLOCKED_DT: f32 = 0.1;

/// What a frame decided for the pose step.
struct Pending {
    rot: Vec<Q>,
    pelvis: V3,
    /// Leave the arms to the game (a weapon is drawn).
    arms_to_game: bool,
    /// Foot IK: the ground under each foot against the body's (left, right).
    ground: [f32; 2],
    /// The simulation's yaw lag and lean.
    adjust: Adjust,
    /// The capsule move asked for this frame (world x, y).
    planned: [f32; 2],
}

/// A frame's asked and real capsule moves (world x, y) and its seconds.
struct Moved {
    planned: [f32; 2],
    actual: [f32; 2],
    dt: f32,
}

fn length(v: [f32; 2]) -> f32 {
    (v[0] * v[0] + v[1] * v[1]).sqrt()
}

/// The actor's state blob: the locomotion state, the two foot offsets, then
/// the character simulation.
const SIM_AT: usize = LocoState::BYTES + 8;

fn read_sim(state: &[u8]) -> Sim {
    Sim::from_bytes(state.get(SIM_AT..).unwrap_or(&[]))
}

fn read_feet(state: &[u8]) -> [f32; 2] {
    let f = |i: usize| {
        state
            .get(LocoState::BYTES + i * 4..LocoState::BYTES + i * 4 + 4)
            .map_or(0.0, |b| f32::from_le_bytes(b.try_into().unwrap()))
    };
    [f(0), f(1)].map(|v| {
        if v.is_finite() {
            v.clamp(-MAX_FOOT_LIFT, MAX_FOOT_LIFT)
        } else {
            0.0
        }
    })
}

/// The actor's state blob from its parts.
fn write_state(state: &LocoState, feet: [f32; 2], sim: &Sim) -> Vec<u8> {
    let mut blob = state.to_bytes();
    for v in feet {
        blob.extend_from_slice(&v.to_le_bytes());
    }
    blob.extend_from_slice(&sim.to_bytes());
    blob
}

/// What the log sums up once it ends: a turn, a speed change, a stance change.
#[derive(Default)]
struct Watch {
    /// Turn: heading change so far is not known; (largest lag deg, seconds,
    /// largest side lean deg, heading at the start).
    turn: Option<(f32, f32, f32, f32)>,
    /// Speed change: (speed at the start, seconds, largest lean forward or back).
    speed: Option<(f32, f32, f32)>,
    /// Stance change: (seconds, frames, towards crouched).
    stance: Option<(f32, u32, bool)>,
    /// The capsule is being stopped by something (said once until it moves freely).
    blocked: bool,
}

impl Watch {
    /// Feeds one frame; returns the lines to log.
    /// `body_yaw` is the visible body's yaw.
    fn feed(
        &mut self,
        dt: f32,
        sim: &Sim,
        body_yaw: f32,
        heading: f32,
        wanted_speed: f32,
    ) -> Vec<String> {
        let mut lines = Vec::new();
        let lag = sim::wrap(heading - body_yaw).to_degrees();
        match &mut self.turn {
            None if lag.abs() > TURN_FROM => {
                self.turn = Some((lag.abs(), dt, sim.lean[1].abs(), body_yaw));
            }
            Some((most, secs, lean, from)) => {
                *most = most.max(lag.abs());
                *secs += dt;
                *lean = lean.max(sim.lean[1].abs());
                if lag.abs() < TURN_UNTIL {
                    lines.push(format!(
                        "turn of {:.0} degrees: the body trailed the heading by up to {:.0} degrees and caught up in {:.2} s, leaning up to {:.1} degrees to the side",
                        sim::wrap(body_yaw - *from).to_degrees().abs(),
                        most,
                        secs,
                        lean
                    ));
                    self.turn = None;
                }
            }
            None => {}
        }
        let speed = sim.speed();
        match &mut self.speed {
            None if (wanted_speed - speed).abs() > SPEED_FROM => {
                self.speed = Some((speed, dt, sim.lean[0]));
            }
            Some((from, secs, lean)) => {
                *secs += dt;
                if sim.lean[0].abs() > lean.abs() {
                    *lean = sim.lean[0];
                }
                if (wanted_speed - speed).abs() < SPEED_UNTIL {
                    lines.push(format!(
                        "speed {:.0} to {:.0} units/s over {:.2} s, leaning up to {:.1} degrees {}",
                        from,
                        speed,
                        secs,
                        lean.abs(),
                        if *lean >= 0.0 { "forward" } else { "back" }
                    ));
                    self.speed = None;
                }
            }
            None => {}
        }
        let mid = sim.crouch > 0.0 && sim.crouch < 1.0;
        match &mut self.stance {
            None if mid => self.stance = Some((dt, 1, false)),
            Some((secs, frames, _)) if mid => {
                *secs += dt;
                *frames += 1;
            }
            Some((secs, frames, _)) => {
                lines.push(format!(
                    "stance blended to {} over {} frames ({:.2} s)",
                    if sim.crouch >= 1.0 {
                        "crouched"
                    } else {
                        "standing"
                    },
                    frames,
                    secs
                ));
                self.stance = None;
            }
            None => {}
        }
        lines
    }
}

/// A skeleton the bank retargets onto, and the bones each mask writes.
struct Target {
    rig: Rig,
    all: Vec<u32>,
    body: Vec<u32>,
}

/// Motion-instance memory.
#[derive(Default)]
struct Motion {
    bank: Option<Bank>,
    /// Locomotion graphs: standing, crouched.
    graphs: [Locomotion; 2],
    bank_failed: bool,
    /// By skeleton id (`None`: the skeleton cannot be retargeted).
    targets: HashMap<u32, Option<Target>>,
    pending: HashMap<u32, Pending>,
    /// What the last report said, per actor, and how long it has stood.
    last_report: HashMap<u32, (String, f32)>,
    /// The foot IK's first rays have been reported.
    said_feet: bool,
    /// Turns, speed and stance changes being summed up, per actor.
    watches: HashMap<u32, Watch>,
    /// The last posed frame's capsule moves, per actor (from the pose step).
    moved: HashMap<u32, Moved>,
    /// Motion matching, when the bank's clips carry root motion.
    db: Option<Database>,
    players: HashMap<u32, Player>,
}

static MOTION: Mutex<Option<Motion>> = Mutex::new(None);

fn info(message: &str) {
    log::write(Level::Info, message);
}

fn warn(message: &str) {
    log::write(Level::Warn, message);
}

fn q(v: Quat) -> Q {
    Q::new(v.x, v.y, v.z, v.w)
}

fn quat(v: Q) -> Quat {
    Quat {
        x: v.x,
        y: v.y,
        z: v.z,
        w: v.w,
    }
}

fn v3(v: Vec3) -> V3 {
    V3 {
        x: v.x,
        y: v.y,
        z: v.z,
    }
}

fn vec3(v: V3) -> Vec3 {
    Vec3 {
        x: v.x,
        y: v.y,
        z: v.z,
    }
}

impl Motion {
    fn load_bank(&mut self) {
        if self.bank.is_some() || self.bank_failed {
            return;
        }
        let loaded = anim_assets::read_package_file(BANK)
            .map_err(|e| e.message)
            .and_then(|bytes| Bank::from_bytes(&bytes));
        match loaded {
            Ok(bank) => {
                self.graphs = [
                    Locomotion::new(&bank, Stance::Stand),
                    Locomotion::new(&bank, Stance::Crouch),
                ];
                let ready = |g: &Locomotion| if g.ready() { "ready" } else { "none" };
                info(&format!(
                    "motion-overhaul: bank of {} clips, {} tracks, locomotion graph {}, crouched {}",
                    bank.clips.len(),
                    bank.tracks.len(),
                    ready(&self.graphs[0]),
                    ready(&self.graphs[1]),
                ));
                if bank.matching.is_empty() {
                    info(if mm::usable(&bank) {
                        "motion-overhaul: the bank has no matching database (bake it again with motion-bake): the locomotion graph poses the body"
                    } else {
                        "motion-overhaul: the clips have no root motion: the locomotion graph poses the body"
                    });
                } else {
                    match Database::from_bytes(&bank.matching, &bank) {
                        Ok(db) => {
                            info(&format!(
                                "motion-overhaul: motion matching: {} frames from {} clips",
                                db.len(),
                                db.clips()
                            ));
                            self.db = Some(db);
                        }
                        Err(e) => warn(&format!(
                            "motion-overhaul: the matching database cannot be read ({e}): the locomotion graph poses the body"
                        )),
                    }
                }
                self.bank = Some(bank);
            }
            Err(e) => {
                self.bank_failed = true;
                warn(&format!(
                    "motion-overhaul: no clip bank ({BANK}): {e}; bake it first (README.md)"
                ));
            }
        }
    }

    fn learn_skeleton(&mut self, actor: u32, sent: &SkeletonInfo) {
        let Some(bank) = &self.bank else { return };
        let skeleton = Skeleton {
            names: sent.names.clone(),
            parents: sent.parents.clone(),
            rest: sent
                .rest
                .iter()
                .map(|b| (q(b.rot).normalized(), v3(b.pos)))
                .collect(),
        };
        let target = match Rig::new(&skeleton, bank) {
            Ok(rig) => {
                let forward = rig.frame.rotate(V3 {
                    x: 0.0,
                    y: 1.0,
                    z: 0.0,
                });
                let missing: Vec<&str> = bank
                    .tracks
                    .iter()
                    .filter(|t| !skeleton.names.contains(&t.target))
                    .map(|t| t.target.as_str())
                    .collect();
                info(&format!(
                    "motion-overhaul: {actor:08X}: skeleton {:?} of {} bones: {} of {} tracks, scale {:.1} units/m, forward ({:.2}, {:.2}){}",
                    sent.skeleton_path,
                    skeleton.names.len(),
                    rig.tracks_found,
                    bank.tracks.len(),
                    rig.scale,
                    forward.x,
                    forward.y,
                    if missing.is_empty() {
                        String::new()
                    } else {
                        format!(", missing {}", missing.join(", "))
                    }
                ));
                let all = rig.written(|_| true);
                let body = rig.written(|k| !bank.tracks[k].region.is_arm());
                Some(Target { rig, all, body })
            }
            Err(e) => {
                warn(&format!(
                    "motion-overhaul: {actor:08X}: skeleton {:?} cannot be retargeted: {e}",
                    sent.skeleton_path
                ));
                None
            }
        };
        self.targets.insert(sent.skeleton_id, target);
    }

    /// Writes a line when the leading clip changes, at most every few seconds.
    fn report(&mut self, actor: u32, dt: f32, speed: f32, used: &[(usize, f32)], notes: &str) {
        let Some(bank) = &self.bank else { return };
        let mut used = used.to_vec();
        used.sort_by(|a, b| b.1.total_cmp(&a.1));
        let top = used
            .first()
            .map_or(String::new(), |&(c, _)| bank.clips[c].name.clone());
        let report = self
            .last_report
            .entry(actor)
            .or_insert((String::new(), REPORT_EVERY));
        report.1 += dt;
        if report.0 == top || report.1 < REPORT_EVERY {
            return;
        }
        let parts: Vec<String> = used
            .iter()
            .map(|&(c, w)| format!("{} {:.2}", bank.clips[c].name, w))
            .collect();
        info(&format!(
            "motion-overhaul: {actor:08X} at {speed:.0} units/s: {}{notes}",
            parts.join(", "),
        ));
        *report = (top, 0.0);
    }
}

/// Frames whose pose the game keeps.
fn game_pose(frame: &ActorFrameIn) -> bool {
    frame.flags.intersects(
        FrameFlags::FIRST_PERSON | FrameFlags::SUSPENDED | FrameFlags::RAGDOLLED | FrameFlags::DEAD,
    ) || matches!(frame.intent.stance, GameStance::Airborne | GameStance::Swim)
}

struct MotionOverhaul;

impl CodeModV04 for MotionOverhaul {
    fn init() -> Result<(), String> {
        if motion_types::in_motion_tier() {
            // Read the bank here, outside the per-frame budget.
            MOTION
                .lock()
                .unwrap()
                .get_or_insert_with(Motion::default)
                .load_bank();
            return Ok(());
        }
        pose_control::claim_pose(
            PLAYER,
            &ClaimSpec {
                bones: ClaimBones::All,
                extra: Vec::new(),
                priority: 60,
                vanilla_as_input: false,
            },
        )
        .map_err(|e| e.message)?;
        movement_control::claim_movement(PLAYER, RootMotionMode::ModDisplacement)
            .map_err(|e| e.message)?;
        info("motion-overhaul: claimed the player's pose and movement");
        Ok(())
    }

    fn on_motion_prepare(dt: f32, frames: Vec<ActorFrameIn>) -> Vec<MotionOut> {
        let mut guard = MOTION.lock().unwrap();
        let motion = guard.get_or_insert_with(Motion::default);
        motion.load_bank();
        let mut out = Vec::with_capacity(frames.len());
        // Foot IK rays: (out index, foot, ray), and each posed frame's feet height.
        let mut rays: Vec<(usize, usize, Ray)> = Vec::new();
        let mut feet_z: HashMap<usize, f32> = HashMap::new();
        for frame in frames {
            // A new skeleton is the frame's whole work (the budget is per
            // frame); posing starts with the next one.
            let learned = frame.skeleton.is_some();
            if let Some(skeleton) = &frame.skeleton {
                motion.learn_skeleton(frame.actor, skeleton);
            }
            let wanted = frame.intent.desired_velocity;
            let wanted = [wanted.x, wanted.y];
            let heading = frame.intent.desired_facing;
            let mut state = LocoState::from_bytes(&frame.state);
            let feet = read_feet(&frame.state);
            let mut sim = read_sim(&frame.state);
            let sneaking = frame.intent.stance == GameStance::Sneak && motion.graphs[1].ready();
            let target = motion
                .targets
                .get(&frame.skeleton_id)
                .and_then(Option::as_ref);
            let posing = match (&motion.bank, target) {
                (Some(_), Some(_)) => motion.graphs[0].ready() && !learned && !game_pose(&frame),
                _ => false,
            };
            // The capsule moves as the simulation says while the mod poses the
            // body, else as the player asks (the game's own movement).
            let last_move = motion.moved.remove(&frame.actor);
            let moved = if posing {
                // Something stopped the capsule last frame: the body slows with
                // it (and slides along a wall as the capsule did).
                if let Some(m) = last_move.filter(|m| m.dt > 0.0 && m.dt <= BLOCKED_DT) {
                    let (asked, got) = (length(m.planned), length(m.actual));
                    let watch = motion.watches.entry(frame.actor).or_default();
                    if asked > BLOCKED_FROM && got < asked * BLOCKED_SHARE {
                        sim.vel = [m.actual[0] / m.dt, m.actual[1] / m.dt];
                        sim.acc = [0.0, 0.0];
                        if !watch.blocked {
                            watch.blocked = true;
                            info(&format!(
                                "motion-overhaul: {:08X}: the capsule was held back (moved {got:.1} of {asked:.1} units); the body slows with it",
                                frame.actor
                            ));
                        }
                    } else if asked > BLOCKED_FROM {
                        watch.blocked = false;
                    }
                }
                let scale = target.map_or(DEFAULT_SCALE, |t| t.rig.scale);
                sim.step(dt, wanted, heading, sneaking, scale)
            } else {
                sim.hold(wanted, heading, sneaking);
                [wanted[0] * dt, wanted[1] * dt]
            };
            let displacement = Vec3 {
                x: moved[0],
                y: moved[1],
                z: 0.0,
            };
            match (&motion.bank, target) {
                (Some(bank), Some(target)) if posing => {
                    // The locomotion reads the simulated velocity in the
                    // visible body's frame.
                    let [right, forward] = sim.to_body(sim.vel);
                    let crouch = sim.crouch_weight();
                    let scale = target.rig.scale;
                    let mut body_yaw = sim.yaw;
                    let mut lean_share = 1.0;
                    let blend = if let Some(db) = &motion.db {
                        // Motion matching: the wish ahead, from the simulation.
                        let mut ahead = Ahead {
                            crouch: sneaking,
                            ..Ahead::default()
                        };
                        for (k, t) in AHEAD_SECONDS.iter().enumerate() {
                            let (moved_ahead, yaw) = sim.predict(wanted, heading, *t);
                            ahead.moved[k] = moved_ahead;
                            ahead.yaw[k] = yaw;
                        }
                        let player = motion.players.entry(frame.actor).or_default();
                        let (blend, _) = player.update(bank, db, dt, &ahead, sim.yaw, scale);
                        body_yaw = player.body_yaw;
                        lean_share = MM_LEAN;
                        blend
                    } else if crouch <= 0.0 {
                        motion.graphs[0].update(bank, &mut state, dt, right, forward, scale)
                    } else if crouch >= 1.0 {
                        motion.graphs[1].update(bank, &mut state, dt, right, forward, scale)
                    } else {
                        // Both stances sampled at the same step phase, mixed.
                        let lead = usize::from(crouch >= 0.5);
                        let mut other_state = state;
                        let led =
                            motion.graphs[lead].update(bank, &mut state, dt, right, forward, scale);
                        let other = motion.graphs[1 - lead].update(
                            bank,
                            &mut other_state,
                            dt,
                            right,
                            forward,
                            scale,
                        );
                        let (stand, crouched): (&Blend, &Blend) = if lead == 0 {
                            (&led, &other)
                        } else {
                            (&other, &led)
                        };
                        stand.mix(crouched, crouch)
                    };
                    let adjust = Adjust {
                        // The body's yaw against the capsule's, counter-clockwise.
                        yaw: -sim::wrap(body_yaw - frame.root.yaw),
                        lean: Q::IDENTITY.nlerp(sim.lean_q(), lean_share),
                    };
                    // Where the clip puts the ankles in the world: the model's +X
                    // is the actor's right, +Y its heading (clockwise from north).
                    let (s, c) = frame.root.yaw.sin_cos();
                    if frame.ground.grounded {
                        let (_, world) =
                            target.rig.pose_adjusted(&blend.rot, blend.pelvis, &adjust);
                        let z = frame.root.pos.z;
                        for (side, ankle) in target.rig.ankles(&world).into_iter().enumerate() {
                            let Some(p) = ankle else { continue };
                            let x = frame.root.pos.x + p.x * c + p.y * s;
                            let y = frame.root.pos.y - p.x * s + p.y * c;
                            rays.push((
                                out.len(),
                                side,
                                Ray {
                                    from: Vec3 {
                                        x,
                                        y,
                                        z: z + RAY_ABOVE,
                                    },
                                    to: Vec3 {
                                        x,
                                        y,
                                        z: z - RAY_BELOW,
                                    },
                                    mask: QueryMask::STATICS | QueryMask::TERRAIN,
                                    ignore_actor: frame.actor,
                                },
                            ));
                        }
                        feet_z.insert(out.len(), z);
                    }
                    let arms_to_game = frame.intent.weapon_drawn;
                    let used = blend.used.clone();
                    motion.pending.insert(
                        frame.actor,
                        Pending {
                            rot: blend.rot,
                            pelvis: blend.pelvis,
                            arms_to_game,
                            ground: feet,
                            adjust,
                            planned: moved,
                        },
                    );
                    let crouch_note = if motion.db.is_some() {
                        if sneaking {
                            " (crouched)".to_string()
                        } else {
                            String::new()
                        }
                    } else if crouch > 0.0 && crouch < 1.0 {
                        format!(" (crouching {crouch:.2})")
                    } else if crouch >= 1.0 {
                        " (crouched)".to_string()
                    } else {
                        String::new()
                    };
                    let notes = format!(
                        "{crouch_note}{}",
                        if arms_to_game {
                            " (arms to the game)"
                        } else {
                            ""
                        }
                    );
                    motion.report(frame.actor, dt, sim.speed(), &used, &notes);
                    let wanted_speed = (wanted[0] * wanted[0] + wanted[1] * wanted[1]).sqrt();
                    let lines = motion.watches.entry(frame.actor).or_default().feed(
                        dt,
                        &sim,
                        body_yaw,
                        heading,
                        wanted_speed,
                    );
                    for line in lines {
                        info(&format!("motion-overhaul: {:08X}: {line}", frame.actor));
                    }
                }
                _ => {
                    motion.pending.remove(&frame.actor);
                    motion.watches.remove(&frame.actor);
                    motion.players.remove(&frame.actor);
                }
            }
            out.push(MotionOut {
                actor: frame.actor,
                state: write_state(&state, feet, &sim),
                displacement,
                facing: None,
            });
        }

        // Foot IK: each foot's offset follows the ground found under it.
        if !rays.is_empty() {
            let list: Vec<Ray> = rays.iter().map(|r| r.2).collect();
            let hits = spatial_batch::raycast_batch(&list);
            if !motion.said_feet {
                motion.said_feet = true;
                info(&format!(
                    "motion-overhaul: foot IK: ground under {} of {} feet",
                    hits.iter().flatten().count(),
                    hits.len()
                ));
            }
            let mut found: HashMap<usize, [f32; 2]> = HashMap::new();
            for ((index, side, _), hit) in rays.iter().zip(hits) {
                let base = feet_z.get(index).copied().unwrap_or(0.0);
                let lift = hit.map_or(0.0, |h| {
                    (h.point.z - base).clamp(-MAX_FOOT_LIFT, MAX_FOOT_LIFT)
                });
                found.entry(*index).or_insert([0.0; 2])[*side] = lift;
            }
            let follow = (FOOT_FOLLOW * dt).min(1.0);
            for (index, wanted) in found {
                let item = &mut out[index];
                let mut feet = read_feet(&item.state);
                for (f, w) in feet.iter_mut().zip(wanted) {
                    *f += (w - *f) * follow;
                }
                let state = LocoState::from_bytes(&item.state);
                let sim = read_sim(&item.state);
                item.state = write_state(&state, feet, &sim);
                if let Some(p) = motion.pending.get_mut(&item.actor) {
                    p.ground = feet;
                }
            }
        }
        out
    }

    fn on_pose_finalize(dt: f32, posts: Vec<ActorPost>) -> Vec<PoseOut> {
        let mut guard = MOTION.lock().unwrap();
        let Some(motion) = guard.as_mut() else {
            return Vec::new();
        };
        let mut out = Vec::new();
        for post in posts {
            let Some(pending) = motion.pending.remove(&post.actor) else {
                continue;
            };
            motion.moved.insert(
                post.actor,
                Moved {
                    planned: pending.planned,
                    actual: [post.actual_displacement.x, post.actual_displacement.y],
                    dt,
                },
            );
            let Some(Some(target)) = motion.targets.get(&post.skeleton_id) else {
                continue;
            };
            let (local, _) = target.rig.pose_grounded(
                &pending.rot,
                pending.pelvis,
                pending.ground,
                &pending.adjust,
            );
            let pose = local
                .into_iter()
                .map(|(r, p)| BonePose {
                    rot: quat(r),
                    pos: vec3(p),
                })
                .collect();
            let bones = if pending.arms_to_game {
                &target.body
            } else {
                &target.all
            };
            out.push(PoseOut::masked(post.actor, pose, bones.iter().copied()));
        }
        out
    }
}

export_codemod_v04!(MotionOverhaul);
