//! Code Mods 0.4 render side (character motion tier, M1: the player in third
//! person). docs/design/code-mods-0.4-animation.md §4, §9.
//!
//! - Before the pose record, track the player's third-person skeleton in
//!   [`BoneOverrides`] while a mod holds a pose claim on the player, and publish
//!   its skeleton (names, parents, rest pose) for `on-motion-prepare`.
//! - After the engine's own animation ([`BoneOverrideSystems::Visual`]), call
//!   `on-pose-finalize` with the recorded vanilla pose and write the returned
//!   bones as local overrides, keyed `<mod id>#motion` so they never clash with
//!   the same mod's visual-tier overrides. Higher claim priority takes a bone
//!   first.
//!
//! `nvf_play::codemod_p4a` holds the claims and runs `on-motion-prepare`.

use std::collections::HashSet;
use std::time::Instant;

use bevy::prelude::*;
use nvf_assets::actor::LiveSkeleton;
use nvf_assets::bone_overrides::{BoneOverridePlugin, BoneOverrideSystems, BoneOverrides};
use nvf_play::codemod_p4a::fnv_codemod::phase4a::{
    ActorPost, BonePose, ClaimBones, GroundSample, RootTransform, SkeletonInfo,
};
use nvf_play::codemod_p4a::{pose_owners, MotionFrame, Phase4aBridge, PoseClaimInfo, PLAYER};
use nvf_play::phys::PhysState;
use nvf_play::player::Player;
use nvf_play::script::ScriptState;

use crate::player_body::PlayerBody;

pub struct CodemodMotionPlugin;

impl Plugin for CodemodMotionPlugin {
    fn build(&self, app: &mut App) {
        if !app.is_plugin_added::<BoneOverridePlugin>() {
            app.add_plugins(BoneOverridePlugin);
        }
        nvf_play::codemod_p4a::install(app);
        app.init_resource::<MotionActors>()
            .add_systems(
                PostUpdate,
                track_claimed
                    .after(crate::nif_mirror::MirrorSystems)
                    .in_set(BoneOverrideSystems::BeforeRecord),
            )
            .add_systems(
                PostUpdate,
                pose_finalize.in_set(BoneOverrideSystems::Visual),
            );
    }
}

#[derive(Resource, Default)]
struct MotionActors {
    /// The player's tracked skeleton root.
    player: Option<Entity>,
    /// Override keys written last frame, cleared before this frame's writes.
    written: HashSet<String>,
}

fn motion_key(mod_id: &str) -> String {
    format!("{mod_id}#motion")
}

/// Stable id of a live skeleton: its root entity and size.
fn skeleton_id(root: Entity, bones: usize) -> u32 {
    let bits = root.to_bits();
    let mixed = (bits ^ (bits >> 32)) as u32;
    (mixed.rotate_left(7) ^ bones as u32).max(1)
}

fn skeleton_info(root: Entity, skeleton: &LiveSkeleton) -> SkeletonInfo {
    let bones: Vec<_> = skeleton.bones().collect();
    let index_of = |i: u32| bones.iter().position(|(b, _)| *b == i);
    SkeletonInfo {
        skeleton_id: skeleton_id(root, bones.len()),
        skeleton_path: String::new(),
        names: bones
            .iter()
            .map(|(_, b)| b.name.clone().unwrap_or_default())
            .collect(),
        parents: bones
            .iter()
            .map(|(_, b)| b.parent.and_then(index_of).map_or(-1, |p| p as i32))
            .collect(),
        rest: bones
            .iter()
            .map(|(_, b)| BonePose {
                rot: b.bind.rotation.to_array(),
                pos: b.bind.translation.to_array(),
            })
            .collect(),
        accum_root: skeleton.bone("Bip01"),
        non_accum_root: skeleton.bone("Bip01 NonAccum"),
    }
}

fn track_claimed(
    bridge: Option<Res<Phase4aBridge>>,
    body: Option<Res<PlayerBody>>,
    skeletons: Query<&LiveSkeleton>,
    mut actors: ResMut<MotionActors>,
    mut overrides: ResMut<BoneOverrides>,
    frame: Option<ResMut<MotionFrame>>,
) {
    let Some(mut frame) = frame else { return };
    let claimed = bridge
        .as_deref()
        .is_some_and(|b| b.pose_claims().iter().any(|c| c.actor == PLAYER));
    let root = body
        .as_deref()
        .and_then(PlayerBody::third_person_root)
        .filter(|&root| claimed && skeletons.contains(root));
    actors.player = root;
    match root.and_then(|r| Some((r, skeletons.get(r).ok()?))) {
        Some((root, skeleton)) => {
            overrides.track_actor(root);
            let count = skeleton.bones().count();
            let id = skeleton_id(root, count);
            if frame.skeletons.get(&PLAYER).map(|s| s.skeleton_id) != Some(id) {
                frame
                    .skeletons
                    .insert(PLAYER, skeleton_info(root, skeleton));
            }
        }
        None => {
            frame.skeletons.remove(&PLAYER);
        }
    }
}

/// Lower body: pelvis and legs [hypothesis: the human skeleton's `Bip01`
/// bone names, docs/spec-notes; a skeleton-independent split is M2 work].
fn is_lower_body(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    ["pelvis", "thigh", "calf", "foot", "toe"]
        .iter()
        .any(|part| name.contains(part))
}

fn is_root(index: u32, name: &str) -> bool {
    index == 0 || name == "Bip01" || name == "Bip01 NonAccum"
}

/// Whether `claim` covers bone `index` named `name`.
fn claim_covers(claim: &PoseClaimInfo, index: u32, name: &str) -> bool {
    let by_group = match claim.spec.bones {
        ClaimBones::All => true,
        ClaimBones::LowerBody => is_lower_body(name) || is_root(index, name),
        ClaimBones::UpperBody => !is_lower_body(name) && !is_root(index, name),
    };
    by_group || claim.spec.extra.iter().any(|extra| extra == name)
}

#[allow(clippy::too_many_arguments)]
fn pose_finalize(
    bridge: Option<Res<Phase4aBridge>>,
    script: Option<Res<ScriptState>>,
    player: Option<Res<Player>>,
    phys: Option<ResMut<PhysState>>,
    skeletons: Query<&LiveSkeleton>,
    mut actors: ResMut<MotionActors>,
    mut overrides: ResMut<BoneOverrides>,
    frame: Option<ResMut<MotionFrame>>,
) {
    for key in actors.written.drain() {
        overrides.clear_mod(&key);
    }
    let (Some(bridge), Some(player), Some(mut phys), Some(mut frame)) =
        (bridge, player, phys, frame)
    else {
        return;
    };
    let Some(root) = actors.player else { return };
    let Some(host) = script.as_deref().and_then(nvf_play::codemods::visual_host) else {
        return;
    };
    let dt = frame.dt;
    if dt <= 0.0 {
        return;
    }
    let Ok(skeleton) = skeletons.get(root) else {
        return;
    };
    let bones: Vec<(u32, String)> = skeleton
        .bones()
        .map(|(i, b)| (i, b.name.clone().unwrap_or_default()))
        .collect();
    let owners = pose_owners(&bridge.pose_claims(), PLAYER);
    if owners.is_empty() {
        return;
    }
    let vanilla: Option<Vec<BonePose>> = bones
        .iter()
        .map(|&(i, _)| {
            let t = overrides.local_transform(root, i)?;
            Some(BonePose {
                rot: t.rotation.to_array(),
                pos: t.translation.to_array(),
            })
        })
        .collect();
    let from = frame
        .prepared_root
        .get(&PLAYER)
        .copied()
        .unwrap_or(player.feet);
    let actual = [
        player.feet[0] - from[0],
        player.feet[1] - from[1],
        player.feet[2] - from[2],
    ];
    let grounded = phys.player.as_ref().is_none_or(|c| c.grounded);
    let skeleton_id = frame.skeletons.get(&PLAYER).map_or(0, |s| s.skeleton_id);
    let phys_cell = std::cell::RefCell::new(&mut *phys);
    let queries = nvf_play::codemod_p2b::ScriptTickPhase2bQueries::new(&phys_cell, &[], 0, None);
    let mut host = host
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let order: Vec<String> = host.motion_mods();
    let mut taken: HashSet<u32> = HashSet::new();
    for owner in owners {
        let mod_id = owner.owner.mod_id.to_string();
        let post = ActorPost {
            actor: PLAYER,
            skeleton_id,
            actual_displacement: actual,
            root: RootTransform {
                pos: player.feet,
                yaw: player.heading,
            },
            ground: GroundSample {
                grounded,
                ..Default::default()
            },
            vanilla_pose: owner
                .spec
                .vanilla_as_input
                .then(|| vanilla.clone())
                .flatten(),
            bone_count: bones.len(),
        };
        let started = Instant::now();
        let budget = frame.remaining();
        let result = nvf_play::codemod_p2b::with_live_phase2b_queries(&queries, || {
            host.pose_finalize(&mod_id, dt, vec![post], budget)
        });
        frame.spent += started.elapsed();
        let finalized = match result {
            Ok(finalized) => finalized,
            Err(nvf_play::codemod_p4a::fnv_codemod::MotionCallError::NoMotionTier) => continue,
            Err(e) => {
                frame.fallbacks += 1;
                if matches!(
                    e,
                    nvf_play::codemod_p4a::fnv_codemod::MotionCallError::Stopped(_)
                ) {
                    frame.forget_mod(&mod_id);
                }
                debug!("codemod[{mod_id}]: pose finalize: {e}");
                continue;
            }
        };
        frame.fallbacks += finalized.refused.len() as u64;
        let key = motion_key(&mod_id);
        let load_order = order.iter().position(|m| *m == mod_id).unwrap_or(0);
        for pose in finalized.poses {
            for (bone, local) in pose.bones {
                let Some((_, name)) = bones.iter().find(|(i, _)| *i == bone) else {
                    continue;
                };
                if !claim_covers(&owner, bone, name) || !taken.insert(bone) {
                    continue;
                }
                let scale = overrides
                    .local_transform(root, bone)
                    .map_or(Vec3::ONE, |t| t.scale);
                overrides.set_local_override(
                    &key,
                    load_order,
                    root,
                    bone,
                    Transform {
                        translation: Vec3::from_array(local.pos),
                        rotation: Quat::from_array(local.rot),
                        scale,
                    },
                );
                actors.written.insert(key.clone());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nvf_play::codemod_p4a::fnv_codemod::modifiers::{
        InstanceGeneration, OwnerScope, SessionEpoch, TierKind,
    };
    use nvf_play::codemod_p4a::fnv_codemod::owned_handles::HandleToken;
    use nvf_play::codemod_p4a::fnv_codemod::phase4a::ClaimSpec;

    fn claim(bones: ClaimBones, extra: &[&str]) -> PoseClaimInfo {
        PoseClaimInfo {
            owner: OwnerScope::new(
                SessionEpoch::FIRST,
                "m",
                InstanceGeneration(1),
                TierKind::Gameplay,
            ),
            token: HandleToken::new(1).unwrap(),
            actor: PLAYER,
            spec: ClaimSpec {
                bones,
                extra: extra.iter().map(|s| s.to_string()).collect(),
                ..Default::default()
            },
        }
    }

    #[test]
    fn claims_split_the_body() {
        let lower = claim(ClaimBones::LowerBody, &[]);
        let upper = claim(ClaimBones::UpperBody, &["Bip01 R Foot"]);
        assert!(claim_covers(&lower, 0, "Bip01"));
        assert!(claim_covers(&lower, 3, "Bip01 L Thigh"));
        assert!(!claim_covers(&lower, 9, "Bip01 Spine1"));
        assert!(claim_covers(&upper, 9, "Bip01 Spine1"));
        assert!(!claim_covers(&upper, 0, "Bip01"));
        assert!(
            claim_covers(&upper, 7, "Bip01 R Foot"),
            "extra bones are added"
        );
        assert!(claim_covers(&claim(ClaimBones::All, &[]), 0, "Bip01"));
    }

    #[test]
    fn skeleton_ids_change_with_the_skeleton() {
        let a = Entity::from_bits(5 << 32 | 7);
        let b = Entity::from_bits(6 << 32 | 7);
        assert_ne!(skeleton_id(a, 60), skeleton_id(b, 60));
        assert_ne!(skeleton_id(a, 60), skeleton_id(a, 61));
        assert_ne!(skeleton_id(a, 60), 0);
    }
}
