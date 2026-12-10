// SPDX-License-Identifier: MIT OR Apache-2.0
//! Motion overhaul, milestone A (docs/codemods/anim-overhaul-mod.md §15): the
//! player's body is posed from the baked clip bank through the fallback
//! locomotion graph (standing and crouched), retargeted at run time onto
//! whatever skeleton the engine reports, and the player's movement is driven by
//! the mod. In the air, in water, in first person and while the engine holds the
//! pose (dialogue, death, ragdoll) the game's own pose shows; with a weapon
//! drawn the arms are left to the game's weapon clips.

use std::collections::HashMap;
use std::sync::Mutex;

use motion_core::bank::{Bank, Stance};
use motion_core::graph::{LocoState, Locomotion};
use motion_core::math::{Q, V3};
use motion_core::retarget::{Rig, Skeleton};
use nvforever_codemod::export_codemod_v04;
use nvforever_codemod::log::{self, Level};
use nvforever_codemod::types::{Quat, Vec3};
use nvforever_codemod::v04::{
    anim_assets, motion_types, movement_control, pose_control, ActorFrameIn, ActorPost, BonePose,
    ClaimBones, ClaimSpec, CodeModV04, FrameFlags, MotionOut, PoseOut, RootMotionMode,
    SkeletonInfo, Stance as GameStance,
};

/// The player's reference.
const PLAYER: u32 = 0x14;
/// The bank inside the mod's package (baked by motion-bake; README.md).
const BANK: &str = "package/clips/locomotion.nvmb";
/// Seconds a report must stand before the log says the next one.
const REPORT_EVERY: f32 = 2.0;

/// What a frame decided for the pose step.
struct Pending {
    rot: Vec<Q>,
    pelvis: V3,
    /// Leave the arms to the game (a weapon is drawn).
    arms_to_game: bool,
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
        for frame in frames {
            if let Some(skeleton) = &frame.skeleton {
                motion.learn_skeleton(frame.actor, skeleton);
            }
            let wanted = frame.intent.desired_velocity;
            // The capsule always moves as the player asks; the clips follow.
            let displacement = Vec3 {
                x: wanted.x * dt,
                y: wanted.y * dt,
                z: 0.0,
            };
            let mut state = LocoState::from_bytes(&frame.state);
            let crouched = frame.intent.stance == GameStance::Sneak && motion.graphs[1].ready();
            let graph = &motion.graphs[usize::from(crouched)];
            let scale = motion
                .targets
                .get(&frame.skeleton_id)
                .and_then(Option::as_ref)
                .map(|t| t.rig.scale);
            match (&motion.bank, scale) {
                (Some(bank), Some(scale)) if graph.ready() && !game_pose(&frame) => {
                    let (s, c) = frame.root.yaw.sin_cos();
                    let right = wanted.x * c - wanted.y * s;
                    let forward = wanted.x * s + wanted.y * c;
                    let blend = graph.update(bank, &mut state, dt, right, forward, scale);
                    let arms_to_game = frame.intent.weapon_drawn;
                    let used = blend.used.clone();
                    motion.pending.insert(
                        frame.actor,
                        Pending {
                            rot: blend.rot,
                            pelvis: blend.pelvis,
                            arms_to_game,
                        },
                    );
                    let notes = match (crouched, arms_to_game) {
                        (false, false) => "",
                        (true, false) => " (crouched)",
                        (false, true) => " (arms to the game)",
                        (true, true) => " (crouched, arms to the game)",
                    };
                    motion.report(frame.actor, dt, state.speed, &used, notes);
                }
                _ => {
                    motion.pending.remove(&frame.actor);
                }
            }
            out.push(MotionOut {
                actor: frame.actor,
                state: state.to_bytes(),
                displacement,
                facing: None,
            });
        }
        out
    }

    fn on_pose_finalize(_dt: f32, posts: Vec<ActorPost>) -> Vec<PoseOut> {
        let mut guard = MOTION.lock().unwrap();
        let Some(motion) = guard.as_mut() else {
            return Vec::new();
        };
        let mut out = Vec::new();
        for post in posts {
            let Some(pending) = motion.pending.remove(&post.actor) else {
                continue;
            };
            let Some(Some(target)) = motion.targets.get(&post.skeleton_id) else {
                continue;
            };
            let (local, _) = target.rig.pose(&pending.rot, pending.pelvis);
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
