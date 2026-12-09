//! The 0.4 motion tier driver (docs/design/code-mods-0.4-animation.md §4-5).
//!
//! The engine calls [`Host::motion_prepare`] before movement and
//! [`Host::pose_finalize`] after its own animation, once per mod that holds
//! claims, with that mod's claimed actors. Calls are budgeted by epoch
//! interruption like the visual tier. Bad output for one actor is refused for
//! that actor only (it falls back to vanilla this frame). A trap or an overrun
//! stops the motion instance, as on the visual tier: a component instance that
//! trapped cannot be entered again [observed: wasmtime "cannot enter component
//! instance" after an epoch trap, phase4a_tests.rs]. The next call starts a new
//! instance from the same component, at most [`MAX_MOTION_RESTARTS`] times per
//! generation; the engine resends skeletons and starts each actor's state anew.

use super::{contain_host_panic, v04, Host, RetireReason, Tier, VisualLog, EPOCH_PERIOD};
use crate::phase4a::{
    validate_motion_outputs, validate_pose_outputs, ActorFrameIn, ActorPost, AnimKey, CallBuffer,
    MotionOut, OutputError, PoseOut, RigCommand,
};
use std::time::Duration;

/// Times a stopped motion instance is started again before the mod's motion
/// tier stays off until it is reloaded.
pub const MAX_MOTION_RESTARTS: u32 = 3;

/// Why a motion-tier call produced nothing; the engine uses vanilla this frame.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MotionCallError {
    /// The mod has no running motion instance (never had one, or it stopped).
    NoMotionTier,
    /// Less budget left than one epoch; the call was not made.
    NoBudget,
    /// The call trapped or overran and the instance was stopped.
    Stopped(String),
}

impl std::fmt::Display for MotionCallError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NoMotionTier => f.write_str("no motion instance"),
            Self::NoBudget => f.write_str("motion budget spent"),
            Self::Stopped(e) => write!(f, "motion instance stopped: {e}"),
        }
    }
}

impl std::error::Error for MotionCallError {}

/// Validated `on-motion-prepare` results for one mod.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct MotionPrepared {
    pub outputs: Vec<MotionOut>,
    pub refused: Vec<OutputError>,
    /// `anim-events.emit` keys from this call, in order.
    pub keys: Vec<(u32, AnimKey)>,
    /// `physical-rig` commands from this call, in order.
    pub rig: Vec<RigCommand>,
}

/// Validated `on-pose-finalize` results for one mod.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct PoseFinalized {
    pub poses: Vec<PoseOut>,
    pub refused: Vec<OutputError>,
    /// `anim-events.emit` keys from this call, in order.
    pub keys: Vec<(u32, AnimKey)>,
    /// `physical-rig` commands from this call, in order.
    pub rig: Vec<RigCommand>,
}

impl Host {
    /// Mods with a running motion instance, in load order.
    pub fn motion_mods(&self) -> Vec<String> {
        self.mods
            .iter()
            .filter(|m| m.motion.is_some())
            .map(|m| m.id.clone())
            .collect()
    }

    /// Call `on-motion-prepare` on `mod_id`'s motion instance with its claimed
    /// actors' frames. Outputs for actors not in `frames`, duplicates and bad
    /// values are refused one by one (those actors fall back to vanilla).
    pub fn motion_prepare(
        &mut self,
        mod_id: &str,
        dt: f32,
        frames: Vec<ActorFrameIn>,
        budget: Duration,
    ) -> Result<MotionPrepared, MotionCallError> {
        let sent: Vec<u32> = frames.iter().map(|f| f.actor).collect();
        let frames: Vec<_> = frames.into_iter().map(v04::to_wit_frame).collect();
        let (raw, buffer) = self.call_motion(mod_id, budget, sent.clone(), move |tier| {
            let func = tier
                .on_motion_prepare
                .ok_or_else(|| wasmtime::Error::msg("on-motion-prepare is not exported"))?;
            let (out,) =
                super::Bridge::without_game(func.call_async(&mut tier.store, (dt, frames)))?;
            Ok(out)
        })?;
        let raw = raw.into_iter().map(v04::from_wit_motion_out).collect();
        let (outputs, refused) = validate_motion_outputs(&sent, raw);
        Ok(MotionPrepared {
            outputs,
            refused,
            keys: buffer.keys,
            rig: buffer.rig,
        })
    }

    /// Call `on-pose-finalize` on `mod_id`'s motion instance with its claimed
    /// actors' post-movement state. Poses are checked against each actor's
    /// skeleton size.
    pub fn pose_finalize(
        &mut self,
        mod_id: &str,
        dt: f32,
        posts: Vec<ActorPost>,
        budget: Duration,
    ) -> Result<PoseFinalized, MotionCallError> {
        let sent: Vec<(u32, usize)> = posts.iter().map(|p| (p.actor, p.bone_count)).collect();
        let posts: Vec<_> = posts.into_iter().map(v04::to_wit_post).collect();
        let actors = sent.iter().map(|&(a, _)| a).collect();
        let (raw, buffer) = self.call_motion(mod_id, budget, actors, move |tier| {
            let func = tier
                .on_pose_finalize
                .ok_or_else(|| wasmtime::Error::msg("on-pose-finalize is not exported"))?;
            let (out,) =
                super::Bridge::without_game(func.call_async(&mut tier.store, (dt, posts)))?;
            Ok(out)
        })?;
        let raw = raw.into_iter().map(v04::from_wit_pose_out).collect();
        let (poses, refused) = validate_pose_outputs(&sent, raw);
        Ok(PoseFinalized {
            poses,
            refused,
            keys: buffer.keys,
            rig: buffer.rig,
        })
    }

    /// Start `mod_id`'s motion instance again if it stopped and restarts are
    /// left. Its init runs as at load; a failing init uses up the restart.
    fn restart_motion(&mut self, mod_id: &str) {
        let Some(i) = self.mods.iter().position(|m| m.id == mod_id) else {
            return;
        };
        let m = &self.mods[i];
        if m.motion.is_some() || m.motion_restarts >= MAX_MOTION_RESTARTS {
            return;
        }
        let (Some(start), Some(gameplay)) = (m.motion_start.clone(), m.gameplay.as_ref()) else {
            return;
        };
        let extensions = gameplay.store.data().extensions.visual_config();
        self.mods[i].motion_restarts += 1;
        let attempt = self.mods[i].motion_restarts;
        let result = contain_host_panic(|| {
            self.instantiate(
                &start.pre,
                &start.manifest,
                super::Limits {
                    used: 0,
                    total: start.total.clone(),
                    reclaim: None,
                },
                None,
                extensions,
                super::script_host::GuestStart {
                    identity: super::InstanceIdentity {
                        index: start.index,
                        id: super::next_instance_id()?,
                    },
                    scripts: None,
                    check_only: false,
                    generation: start.generation,
                    tier: crate::modifiers::TierKind::Motion,
                },
            )
        });
        match result {
            Ok(tier) => {
                tracing::info!(
                    "codemod[{mod_id}]: motion tier started again ({attempt} of {MAX_MOTION_RESTARTS})"
                );
                self.mods[i].motion = Some(tier);
            }
            Err(e) => {
                tracing::warn!("codemod[{mod_id}]: motion tier restart {attempt} failed: {e:?}")
            }
        }
    }

    fn call_motion<T>(
        &mut self,
        mod_id: &str,
        budget: Duration,
        actors: Vec<u32>,
        call: impl FnOnce(&mut Tier) -> wasmtime::Result<T>,
    ) -> Result<(T, CallBuffer), MotionCallError> {
        self.restart_motion(mod_id);
        let time = self.time;
        let Some(ticker) = &self.ticker else {
            return Err(MotionCallError::NoMotionTier);
        };
        let Some(module) = self.mods.iter_mut().find(|m| m.id == mod_id) else {
            return Err(MotionCallError::NoMotionTier);
        };
        let Some(tier) = module.motion.as_mut() else {
            return Err(MotionCallError::NoMotionTier);
        };
        let epochs = (budget.as_micros() / EPOCH_PERIOD.as_micros()) as u64;
        if epochs == 0 {
            return Err(MotionCallError::NoBudget);
        }
        tier.set_time(time);
        if let Some(log) = &tier.store.data().visual_log {
            *log.lock().unwrap() = VisualLog::default();
        }
        tier.store.data().scope.begin();
        tier.store.data_mut().keys = Some(CallBuffer::for_call(actors));
        let result = {
            let _epoch = ticker.enter();
            contain_host_panic(|| {
                tier.store.set_fuel(u64::MAX)?;
                tier.store.set_epoch_deadline(epochs);
                Ok(call(tier)?)
            })
        };
        let buffer = tier.store.data_mut().keys.take().unwrap_or_default();
        match result {
            Ok(value) => {
                tier.store.data().scope.commit();
                Ok((value, buffer))
            }
            Err(e) => {
                let message = format!("{e:#}");
                tracing::error!("codemod[{}]: motion tier stopped: {message}", module.id);
                // Rolls back the staged call, then retires the motion scope only.
                tier.store.data().scope.retire(RetireReason::MotionFault);
                module.motion = None;
                Err(MotionCallError::Stopped(message))
            }
        }
    }
}
