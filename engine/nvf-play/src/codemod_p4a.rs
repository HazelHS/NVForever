//! Code Mods 0.4 (character motion tier, M1: the player) engine bridge (`nvf-play`).
//!
//! docs/design/code-mods-0.4-animation.md §4, §9. This side:
//! - keeps the claims committed by `pose-control` and `movement-control`
//!   ([`Phase4aBridge`], the `Phase4aHost`), dropping them on release and retire;
//! - reads files from a mod's own package for `anim-assets` (package-confined);
//! - answers `spatial-batch` with the live physics queries lent for code-mod
//!   calls ([`crate::codemod_p2b::with_live_phase2b_queries`]);
//! - runs `on-motion-prepare` before the player's movement step
//!   ([`motion_prepare`]) and hands the mod's root motion to `player::step`
//!   through [`RootMotionOverride`].
//!
//! `nvforever::codemod_motion` runs `on-pose-finalize` after the engine's own
//! animation and writes the poses through `BoneOverrides`.
//!
//! With no claim held nothing here runs and vanilla is untouched.

use crate::phys::PhysState;
use crate::player::{MoveIntent, MoveSpeeds, Player};
use crate::script::ScriptState;
use bevy::prelude::*;
pub use fnv_codemod;
use fnv_codemod::modifiers::{OwnerScope, TierKind};
use fnv_codemod::owned_handles::{HandleKind, HandleToken};
use fnv_codemod::phase4a::{
    ActionFlags, ActorFrameIn, CapsuleSweep, ClaimSpec, FrameFlags, GroundSample, Intent,
    Phase4aAction, Phase4aCommand, Phase4aHost, Ray, RayHit, RootMotionMode, RootTransform,
    SkeletonInfo, SpeedClass, Stance, SweepHit, MAX_PACKAGE_FILE_BYTES,
};
use fnv_codemod::{read_bounded_handle, ScopeEvent};
use fnv_sim::FormId;
use fnv_vfs::anchored::AnchoredDir;
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError, RwLock};
use std::time::{Duration, Instant};

/// The player's reference; M1 drives only the player.
pub const PLAYER: u32 = FormId::PLAYER_REF.0;

/// Default motion budget per frame, both stages and all mods
/// (design §5.2 `[CodeMods] MotionBudgetMs`).
pub const MOTION_BUDGET: Duration =
    Duration::from_millis(fnv_codemod::phase4a::DEFAULT_MOTION_BUDGET_MS);

/// A committed pose claim.
#[derive(Clone, Debug, PartialEq)]
pub struct PoseClaimInfo {
    pub owner: OwnerScope,
    pub token: HandleToken,
    pub actor: u32,
    pub spec: ClaimSpec,
}

/// A committed movement claim.
#[derive(Clone, Debug, PartialEq)]
pub struct MovementClaimInfo {
    pub owner: OwnerScope,
    pub token: HandleToken,
    pub actor: u32,
    pub mode: RootMotionMode,
}

#[derive(Default)]
struct Inner {
    pose: BTreeMap<(OwnerScope, HandleToken), (u32, ClaimSpec)>,
    movement: BTreeMap<(OwnerScope, HandleToken), (u32, RootMotionMode)>,
    finished: Vec<(OwnerScope, HandleToken)>,
}

/// Thread-safe engine bridge for API 0.4 (`pose-control`, `movement-control`,
/// `spatial-batch`, `anim-assets`).
#[derive(Resource, Clone, Default)]
pub struct Phase4aBridge {
    inner: Arc<Mutex<Inner>>,
    package_roots: Arc<RwLock<BTreeMap<String, PathBuf>>>,
}

impl Phase4aBridge {
    pub fn new() -> Self {
        Self::default()
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Register a discovered mod's package folder for `anim-assets` reads.
    pub fn register_package_root(&self, mod_id: impl Into<String>, root: PathBuf) {
        self.package_roots
            .write()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(mod_id.into(), root);
    }

    /// Pose claims in (mod, generation, token) order.
    pub fn pose_claims(&self) -> Vec<PoseClaimInfo> {
        self.lock()
            .pose
            .iter()
            .map(|((owner, token), (actor, spec))| PoseClaimInfo {
                owner: owner.clone(),
                token: *token,
                actor: *actor,
                spec: spec.clone(),
            })
            .collect()
    }

    /// Movement claims in (mod, generation, token) order.
    pub fn movement_claims(&self) -> Vec<MovementClaimInfo> {
        self.lock()
            .movement
            .iter()
            .map(|((owner, token), (actor, mode))| MovementClaimInfo {
                owner: owner.clone(),
                token: *token,
                actor: *actor,
                mode: *mode,
            })
            .collect()
    }

    pub fn has_claims(&self) -> bool {
        let inner = self.lock();
        !inner.pose.is_empty() || !inner.movement.is_empty()
    }

    /// Drop a claim the engine cannot honour any more (the actor is gone);
    /// the host releases its handle on the next drain.
    pub fn report_finished_handle(&self, owner: OwnerScope, token: HandleToken) {
        let mut inner = self.lock();
        inner.pose.remove(&(owner.clone(), token));
        inner.movement.remove(&(owner.clone(), token));
        inner.finished.push((owner, token));
    }
}

impl Phase4aHost for Phase4aBridge {
    fn apply_actions(&self, actions: &[Phase4aAction]) {
        let mut inner = self.lock();
        for action in actions {
            match action {
                Phase4aAction::Command { owner, command } => match command {
                    Phase4aCommand::ClaimPose { token, actor, spec } => {
                        inner
                            .pose
                            .insert((owner.clone(), *token), (*actor, spec.clone()));
                    }
                    Phase4aCommand::ReleasePose { token } => {
                        inner.pose.remove(&(owner.clone(), *token));
                    }
                    Phase4aCommand::ClaimMovement { token, actor, mode } => {
                        inner
                            .movement
                            .insert((owner.clone(), *token), (*actor, *mode));
                    }
                    Phase4aCommand::ReleaseMovement { token } => {
                        inner.movement.remove(&(owner.clone(), *token));
                    }
                },
                Phase4aAction::Scope(event) => match event {
                    ScopeEvent::HandlesReleased { owner, released } => {
                        for (token, res) in released {
                            match res.kind {
                                HandleKind::PoseClaim => {
                                    inner.pose.remove(&(owner.clone(), *token));
                                }
                                HandleKind::MovementClaim => {
                                    inner.movement.remove(&(owner.clone(), *token));
                                }
                                _ => {}
                            }
                        }
                    }
                    ScopeEvent::OwnerRetired { owner, .. } => {
                        inner.pose.retain(|(o, _), _| o != owner);
                        inner.movement.retain(|(o, _), _| o != owner);
                    }
                    ScopeEvent::LayersCleared { .. } => {}
                },
            }
        }
    }

    fn drain_finished_handles(&self) -> Vec<(OwnerScope, HandleToken)> {
        std::mem::take(&mut self.lock().finished)
    }

    fn read_package_file(&self, mod_id: &str, path: &str) -> Result<Vec<u8>, String> {
        // The host has already checked `path` (phase4a::validate_package_path).
        let root = self
            .package_roots
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .get(mod_id)
            .cloned()
            .ok_or_else(|| format!("code mod {mod_id:?} has no registered package root"))?;
        let anchor = AnchoredDir::open(&root)
            .map_err(|e| format!("could not anchor mod folder for {mod_id}: {e}"))?;
        let (file, meta) = anchor
            .open_relative_file(Path::new(path))
            .map_err(|e| format!("could not open {path:?} in {mod_id}: {e}"))?;
        read_bounded_handle(file, meta, MAX_PACKAGE_FILE_BYTES)
            .map_err(|e| format!("could not read {path:?} in {mod_id}: {e}"))
    }

    fn raycast_batch(&self, rays: &[Ray]) -> Vec<Option<RayHit>> {
        // M1: statics and terrain through the lent queries (they skip actors'
        // bodies); the mask's `actors` bit is not honoured yet.
        rays.iter()
            .map(|ray| {
                let hit = crate::codemod_p2b::lent_raycast(ray.from, ray.to)?;
                Some(RayHit {
                    point: hit.point,
                    normal: hit.normal,
                    distance: hit.distance,
                    actor: hit.hit_ref.filter(|&r| r != ray.ignore_actor),
                })
            })
            .collect()
    }

    fn sweep_batch(&self, sweeps: &[CapsuleSweep]) -> Vec<Option<SweepHit>> {
        sweeps
            .iter()
            .map(|s| {
                let hit = crate::codemod_p2b::lent_sweep_capsule(s.from, s.to, s.radius, s.height)?;
                let d = [
                    s.to[0] - s.from[0],
                    s.to[1] - s.from[1],
                    s.to[2] - s.from[2],
                ];
                let len = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
                let fraction = if len > 1e-4 {
                    (hit.distance / len).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                Some(SweepHit {
                    point: hit.point,
                    normal: hit.normal,
                    fraction,
                    actor: hit.hit_ref.filter(|&r| r != s.ignore_actor),
                })
            })
            .collect()
    }
}

/// Root motion for this frame's player step, from the mod holding a movement
/// claim on the player in `mod-displacement` mode. Read by `player::step`.
#[derive(Resource, Default, Debug, Clone, Copy, PartialEq)]
pub struct RootMotionOverride {
    /// Horizontal velocity, game units per second, replacing the keys' speed
    /// on the ground.
    pub player: Option<[f32; 2]>,
}

/// The motion tier's per-frame state shared by both stages.
#[derive(Resource, Default)]
pub struct MotionFrame {
    /// Per (mod, actor) state blob the mod returned last frame.
    states: HashMap<(String, u32), Vec<u8>>,
    /// Skeleton id last sent per (mod, actor).
    sent_skeleton: HashMap<(String, u32), u32>,
    /// Published by `nvforever::codemod_motion` from the live skeleton.
    pub skeletons: HashMap<u32, SkeletonInfo>,
    /// Actors' root position when prepare ran, for `actual-displacement`.
    pub prepared_root: HashMap<u32, [f32; 3]>,
    /// Time the motion tier spent this frame.
    pub spent: Duration,
    /// This frame's delta time, seconds.
    pub dt: f32,
    /// Calls and outputs refused or failed since start (logged by the render side).
    pub fallbacks: u64,
}

impl MotionFrame {
    /// Budget left this frame.
    pub fn remaining(&self) -> Duration {
        MOTION_BUDGET.saturating_sub(self.spent)
    }

    /// Skeleton info to send to `mod_id` for `actor`: only when it changed since
    /// the last frame sent to that mod.
    fn skeleton_for(&mut self, mod_id: &str, actor: u32) -> (u32, Option<SkeletonInfo>) {
        let Some(info) = self.skeletons.get(&actor) else {
            return (0, None);
        };
        let id = info.skeleton_id;
        let key = (mod_id.to_owned(), actor);
        if self.sent_skeleton.get(&key) == Some(&id) {
            return (id, None);
        }
        self.sent_skeleton.insert(key, id);
        (id, Some(info.clone()))
    }

    /// Forget a mod's per-actor state (claim gone or instance stopped).
    pub fn forget_mod(&mut self, mod_id: &str) {
        self.states.retain(|(m, _), _| m != mod_id);
        self.sent_skeleton.retain(|(m, _), _| m != mod_id);
    }
}

/// Mods that hold a pose claim on `actor`, best first: priority, then later
/// load (higher generation, then mod id) wins.
pub fn pose_owners(claims: &[PoseClaimInfo], actor: u32) -> Vec<PoseClaimInfo> {
    let mut owners: Vec<_> = claims
        .iter()
        .filter(|c| c.actor == actor && c.owner.tier == TierKind::Gameplay)
        .cloned()
        .collect();
    owners.sort_by_key(|c| std::cmp::Reverse(c.spec.priority));
    owners
}

fn player_frame(
    intent: &MoveIntent,
    speeds: MoveSpeeds,
    player: &Player,
    phys: &PhysState,
    first_person: bool,
) -> ActorFrameIn {
    let [vx, vy] = crate::player::velocity(intent, player.heading, speeds);
    let moving = vx != 0.0 || vy != 0.0;
    let (velocity, grounded, swimming) =
        phys.player.as_ref().map_or(([0.0; 3], true, false), |c| {
            (
                [c.velocity[0], c.velocity[1], c.vertical_speed],
                c.grounded,
                c.swimming,
            )
        });
    let stance = if swimming {
        Stance::Swim
    } else if !grounded {
        Stance::Airborne
    } else if intent.sneak {
        Stance::Sneak
    } else {
        Stance::Stand
    };
    let speed_class = match (moving, intent.walk) {
        (false, _) => SpeedClass::Idle,
        (true, true) => SpeedClass::Walk,
        (true, false) => SpeedClass::Run,
    };
    let mut actions = 0;
    if intent.jump {
        actions |= ActionFlags::JUMP;
    }
    let mut flags = 0;
    if first_person {
        flags |= FrameFlags::FIRST_PERSON;
    }
    ActorFrameIn {
        actor: PLAYER,
        lod: 0,
        root: RootTransform {
            pos: player.feet,
            yaw: player.heading,
        },
        velocity,
        ground: GroundSample {
            grounded,
            ..Default::default()
        },
        intent: Intent {
            desired_velocity: [vx, vy, 0.0],
            desired_facing: player.heading,
            stance,
            speed_class,
            actions: ActionFlags(actions),
            ..Default::default()
        },
        speed_mult: 1.0,
        flags: FrameFlags(flags),
        ..Default::default()
    }
}

/// `on-motion-prepare` for the player, before the movement step. M1: one
/// frame per mod that holds a pose claim on the player; the root motion of
/// the best mod that also holds a `mod-displacement` movement claim drives
/// the player's step this frame.
#[allow(clippy::too_many_arguments)]
pub fn motion_prepare(
    time: Res<Time>,
    script: Option<Res<ScriptState>>,
    bridge: Option<Res<Phase4aBridge>>,
    intent: Res<MoveIntent>,
    speeds: Res<MoveSpeeds>,
    player: Res<Player>,
    control: Option<Res<crate::control::PlayerControl>>,
    (mut phys, mut frame, mut root): (
        ResMut<PhysState>,
        ResMut<MotionFrame>,
        ResMut<RootMotionOverride>,
    ),
) {
    root.player = None;
    frame.spent = Duration::ZERO;
    frame.dt = time.delta_secs();
    let Some(bridge) = bridge.filter(|b| b.has_claims()) else {
        return;
    };
    let Some(host) = script.as_deref().and_then(crate::codemods::visual_host) else {
        return;
    };
    if frame.dt <= 0.0 {
        return;
    }
    let claims = bridge.pose_claims();
    let owners = pose_owners(&claims, PLAYER);
    if owners.is_empty() {
        return;
    }
    let movement = bridge.movement_claims();
    let first_person = !control.as_deref().is_some_and(|c| c.own_third_person());
    let base = player_frame(&intent, *speeds, &player, &phys, first_person);
    frame.prepared_root.insert(PLAYER, player.feet);
    let dt = frame.dt;
    let phys_cell = std::cell::RefCell::new(&mut *phys);
    let queries = crate::codemod_p2b::ScriptTickPhase2bQueries::new(&phys_cell, &[], 0, None);
    let mut host = host.lock().unwrap_or_else(PoisonError::into_inner);
    let mut driven = false;
    for owner in owners {
        let mod_id = owner.owner.mod_id.to_string();
        let mut input = base.clone();
        let key = (mod_id.clone(), PLAYER);
        input.state = frame.states.get(&key).cloned().unwrap_or_default();
        let (skeleton_id, skeleton) = frame.skeleton_for(&mod_id, PLAYER);
        input.skeleton_id = skeleton_id;
        input.skeleton = skeleton;
        let started = Instant::now();
        let budget = frame.remaining();
        let result = crate::codemod_p2b::with_live_phase2b_queries(&queries, || {
            host.motion_prepare(&mod_id, dt, vec![input], budget)
        });
        frame.spent += started.elapsed();
        match result {
            Ok(prepared) => {
                frame.fallbacks += prepared.refused.len() as u64;
                for refused in &prepared.refused {
                    debug!("codemod[{mod_id}]: motion output refused: {refused}");
                }
                for out in prepared.outputs {
                    frame.states.insert((mod_id.clone(), out.actor), out.state);
                    let moves = movement.iter().any(|m| {
                        m.owner.mod_id == owner.owner.mod_id
                            && m.actor == out.actor
                            && m.mode == RootMotionMode::ModDisplacement
                    });
                    if moves && !driven && out.actor == PLAYER {
                        driven = true;
                        root.player = Some([out.displacement[0] / dt, out.displacement[1] / dt]);
                    }
                }
            }
            Err(fnv_codemod::MotionCallError::NoMotionTier) => {}
            Err(e) => {
                frame.fallbacks += 1;
                if matches!(e, fnv_codemod::MotionCallError::Stopped(_)) {
                    frame.forget_mod(&mod_id);
                }
                debug!("codemod[{mod_id}]: motion prepare: {e}");
            }
        }
    }
}

/// Register the 0.4 resources and the prepare stage. Called by the launch
/// when a 0.4 bridge is attached.
pub fn install(app: &mut App) {
    app.init_resource::<MotionFrame>()
        .init_resource::<RootMotionOverride>()
        .add_systems(
            Update,
            motion_prepare
                .after(crate::PlaySet::Input)
                .before(crate::PlaySet::Physics),
        );
}

#[cfg(test)]
mod tests {
    use super::*;
    use fnv_codemod::modifiers::{InstanceGeneration, SessionEpoch};
    use fnv_codemod::owned_handles::OwnedResource;

    fn owner(id: &str) -> OwnerScope {
        OwnerScope::new(
            SessionEpoch::FIRST,
            id,
            InstanceGeneration(1),
            TierKind::Gameplay,
        )
    }

    fn claim(token: u64, actor: u32, priority: u8) -> Phase4aCommand {
        Phase4aCommand::ClaimPose {
            token: HandleToken::new(token).unwrap(),
            actor,
            spec: ClaimSpec {
                priority,
                ..Default::default()
            },
        }
    }

    #[test]
    fn claims_follow_commands_releases_and_retire() {
        let bridge = Phase4aBridge::new();
        let a = owner("mod-a");
        let b = owner("mod-b");
        bridge.apply_actions(&[
            Phase4aAction::Command {
                owner: a.clone(),
                command: claim(1, PLAYER, 1),
            },
            Phase4aAction::Command {
                owner: b.clone(),
                command: claim(2, PLAYER, 9),
            },
            Phase4aAction::Command {
                owner: a.clone(),
                command: Phase4aCommand::ClaimMovement {
                    token: HandleToken::new(3).unwrap(),
                    actor: PLAYER,
                    mode: RootMotionMode::ModDisplacement,
                },
            },
        ]);
        let owners = pose_owners(&bridge.pose_claims(), PLAYER);
        assert_eq!(owners.len(), 2);
        assert_eq!(&*owners[0].owner.mod_id, "mod-b", "higher priority first");
        assert_eq!(bridge.movement_claims().len(), 1);

        bridge.apply_actions(&[Phase4aAction::Scope(ScopeEvent::HandlesReleased {
            owner: b.clone(),
            released: vec![(
                HandleToken::new(2).unwrap(),
                OwnedResource::new(HandleKind::PoseClaim, u64::from(PLAYER)),
            )],
        })]);
        assert_eq!(bridge.pose_claims().len(), 1);

        bridge.apply_actions(&[Phase4aAction::Scope(ScopeEvent::OwnerRetired {
            owner: a.clone(),
            reason: fnv_codemod::RetireReason::Unload,
            targets: Vec::new(),
            released: Vec::new(),
        })]);
        assert!(!bridge.has_claims());
    }

    #[test]
    fn package_reads_stay_in_the_package() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("data")).unwrap();
        std::fs::write(dir.path().join("data/clip.bin"), [1, 2, 3]).unwrap();
        let bridge = Phase4aBridge::new();
        assert!(bridge.read_package_file("demo", "data/clip.bin").is_err());
        bridge.register_package_root("demo", dir.path().to_path_buf());
        assert_eq!(
            bridge.read_package_file("demo", "data/clip.bin").unwrap(),
            [1, 2, 3]
        );
        assert!(bridge
            .read_package_file("demo", "data/missing.bin")
            .is_err());
    }

    #[test]
    fn skeleton_info_is_sent_once_per_change() {
        let mut frame = MotionFrame::default();
        assert_eq!(frame.skeleton_for("m", PLAYER), (0, None));
        frame.skeletons.insert(
            PLAYER,
            SkeletonInfo {
                skeleton_id: 5,
                ..Default::default()
            },
        );
        assert!(frame.skeleton_for("m", PLAYER).1.is_some());
        assert_eq!(frame.skeleton_for("m", PLAYER), (5, None));
        assert!(frame.skeleton_for("other", PLAYER).1.is_some());
        frame.skeletons.get_mut(&PLAYER).unwrap().skeleton_id = 6;
        assert!(frame.skeleton_for("m", PLAYER).1.is_some());
        frame.forget_mod("m");
        assert!(frame.skeleton_for("m", PLAYER).1.is_some());
    }

    #[test]
    fn player_frame_reads_intent() {
        let intent = MoveIntent {
            forward: 1.0,
            ..Default::default()
        };
        let speeds = MoveSpeeds {
            walk: 80.0,
            run: 300.0,
        };
        let player = Player {
            heading: 0.0,
            pitch: 0.0,
            eye_height: 0.0,
            feet: [0.0; 3],
            body_eye: None,
            body_view: None,
            placed: None,
        };
        let phys = PhysState::default();
        let f = player_frame(&intent, speeds, &player, &phys, false);
        assert_eq!(f.actor, PLAYER);
        assert_eq!(f.intent.speed_class, SpeedClass::Run);
        let v = f.intent.desired_velocity;
        assert!((v[0].hypot(v[1]) - 300.0).abs() < 1e-3, "{v:?}");
        assert!(!f.flags.contains(FrameFlags::FIRST_PERSON));
    }
}
