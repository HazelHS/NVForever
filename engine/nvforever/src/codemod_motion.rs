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

use std::collections::{HashMap, HashSet};
use std::time::Instant;

use bevy::prelude::*;
use nvf_assets::actor::LiveSkeleton;
use nvf_assets::bone_overrides::{BoneOverridePlugin, BoneOverrideSystems, BoneOverrides};
use nvf_play::codemod_p4a::fnv_codemod::phase4a::{
    ActorPost, AnimEvent, BonePose, ClaimBones, GroundSample, RootTransform, SkeletonInfo,
};
use nvf_play::codemod_p4a::{
    claims_by_mod, pose_owners, MotionFrame, Phase4aBridge, PoseClaimInfo, PLAYER,
};
use nvf_play::phys::PhysState;
use nvf_play::player::Player;
use nvf_play::script::ScriptState;
use nvf_play::DrawOnly;

use crate::limbs::ActorRig;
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
            )
            .add_systems(Last, (write_capture, report))
            .add_systems(
                Update,
                npc_combat_events
                    .run_if(resource_exists::<bevy::ecs::message::Messages<crate::attack_anims::PlayAttack>>),
            )
            .add_systems(Update, npc_weapons)
            .add_systems(Update, lend_game_files);
    }
}

/// An NPC's or creature's attack or reload as a motion event (design §6.7):
/// a shot or thrown grenade is `fire`, a blow `melee-start`, a reload
/// `reload-start` with the length of the clip it starts in the actor's rig (0
/// when its rig has none). A round-by-round reload sends one for its opening
/// clip and one for each round, with the reload clip's whole length: the
/// next round cuts it short, the last plays on through the close, so a mod
/// timing the reload by them holds it to the end (the owner's play of
/// 2026-12-13: an NPC's revolver reload let go of the gun half way). A
/// block's reactions are none.
pub(crate) fn combat_event(
    attack: &crate::attack_anims::PlayAttack,
    times: Option<&crate::attack_anims::AttackTimes>,
) -> Option<AnimEvent> {
    use crate::attack_anims::Move;
    match attack.kind {
        Move::Attack if attack.melee => Some(AnimEvent::MeleeStart),
        Move::Attack => Some(AnimEvent::Fire),
        Move::Reload | Move::ReloadRound => {
            let timing = times
                .and_then(|t| t.reloads.get(&attack.actor))
                .filter(|(weapon, _)| attack.weapon.is_none_or(|w| w == *weapon))
                .map(|(_, timing)| timing);
            let opening = timing.and_then(|t| t.reload_open_len).filter(|_| attack.kind == Move::Reload);
            let len = opening.or_else(|| timing.and_then(|t| t.reload_len)).unwrap_or(0.0);
            Some(AnimEvent::ReloadStart(len))
        }
        Move::BlockHit | Move::Recoil => None,
    }
}

/// The engine's NPC and creature attacks and reloads, for the motion tier.
fn npc_combat_events(
    mut attacks: MessageReader<crate::attack_anims::PlayAttack>,
    times: Option<Res<crate::attack_anims::AttackTimes>>,
    frame: Option<ResMut<nvf_play::codemod_p4a::MotionFrame>>,
) {
    let Some(mut frame) = frame else {
        attacks.clear();
        return;
    };
    for a in attacks.read() {
        if let Some(event) = combat_event(a, times.as_deref()) {
            frame.combat_in.push((a.actor, event));
        }
    }
    // Bounded: the prepare takes them every frame it runs (a few per actor).
    let len = frame.combat_in.len();
    if len > 1024 {
        frame.combat_in.drain(..len - 1024);
    }
}

/// NPCs' held weapons for the motion tier's intent (design §23): each rig's
/// weapon stance prefix and whether it should be drawn. Only while a mod
/// holds a claim; kept in step without reallocating the unchanged. Also each
/// NPC's heading as its body is turned, the root yaw its frame is sent, and the
/// NPCs busy with a special idle or on furniture, sent suspended.
fn npc_weapons(
    bridge: Option<Res<Phase4aBridge>>,
    frame: Option<ResMut<MotionFrame>>,
    holds: Query<(&ActorRig, &crate::weapons::WeaponHold)>,
    turned: Query<(&ActorRig, &Transform, Option<&crate::idles::ActorIdle>)>,
    furniture: Option<Res<crate::furniture::Furnishings>>,
) {
    let Some(mut frame) = frame else { return };
    if !bridge.is_some_and(|b| b.has_claims()) {
        if !frame.npc_weapons.is_empty() {
            frame.npc_weapons.clear();
        }
        if !frame.npc_headings.is_empty() {
            frame.npc_headings.clear();
        }
        if !frame.npc_feet.is_empty() {
            frame.npc_feet.clear();
        }
        frame.npc_busy.clear();
        return;
    }
    // Each NPC's heading, as `nav.rs` turns its body (`tr_heading`), and those
    // the engine animates itself for now: playing a special idle or on furniture.
    frame.npc_headings.clear();
    frame.npc_feet.clear();
    frame.npc_busy.clear();
    for (rig, t, idle) in &turned {
        frame.npc_headings.insert(rig.reference, crate::nav::tr_heading(t));
        frame.npc_feet.insert(rig.reference, t.translation.to_array());
        if idle.is_some_and(|i| i.0.cur.is_some()) {
            frame.npc_busy.insert(rig.reference);
        }
    }
    if let Some(f) = furniture.as_deref() {
        frame.npc_busy.extend(f.users_now());
    }
    let mut live = HashSet::new();
    for (rig, hold) in &holds {
        live.insert(rig.reference);
        let prefix = hold.stance.prefix.as_str();
        match frame.npc_weapons.get_mut(&rig.reference) {
            Some((t, drawn)) if t == prefix => *drawn = hold.drawn,
            _ => {
                frame
                    .npc_weapons
                    .insert(rig.reference, (prefix.to_owned(), hold.drawn));
            }
        }
    }
    frame.npc_weapons.retain(|id, _| live.contains(id));
}

/// The game's files for mods' `read-game-clip` (design §25), again whenever
/// they change (a new mount).
fn lend_game_files(
    bridge: Option<Res<Phase4aBridge>>,
    data: Option<Res<nvf_assets::data::GameData>>,
) {
    if let (Some(bridge), Some(data)) = (bridge, data) {
        if data.is_changed() {
            bridge.set_game_files((*data).clone());
        }
    }
}

/// Where motion captures go: `<cache>\codemods\motion`.
/// At exit, each motion mod's cost over the run (`MotionFrame::summary`).
fn report(mut exit: MessageReader<AppExit>, frame: Option<Res<MotionFrame>>) {
    if exit.read().next().is_none() {
        return;
    }
    for line in frame.map(|f| f.summary()).unwrap_or_default() {
        info!("{line}");
    }
}

fn capture_folder() -> Option<std::path::PathBuf> {
    fnv_install::EngineHome::user().map(|h| h.cache_root.join("codemods").join("motion"))
}

/// Write a finished motion capture to the cache, for `fnvtool codemod
/// motion-replay` (code-mods-0.4-animation.md §17).
fn write_capture(frame: Option<ResMut<MotionFrame>>) {
    let Some(capture) = frame.and_then(|mut f| f.finished_capture.take()) else {
        return;
    };
    let calls = capture.calls.len();
    let written = (|| -> Result<std::path::PathBuf, String> {
        let folder = capture_folder().ok_or("no NVForever home")?;
        std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        let path = folder.join(format!("capture-{stamp}.nvfmotion"));
        let bytes = capture.to_bytes().map_err(|e| e.to_string())?;
        std::fs::write(&path, bytes).map_err(|e| e.to_string())?;
        Ok(path)
    })();
    match written {
        Ok(path) => info!(
            "codemod motion capture: {calls} calls written to {}",
            path.display()
        ),
        Err(e) => warn!("codemod motion capture: {calls} calls not written: {e}"),
    }
}

#[derive(Resource, Default)]
struct MotionActors {
    /// Claimed actors' tracked skeleton roots, by reference.
    roots: HashMap<u32, Entity>,
    /// Override keys written last frame, cleared before this frame's writes.
    written: HashSet<String>,
    /// Each actor's writes from its last posed frame, replayed while LOD
    /// holds it (design §5.3).
    last_writes: HashMap<u32, Vec<Write>>,
}

/// One bone override written for an actor.
#[derive(Clone)]
struct Write {
    key: String,
    load_order: usize,
    root: Entity,
    bone: u32,
    local: Transform,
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

fn skeleton_info(root: Entity, skeleton: &LiveSkeleton, path: &str) -> SkeletonInfo {
    let bones: Vec<_> = skeleton.bones().collect();
    let index_of = |i: u32| bones.iter().position(|(b, _)| *b == i);
    SkeletonInfo {
        skeleton_id: skeleton_id(root, bones.len()),
        skeleton_path: path.to_owned(),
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

type LiveRigs<'w, 's> =
    Query<'w, 's, (Entity, &'static ActorRig), (With<LiveSkeleton>, Without<DrawOnly>)>;

fn track_claimed(
    bridge: Option<Res<Phase4aBridge>>,
    body: Option<Res<PlayerBody>>,
    rigs: LiveRigs,
    skeletons: Query<&LiveSkeleton>,
    mut actors: ResMut<MotionActors>,
    mut overrides: ResMut<BoneOverrides>,
    frame: Option<ResMut<MotionFrame>>,
) {
    let Some(mut frame) = frame else { return };
    let claimed: HashSet<u32> = bridge
        .as_deref()
        .map(|b| b.pose_claims().iter().map(|c| c.actor).collect())
        .unwrap_or_default();
    actors.roots.clear();
    if claimed.is_empty() {
        frame.skeletons.clear();
        return;
    }
    let mut found: Vec<(u32, Entity, String)> = rigs
        .iter()
        .filter(|(_, rig)| claimed.contains(&rig.reference))
        .map(|(root, rig)| (rig.reference, root, rig.skeleton.clone()))
        .collect();
    if claimed.contains(&PLAYER) {
        if let Some(root) = body
            .as_deref()
            .and_then(PlayerBody::third_person_root)
            .filter(|&root| skeletons.contains(root))
        {
            found.push((PLAYER, root, String::new()));
        }
    }
    for (actor, root, path) in found {
        let Ok(skeleton) = skeletons.get(root) else {
            continue;
        };
        overrides.track_actor(root);
        actors.roots.insert(actor, root);
        let id = skeleton_id(root, skeleton.bones().count());
        if frame.skeletons.get(&actor).map(|s| s.skeleton_id) != Some(id) {
            frame
                .skeletons
                .insert(actor, skeleton_info(root, skeleton, &path));
        }
    }
    let roots = &actors.roots;
    frame.skeletons.retain(|actor, _| roots.contains_key(actor));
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

/// The actors whose code-mod pose claim covers the bone `name`. The engine's
/// own foot placement (foot_ik.rs) and head turning (head_look.rs) leave those
/// bones to the mod, which places the feet and turns the head itself: the
/// engine's work there would only be written over [design].
pub(crate) fn mod_posed(bridge: Option<&Phase4aBridge>, name: &str) -> HashSet<u32> {
    bridge.map_or_else(HashSet::new, |b| {
        b.pose_claims()
            .iter()
            .filter(|c| claim_covers(c, u32::MAX, name))
            .map(|c| c.actor)
            .collect()
    })
}

/// One claimed actor's skeleton and engine state at finalize.
struct Posed {
    root: Entity,
    bones: Vec<(u32, String)>,
    vanilla: Option<Vec<BonePose>>,
    post: ActorPost,
}

/// Where an actor stands for the pose stage: its walking body, else where it is drawn
/// (as the prepare stage sends it, `npc_standing_frame`): an NPC the residents stopped
/// walking, and on a co-op guest every NPC the host's game moves, which has no body here
/// (before 2026-12-12 those were left out of the pose stage, so a guest showed the game's
/// own animation on them while the mod followed the host's clips unseen).
fn actor_state(actor: u32, player: &Player, phys: &PhysState, frame: &MotionFrame) -> Option<([f32; 3], f32, bool)> {
    if actor == PLAYER {
        let grounded = phys.player.as_ref().is_none_or(|c| c.grounded);
        return Some((player.feet, player.heading, grounded));
    }
    let heading = frame.npc_headings.get(&actor).copied();
    match phys.npcs.get(&actor) {
        Some(body) => Some((body.ch.feet, nvf_play::codemod_p4a::npc_yaw(body, heading), body.ch.grounded)),
        None => frame.npc_feet.get(&actor).map(|&f| (f, heading.unwrap_or(0.0), true)),
    }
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
    let Some(host) = script.as_deref().and_then(nvf_play::codemods::visual_host) else {
        return;
    };
    let dt = frame.dt;
    if dt <= 0.0 || actors.roots.is_empty() {
        return;
    }
    // The actors prepared this frame that have a tracked skeleton.
    let mut posed: HashMap<u32, Posed> = HashMap::new();
    for (&actor, &root) in &actors.roots {
        let Some(&from) = frame.prepared_root.get(&actor) else {
            continue;
        };
        let Some((feet, yaw, grounded)) = actor_state(actor, &player, &phys, &frame) else {
            continue;
        };
        let Ok(skeleton) = skeletons.get(root) else {
            continue;
        };
        let bones: Vec<(u32, String)> = skeleton
            .bones()
            .map(|(i, b)| (i, b.name.clone().unwrap_or_default()))
            .collect();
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
        let post = ActorPost {
            actor,
            skeleton_id: frame.skeletons.get(&actor).map_or(0, |s| s.skeleton_id),
            actual_displacement: [feet[0] - from[0], feet[1] - from[1], feet[2] - from[2]],
            root: RootTransform { pos: feet, yaw },
            ground: GroundSample {
                grounded,
                ..Default::default()
            },
            vanilla_pose: None,
            bone_count: bones.len(),
        };
        posed.insert(
            actor,
            Posed {
                root,
                bones,
                vanilla,
                post,
            },
        );
    }
    // Actors LOD held this frame keep their last pose; the rest of the
    // remembered writes belong to actors no longer posed.
    let MotionActors {
        written,
        last_writes,
        ..
    } = &mut *actors;
    last_writes.retain(|a, _| posed.contains_key(a) || frame.held.contains(a));
    for (actor, writes) in last_writes.iter() {
        if posed.contains_key(actor) || frame.suspended.contains(actor) {
            continue;
        }
        for w in writes {
            overrides.set_local_override(&w.key, w.load_order, w.root, w.bone, w.local);
            written.insert(w.key.clone());
        }
    }
    if posed.is_empty() {
        return;
    }
    let claims = bridge.pose_claims();
    let mut results: HashMap<(String, u32), Vec<(u32, BonePose)>> = HashMap::new();
    let order: Vec<String>;
    {
        let phys_cell = std::cell::RefCell::new(&mut *phys);
        let queries =
            nvf_play::codemod_p2b::ScriptTickPhase2bQueries::new(&phys_cell, &[], 0, None);
        let mut host = host
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        order = host.motion_mods();
        for (mod_id, claimed) in claims_by_mod(&claims) {
            let posts: Vec<ActorPost> = claimed
                .iter()
                .filter_map(|actor| {
                    let p = posed.get(actor)?;
                    let wants_vanilla = claims.iter().any(|c| {
                        c.actor == *actor && *c.owner.mod_id == *mod_id && c.spec.vanilla_as_input
                    });
                    let mut post = p.post.clone();
                    post.vanilla_pose = wants_vanilla.then(|| p.vanilla.clone()).flatten();
                    Some(post)
                })
                .collect();
            if posts.is_empty() {
                continue;
            }
            let started = Instant::now();
            let budget = frame.remaining();
            let result = nvf_play::codemod_p2b::with_live_phase2b_queries(&queries, || {
                host.pose_finalize(&mod_id, dt, posts, budget)
            });
            let took = started.elapsed();
            frame.spent += took;
            frame.record_finalize(&mod_id, took);
            bridge.set_motion_load(&mod_id, frame.load(&mod_id));
            let result = result.map(|mut f| {
                frame.take_keys(&mod_id, std::mem::take(&mut f.keys));
                frame.take_rig(&mod_id, std::mem::take(&mut f.rig));
                frame.take_debug(&mod_id, std::mem::take(&mut f.debug));
                f
            });
            match result {
                Ok(finalized) => {
                    frame.fallbacks += finalized.refused.len() as u64;
                    for pose in finalized.poses {
                        results.insert((mod_id.clone(), pose.actor), pose.bones);
                    }
                }
                Err(nvf_play::codemod_p4a::fnv_codemod::MotionCallError::NoMotionTier) => {}
                Err(e) => {
                    frame.fallbacks += 1;
                    if matches!(
                        e,
                        nvf_play::codemod_p4a::fnv_codemod::MotionCallError::Stopped(_)
                    ) {
                        frame.forget_mod(&mod_id);
                    }
                    debug!("codemod[{mod_id}]: pose finalize: {e}");
                }
            }
        }
    }
    // Per actor, the best claim takes a bone first.
    for (&actor, p) in &posed {
        // The engine owns a suspended actor's pose; the mod's is dropped.
        if frame.suspended.contains(&actor) {
            actors.last_writes.remove(&actor);
            continue;
        }
        let mut taken: HashSet<u32> = HashSet::new();
        let mut writes = Vec::new();
        for owner in pose_owners(&claims, actor) {
            let mod_id = owner.owner.mod_id.to_string();
            let Some(bones) = results.get(&(mod_id.clone(), actor)) else {
                continue;
            };
            let key = motion_key(&mod_id);
            let load_order = order.iter().position(|m| *m == mod_id).unwrap_or(0);
            for &(bone, local) in bones {
                let Some((_, name)) = p.bones.iter().find(|(i, _)| *i == bone) else {
                    continue;
                };
                if !claim_covers(&owner, bone, name) || !taken.insert(bone) {
                    continue;
                }
                let scale = overrides
                    .local_transform(p.root, bone)
                    .map_or(Vec3::ONE, |t| t.scale);
                let local = Transform {
                    translation: Vec3::from_array(local.pos),
                    rotation: Quat::from_array(local.rot),
                    scale,
                };
                overrides.set_local_override(&key, load_order, p.root, bone, local);
                actors.written.insert(key.clone());
                writes.push(Write {
                    key: key.clone(),
                    load_order,
                    root: p.root,
                    bone,
                    local,
                });
            }
        }
        actors.last_writes.insert(actor, writes);
    }
}

#[cfg(test)]
mod tests {

    #[test]
    fn npc_attacks_and_reloads_become_motion_events() {
        use crate::attack_anims::{AttackTimes, Move, PlayAttack};
        let gun = fnv_sim::FormId(0x1234);
        let attack = |kind, melee| PlayAttack { actor: 7, weapon: Some(gun), melee, sights: false, kind, power: None, swing: None };
        assert_eq!(combat_event(&attack(Move::Attack, false), None), Some(AnimEvent::Fire));
        assert_eq!(combat_event(&attack(Move::Attack, true), None), Some(AnimEvent::MeleeStart));
        assert_eq!(combat_event(&attack(Move::Reload, false), None), Some(AnimEvent::ReloadStart(0.0)), "no clip known");
        let mut times = AttackTimes::default();
        let timing = fnv_combat::attack::ClipTiming { reload_len: Some(2.5), ..Default::default() };
        times.reloads.insert(7, (gun, timing));
        assert_eq!(combat_event(&attack(Move::Reload, false), Some(&times)), Some(AnimEvent::ReloadStart(2.5)));
        let other = PlayAttack { weapon: Some(fnv_sim::FormId(0x99)), ..attack(Move::Reload, false) };
        assert_eq!(combat_event(&other, Some(&times)), Some(AnimEvent::ReloadStart(0.0)), "another weapon's clip");
        // Round by round (a revolver): the opening clip, then the reload clip each round.
        let rounds = fnv_combat::attack::ClipTiming { reload_len: Some(1.76), reload_open_len: Some(1.07), ..Default::default() };
        times.reloads.insert(7, (gun, rounds));
        assert_eq!(combat_event(&attack(Move::Reload, false), Some(&times)), Some(AnimEvent::ReloadStart(1.07)));
        assert_eq!(combat_event(&attack(Move::ReloadRound, false), Some(&times)), Some(AnimEvent::ReloadStart(1.76)));
        for kind in [Move::BlockHit, Move::Recoil] {
            assert_eq!(combat_event(&attack(kind, false), Some(&times)), None);
        }
    }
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
